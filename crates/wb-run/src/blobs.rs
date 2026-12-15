//! The blobs a record carries (bench/HOST.md `[host.blob]`): a log names a file's bytes by their hash, so the record
//! stores them, and a replay on another machine and another engine reaches the same hashes from the record alone.

use crate::log::Input;
use bench_rt::blob;
use std::collections::BTreeSet;
use wb_base::{Value, base64, sha256_hex};

/// Every string in `v` that names a blob held now: 64 lowercase hex digits the store has.
fn held_hashes(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) if s.len() == 64 && blob::holds(s) => {
            out.insert(s.clone());
        }
        Value::Array(xs) => xs.iter().for_each(|x| held_hashes(x, out)),
        Value::Object(fields) => fields.iter().for_each(|(_, x)| held_hashes(x, out)),
        _ => {}
    }
}

/// The record's `blobs` object, `{ "<hash>": "<base64 bytes>" }`, of every blob the log's inputs name; `None` for a
/// log that names none, so a record without files writes as it always did.
pub(crate) fn to_json(inputs: &[Input]) -> Option<Value> {
    let mut hashes = BTreeSet::new();
    for input in inputs {
        held_hashes(&input.json_value(), &mut hashes);
    }
    object_of(hashes)
}

/// The `blobs` object of the blobs one input's value names, which a log entry carries to a run that holds none of them.
pub fn of_value(value: &Value) -> Option<Value> {
    let mut hashes = BTreeSet::new();
    held_hashes(value, &mut hashes);
    object_of(hashes)
}

fn object_of(hashes: BTreeSet<String>) -> Option<Value> {
    let blobs: Vec<(String, Value)> = hashes
        .into_iter()
        .filter_map(|h| blob::get(&h).map(|b| (h, Value::string(base64::encode(&b)))))
        .collect();
    (!blobs.is_empty()).then(|| Value::object(blobs.iter().map(|(h, v)| (h.as_str(), v.clone()))))
}

/// The most one blob may weigh: 128 MiB. A 32-megapixel picture decodes to exactly this (4 bytes a pixel), and a
/// picked file is far smaller (a 24-megapixel JPEG is about 10 MB, a CSV the kit reads in slices about 5 MB)
/// (bench/HOST.md `[host.blob-cap]`).
pub const MAX_BLOB_BYTES: u64 = 128 * 1024 * 1024;

/// The most the blobs one record carries may weigh together: 256 MiB, so the record's text (base64 is 4/3 as long, so
/// about 342 MiB with the rest of the record) stays under the 512 MiB (`2^29 - 24` characters) a JavaScript string
/// can hold, which the page's save and any `JSON.parse` of the record need (bench/HOST.md `[host.blob-cap]`).
pub const MAX_RECORD_BLOB_BYTES: u64 = 256 * 1024 * 1024;

/// The two caps. A value other than [`DEFAULT`](Self::DEFAULT) is for a test that must go past them cheaply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlobCaps {
    /// The most one blob may weigh, in bytes.
    pub blob: u64,
    /// The most the blobs of one record may weigh together, in bytes.
    pub record: u64,
}

impl BlobCaps {
    pub const DEFAULT: BlobCaps = BlobCaps {
        blob: MAX_BLOB_BYTES,
        record: MAX_RECORD_BLOB_BYTES,
    };
}

/// Why one blob of `size` bytes may not be held (N028), naming the size and the cap; `None` when it may.
pub fn refusal(size: u64, caps: BlobCaps) -> Option<String> {
    (size > caps.blob).then(|| {
        format!(
            "a blob of {size} bytes is over the cap of {} bytes for one blob; hold a smaller file, or take part of it",
            caps.blob
        )
    })
}

/// The bytes a `width` x `height` picture's pixels weigh: four bytes a pixel (bench/HOST.md `[host.picture]`),
/// saturating, so dimensions past what a place can hold refuse instead of wrapping.
pub fn picture_bytes(width: u32, height: u32) -> u64 {
    u64::from(width).saturating_mul(u64::from(height)).saturating_mul(4)
}

/// Why a `width` x `height` picture's pixels may not be held as one blob (N028); `None` when they may.
pub fn picture_refusal(width: u32, height: u32) -> Option<String> {
    refusal(picture_bytes(width, height), BlobCaps::DEFAULT)
}

/// Whether a `Decode` of a `width` x `height` picture at `fit` is `.tooLarge`, known before it is decoded: the source
/// is past [`wb_host::MOST_PIXELS`], or what it would answer is past one blob's cap.
pub fn decode_too_large(width: u32, height: u32, fit: u32) -> bool {
    let (w, h) = wb_host::fitted(width, height, fit);
    u64::from(width) * u64::from(height) > wb_host::MOST_PIXELS || picture_refusal(w, h).is_some()
}

/// Why blobs of `sizes` (new ones) may not join the `held` bytes a record already carries (N028): one over the blob cap,
/// or all of them past the record's cap. `None` when they may.
pub fn refusal_with(held: u64, sizes: &[u64], caps: BlobCaps) -> Option<String> {
    if let Some(why) = sizes.iter().find_map(|&s| refusal(s, caps)) {
        return Some(why);
    }
    let total = held.saturating_add(sizes.iter().sum::<u64>());
    (total > caps.record).then(|| {
        format!(
            "{total} bytes of blobs would be in the record (it holds {held} already), over the cap of {} bytes for all of a record's blobs",
            caps.record
        )
    })
}

/// Why a record of `inputs` may not be written (N028): a blob over the blob cap, or all of them over the record's, either
/// of which [`read_json`] would refuse; `None` when it may.
pub(crate) fn record_refusal(inputs: &[Input], caps: BlobCaps) -> Option<String> {
    let mut hashes = BTreeSet::new();
    for input in inputs {
        held_hashes(&input.json_value(), &mut hashes);
    }
    let sizes: Vec<u64> = hashes.iter().filter_map(|h| blob::size(h)).map(|n| n as u64).collect();
    if let Some(why) = sizes.iter().find_map(|&s| refusal(s, caps)) {
        return Some(why);
    }
    let total: u64 = sizes.iter().sum();
    (total > caps.record).then(|| {
        format!(
            "the record's blobs are {total} bytes together, over the cap of {} bytes for all of a record's blobs",
            caps.record
        )
    })
}

/// The bytes of the blobs `inputs` name, each counted once: what a record written from them would carry.
pub fn recorded_bytes(inputs: &[Input]) -> u64 {
    let mut hashes = BTreeSet::new();
    for input in inputs {
        held_hashes(&input.json_value(), &mut hashes);
    }
    hashes.iter().filter_map(|h| blob::size(h)).map(|n| n as u64).sum()
}

/// Holds each blob of a `blobs` object for this process, each checked against its hash and the caps ([`BlobCaps::DEFAULT`]).
pub fn read_json(j: Option<&Value>) -> Result<(), String> {
    read_json_within(j, BlobCaps::DEFAULT)
}

/// [`read_json`] under `caps`. A blob's size is judged from its base64 text before it is decoded, so a forged huge one
/// costs no memory; every blob is read and judged before any is held, so a refused record leaves the store as it was.
pub fn read_json_within(j: Option<&Value>, caps: BlobCaps) -> Result<(), String> {
    let Some(j) = j.filter(|j| !matches!(j, Value::Null)) else {
        return Ok(());
    };
    let Value::Object(fields) = j else {
        return Err("$.blobs: expected an object of base64 text".into());
    };
    let mut read = Vec::new();
    let mut total = 0u64;
    for (hash, v) in fields.iter() {
        let at = format!("$.blobs.{hash}");
        let text = v.as_str().ok_or_else(|| format!("{at}: expected base64 text"))?;
        // the decoded length is within two bytes of three for each four digits (padding takes up to two)
        let digits = text.bytes().filter(|b| !b.is_ascii_whitespace()).count() as u64;
        let least = digits / 4 * 3 - u64::from(digits >= 4) * 2;
        if let Some(why) = refusal(least, caps) {
            return Err(format!("{at}: {why}"));
        }
        let bytes = base64::decode(text).ok_or_else(|| format!("{at}: expected base64 text"))?;
        if sha256_hex(&bytes) != *hash {
            return Err(format!("{at}: the blob's bytes do not match its hash"));
        }
        if let Some(why) = refusal(bytes.len() as u64, caps) {
            return Err(format!("{at}: {why}"));
        }
        total += bytes.len() as u64;
        if total > caps.record {
            return Err(format!(
                "$.blobs: {total} bytes of blobs by `{hash}`, over the cap of {} bytes for all of a record's blobs",
                caps.record
            ));
        }
        read.push(bytes);
    }
    read.into_iter().for_each(|b| {
        blob::put(b);
    });
    Ok(())
}
