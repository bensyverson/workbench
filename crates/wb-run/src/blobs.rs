//! The blobs a record carries (bench/HOST.md `[host.blob]`): a log names a file's bytes by their hash, so the record
//! stores them, and a replay on another machine and another engine reaches the same hashes from the record alone.

use crate::log::RunLog;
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
pub(crate) fn to_json(log: &RunLog) -> Option<Value> {
    let mut hashes = BTreeSet::new();
    for input in &log.inputs {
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

/// Holds each blob of a `blobs` object for this process, each checked against its hash.
pub fn read_json(j: Option<&Value>) -> Result<(), String> {
    let Some(j) = j.filter(|j| !matches!(j, Value::Null)) else {
        return Ok(());
    };
    let Value::Object(fields) = j else {
        return Err("$.blobs: expected an object of base64 text".into());
    };
    for (hash, v) in fields.iter() {
        let at = format!("$.blobs.{hash}");
        let bytes = v
            .as_str()
            .and_then(base64::decode)
            .ok_or_else(|| format!("{at}: expected base64 text"))?;
        if sha256_hex(&bytes) != *hash {
            return Err(format!("{at}: the blob's bytes do not match its hash"));
        }
        blob::put(bytes);
    }
    Ok(())
}
