//! The caps on a record's blobs (bench/HOST.md `[host.blob-cap]`, N028): a record read holds every blob of its `blobs`
//! map or none, a blob over the per-blob cap or all of them over the record's cap refuses the whole record, and
//! the limits are the ones the docs name. Small caps stand in for the real ones so a test goes past them cheaply.
//! A `Decode` answer is judged at the answer too: a picture past the per-blob cap refuses there and is held nowhere.

use bench_rt::blob;
use wb_base::{Value, base64, sha256_hex};
use wb_run::blobs::{BlobCaps, MAX_BLOB_BYTES, MAX_RECORD_BLOB_BYTES, picture_bytes, read_json_within, refusal};
use wb_run::{Outcome, Refusal};

const CAPS: BlobCaps = BlobCaps { blob: 100, record: 250 };

/// A `blobs` object of one blob per length, each the byte `fill` plus 10 a place repeated (so no two are alike).
fn blobs(fill: u8, lens: &[usize]) -> (Value, Vec<String>) {
    let mut hashes = Vec::new();
    let fields: Vec<(String, Value)> = lens
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            let bytes = vec![fill.wrapping_add(10 * i as u8); n];
            let hash = sha256_hex(&bytes);
            hashes.push(hash.clone());
            (hash, Value::string(base64::encode(&bytes)))
        })
        .collect();
    (
        Value::object(fields.iter().map(|(h, v)| (h.as_str(), v.clone()))),
        hashes,
    )
}

#[test]
fn the_caps_are_the_documented_numbers() {
    assert_eq!(MAX_BLOB_BYTES, 128 * 1024 * 1024);
    assert_eq!(MAX_RECORD_BLOB_BYTES, 256 * 1024 * 1024);
    assert_eq!(BlobCaps::DEFAULT.blob, MAX_BLOB_BYTES);
    assert_eq!(BlobCaps::DEFAULT.record, MAX_RECORD_BLOB_BYTES);
}

#[test]
fn a_blob_exactly_at_the_cap_is_held() {
    let (j, hashes) = blobs(1, &[100]);
    read_json_within(Some(&j), CAPS).unwrap();
    assert!(blob::holds(&hashes[0]));
}

#[test]
fn a_blob_one_byte_over_the_cap_refuses_the_record_naming_size_and_cap() {
    let (j, hashes) = blobs(2, &[101]);
    let err = read_json_within(Some(&j), CAPS).unwrap_err();
    assert!(err.contains("101") && err.contains("100"), "{err}");
    assert!(!blob::holds(&hashes[0]), "nothing of a refused record is held");
}

#[test]
fn an_empty_blob_is_held() {
    let (j, hashes) = blobs(3, &[0]);
    read_json_within(Some(&j), CAPS).unwrap();
    assert!(blob::holds(&hashes[0]));
}

#[test]
fn the_blobs_together_at_the_record_cap_are_held() {
    let (j, hashes) = blobs(4, &[100, 100, 50]);
    read_json_within(Some(&j), CAPS).unwrap();
    assert!(hashes.iter().all(|h| blob::holds(h)));
}

#[test]
fn many_blobs_that_together_pass_the_record_cap_hold_none() {
    let (j, hashes) = blobs(5, &[100, 100, 51]);
    let err = read_json_within(Some(&j), CAPS).unwrap_err();
    assert!(err.contains("251") && err.contains("250"), "{err}");
    assert!(
        hashes.iter().all(|h| !blob::holds(h)),
        "the blobs read before the one that passed the cap are not left held"
    );
}

/// A picture of `width` x `height` pixels weighs `width * height * 4` bytes (bench/HOST.md `[host.picture]`); the
/// refusal is judged from the dimensions, so a test needs no picture of its own: 8192 x 4096 is the cap exactly
/// (128 MiB), and one more row is past it.
#[test]
fn a_picture_one_row_past_the_blob_cap_is_refused_at_the_answer_and_held_nowhere() {
    let bytes = vec![9u8; 3];
    let out = Outcome::decoded(8192, 4097, bytes.clone());
    assert_eq!(out, Outcome::Refused(Refusal::TooLarge));
    assert!(
        !blob::holds(&sha256_hex(&bytes)),
        "nothing of a refused picture is held"
    );
}

#[test]
fn a_picture_exactly_at_the_blob_cap_still_answers_done() {
    let bytes = vec![1u8, 2, 3, 4];
    let out = Outcome::decoded(8192, 4096, bytes.clone());
    assert!(
        matches!(out, Outcome::Decoded { .. }),
        "at the cap is not over it: {out:?}"
    );
    assert!(blob::holds(&sha256_hex(&bytes)));
}

#[test]
fn a_picture_of_dimensions_that_cannot_fit_is_refused_not_wrapped() {
    let bytes = vec![8u8; 3];
    let out = Outcome::decoded(u32::MAX, u32::MAX, bytes.clone());
    assert_eq!(out, Outcome::Refused(Refusal::TooLarge));
    assert!(
        !blob::holds(&sha256_hex(&bytes)),
        "nothing of a refused picture is held"
    );
}

#[test]
fn picture_bytes_counts_four_a_pixel_and_saturates() {
    assert_eq!(picture_bytes(8192, 4096), MAX_BLOB_BYTES);
    assert_eq!(picture_bytes(0, u32::MAX), 0);
    assert_eq!(
        picture_bytes(u32::MAX, u32::MAX),
        u64::MAX,
        "hostile dimensions saturate, not wrap"
    );
}

#[test]
fn a_refusal_names_the_size_and_the_cap() {
    assert_eq!(refusal(MAX_BLOB_BYTES, BlobCaps::DEFAULT), None);
    let why = refusal(MAX_BLOB_BYTES + 1, BlobCaps::DEFAULT).unwrap();
    assert!(
        why.contains("134217729") && why.contains("134217728"),
        "the size and the cap in bytes: {why}"
    );
}
