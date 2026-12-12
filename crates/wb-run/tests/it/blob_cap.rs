//! The caps on a record's blobs (bench/HOST.md `[host.blob-cap]`, N028): a record read holds every blob of its `blobs`
//! map or none, a blob over the per-blob cap or all of them over the record's cap refuses the whole record, and
//! the limits are the ones the docs name. Small caps stand in for the real ones so a test goes past them cheaply.

use bench_rt::blob;
use wb_base::{Value, base64, sha256_hex};
use wb_run::blobs::{BlobCaps, MAX_BLOB_BYTES, MAX_RECORD_BLOB_BYTES, read_json_within, refusal};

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

#[test]
fn a_refusal_names_the_size_and_the_cap() {
    assert_eq!(refusal(MAX_BLOB_BYTES, BlobCaps::DEFAULT), None);
    let why = refusal(MAX_BLOB_BYTES + 1, BlobCaps::DEFAULT).unwrap();
    assert!(
        why.contains("134217729") && why.contains("134217728"),
        "the size and the cap in bytes: {why}"
    );
}
