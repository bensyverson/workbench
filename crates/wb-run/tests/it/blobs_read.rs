//! The record's `blobs` map on read: a key that is not the lowercase hash, or data that is not base64 text, is
//! refused. (The test that a record naming a blob it does not carry never replays as if nothing were wrong empties
//! the blob store, so it is in its own test binary, `tests/blob_clear.rs` — leaf 8ikpVC.)

use crate::common;
use bench_rt::blob;
use common::{checked, json, s};
use wb_run::{Input, Run, RunOptions, RunRecord};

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

fn record_text() -> String {
    let mut run = Run::start(checked(SUM), "b", RunOptions::default()).unwrap();
    let (hash, size) = blob::put(b"hello".to_vec());
    let f = format!(r#"{{"name": "n", "media": "text/plain", "blob": {{"size": {size}, "hash": "{hash}"}}}}"#);
    run.input(Input::event(s(1, 4), "files", json(&f))).unwrap();
    run.run_until(s(1, 2)).unwrap();
    run.record().to_text()
}

#[test]
fn a_blobs_member_that_is_not_exactly_the_hash_and_base64_is_refused_or_read_as_atob_does() {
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
