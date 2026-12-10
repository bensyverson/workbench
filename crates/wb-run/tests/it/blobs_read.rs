//! The record's `blobs` map on read: a blob held under a hash it does not match, a key that is not the lowercase hash, or
//! data that is not base64 text is refused; a record that names a blob it does not carry never replays as if nothing were wrong.

use crate::common;
use bench_rt::blob;
use common::{checked, json, s};
use wb_run::{EngineKind, Input, Run, RunOptions, RunRecord, replay};

const SUM: &str = "
use host { File, asBytes }
record State { total: int }
pub builder B { speed: int in 1...5 = 1 }
pub language B {
  fn init(p: B) -> State { return State(total: 0) }
  fn step(st: inout State, p: B, files: [File max 2]) {
    for f in files { for x in f.blob.asBytes() { st.total += int(x) } }
  }
}
pub let b = B()
";

/// The blob store is the process's: a test that empties it holds the others off.
static STORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn record_text() -> String {
    let mut run = Run::start(checked(SUM), "b", RunOptions::default()).unwrap();
    let (hash, size) = blob::put(b"hello".to_vec());
    let f = format!(r#"{{"name": "n", "media": "text/plain", "blob": {{"size": {size}, "hash": "{hash}"}}}}"#);
    run.input(Input::event(s(1, 4), "files", json(&f))).unwrap();
    run.run_until(s(1, 2)).unwrap();
    run.record().to_text()
}

#[test]
fn a_record_that_names_a_blob_it_does_not_carry_is_not_replayed_as_if_nothing_were_wrong() {
    let _g = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let text = record_text();
    let b64 = wb_base::base64::encode(b"hello");
    let carried = format!("\"{b64}\"");
    assert!(text.contains(&carried), "the record carries the blob: {text}");
    let stripped = text.replace(&carried, "\"\"");
    blob::clear();
    // an empty blob hashes to something else: refused on read
    assert!(RunRecord::from_json(&wb_base::parse(&stripped).unwrap()).is_err());
    // the blobs member gone altogether
    let at = text.find("\"blobs\"").expect("blobs");
    let end = at + text[at..].find('}').unwrap();
    let mut gone = text.clone();
    gone.replace_range(at..=end, "\"blobs\":{}");
    let record = RunRecord::from_json(&wb_base::parse(&gone).unwrap()).unwrap();
    let opts = RunOptions {
        engine: EngineKind::Tree,
        ..RunOptions::default()
    };
    if let Ok(rp) = replay(checked(SUM), &record, opts) {
        assert!(rp.diverged.is_some(), "replayed with no bytes and no divergence");
    }
}

#[test]
fn a_blobs_member_that_is_not_exactly_the_hash_and_base64_is_refused_or_read_as_atob_does() {
    let _g = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let text = record_text();
    let good = wb_base::base64::encode(b"hello");
    let hash = wb_base::sha256_hex(b"hello");
    let read = |t: &str| RunRecord::from_json(&wb_base::parse(t).unwrap());
    assert!(
        read(&text.replace(&hash, &hash.to_uppercase())).is_err(),
        "an uppercase key"
    );
    assert!(
        read(&text.replace(&format!("\"{good}\""), "5")).is_err(),
        "data that is not text"
    );
    let spaced = format!("{} {}", &good[..4], &good[4..]);
    assert!(
        read(&text.replace(&good, &spaced)).is_ok(),
        "whitespace in base64 is skipped"
    );
}
