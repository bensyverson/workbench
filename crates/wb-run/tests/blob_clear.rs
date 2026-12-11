//! The tests that empty the process's blob store (`bench_rt::blob::clear`) live here, in their own test binary —
//! their own process (leaf 8ikpVC). The `it` binary runs every other wb-run test in parallel threads over the one
//! blob store, and a clear in one thread takes the bytes from the runs another thread is stepping: kXF32O's C child
//! read a blob that was gone and called it "the region is out of memory". The project's rule keeps one `it` binary
//! per crate, and a file left out of it is one that needs its own process — this is one. Within this binary the
//! tests are threads too, so they still hold the store off from each other with `STORE`.

#[path = "common/mod.rs"]
mod common;

use bench_rt::blob;
use common::{c_backend, checked, json, s};
use wb_run::{EngineKind, Input, Run, RunOptions, RunRecord, replay};

/// The blob store is the process's: a test that empties it (another machine) holds the others off.
static STORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn held() -> std::sync::MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A Program that picks a file and holds its name, bytes and text (`it/host_file.rs`'s `SUM`, moved with the test
/// that empties the store).
const SUM: &str = "
use host { File, asBytes, window, asText }
record State { total: int, keep name: String, head: int, text: String, size: i64 }
pub builder B { speed: int in 1...5 = 1 }
pub language B {
  fn init(p: B) -> State { return State(total: 0, name: \"\", head: 0, text: \"\", size: 0) }
  fn step(st: inout State, p: B, files: [File max 2]) {
    for f in files {
      st.name = f.name
      st.size = f.blob.size
      for x in f.blob.asBytes() { st.total += int(x) }
      st.head = f.blob.window(1, 2).count
      st.text = f.blob.asText() ?? \"not text\"
    }
  }
}
pub let b = B()
";

/// A Program that only sums a file's bytes (`it/blobs_read.rs`'s `SUM`, moved with its clearing test).
const SIMPLE: &str = "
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

fn file_json(name: &str, bytes: &[u8]) -> String {
    let (hash, size) = blob::put(bytes.to_vec());
    format!("{{\"name\": \"{name}\", \"media\": \"text/plain\", \"blob\": {{\"size\": {size}, \"hash\": \"{hash}\"}}}}")
}

fn picked(engine: EngineKind) -> Run<'static> {
    let ck = checked(SUM);
    let mut run = Run::start(
        ck,
        "b",
        RunOptions {
            engine,
            c: Some(c_backend()),
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    let f = file_json("notes.txt", b"hello");
    run.input(Input::event(s(1, 4), "files", json(&f))).unwrap();
    run.run_until(s(1, 2)).unwrap();
    run
}

/// A run of `SIMPLE` with a file picked, as its record.
fn record_text() -> String {
    let mut run = Run::start(checked(SIMPLE), "b", RunOptions::default()).unwrap();
    let (hash, size) = blob::put(b"hello".to_vec());
    let f =
        format!("{{\"name\": \"n\", \"media\": \"text/plain\", \"blob\": {{\"size\": {size}, \"hash\": \"{hash}\"}}}}");
    run.input(Input::event(s(1, 4), "files", json(&f))).unwrap();
    run.run_until(s(1, 2)).unwrap();
    run.record().to_text()
}

#[test]
fn a_record_of_a_run_with_a_picked_file_replays_on_another_engine_from_the_record_alone() {
    let _held = held();
    let run = picked(EngineKind::Tree);
    let text = run.record().to_text();
    assert!(text.contains(r#""blobs""#), "the record stores the blob: {text}");
    // another machine: nothing held but the record
    blob::clear();
    let record = RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    for engine in [EngineKind::Ir, EngineKind::Lir, EngineKind::Tree, EngineKind::C] {
        let rp = replay(
            checked(SUM),
            &record,
            RunOptions {
                engine,
                c: Some(c_backend()),
                ..RunOptions::default()
            },
        )
        .unwrap();
        assert!(rp.diverged.is_none(), "{engine:?}: {:?}", rp.diverged);
        assert_eq!(rp.run.engine().used, engine, "{engine:?}: {:?}", rp.run.engine().reason);
        assert_eq!(rp.run.hashes(), run.hashes(), "{engine:?}");
    }
}

#[test]
fn a_record_that_names_a_blob_it_does_not_carry_is_not_replayed_as_if_nothing_were_wrong() {
    let _held = held();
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
    if let Ok(rp) = replay(checked(SIMPLE), &record, opts) {
        assert!(rp.diverged.is_some(), "replayed with no bytes and no divergence");
    }
}
