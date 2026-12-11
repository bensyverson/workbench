//! A picked file in a run (bench/HOST.md `[host.blob]`, `[host.blob-read]`, converge agreement 7): the same result and
//! hashes on every engine, and a record that carries its blobs, so it replays with nothing else.

use crate::common;
use bench_check::MemorySources;
use bench_rt::blob;
use common::{checked, json, s};
use wb_run::{EngineKind, Input, Run, RunOptions, RunRecord, Source, replay};

const SUM: &str = "
use host { File, asBytes, window, asText }
record State { total: int, name: String, head: int, text: String, size: i64 }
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

/// The blob store is the process's: a test that empties it (another machine) holds the others off.
static STORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn held() -> std::sync::MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

fn file_json(name: &str, bytes: &[u8]) -> String {
    let (hash, size) = blob::put(bytes.to_vec());
    format!(r#"{{"name": "{name}", "media": "text/plain", "blob": {{"size": {size}, "hash": "{hash}"}}}}"#)
}

fn picked(engine: EngineKind) -> Run<'static> {
    let ck = checked(SUM);
    let mut run = Run::start(
        ck,
        "b",
        RunOptions {
            engine,
            c: Some(crate::common::c_backend()),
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

#[test]
fn a_program_that_sums_a_picked_files_bytes_agrees_on_every_engine() {
    let _held = held();
    let want = picked(EngineKind::Tree);
    let state = want.state_json();
    let text = wb_base::canonical(&state);
    assert!(text.contains(r#""total":532"#), "104+101+108+108+111: {text}");
    assert!(text.contains(r#""size":"5""#) && text.contains(r#""head":2"#), "{text}");
    assert!(
        text.contains(r#""name":"notes.txt""#) && text.contains(r#""text":"hello""#),
        "{text}"
    );
    for engine in [EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let run = picked(engine);
        assert_eq!(wb_base::canonical(&run.state_json()), text, "{engine:?}");
        assert_eq!(run.hashes(), want.hashes(), "{engine:?}");
    }
}

/// The reviewer's bug, confirmed for a Program and a workbench alike: a person picks a file, then
/// edits the text. On a `.demand` Program the rebuild always ran `init`, so the picked file was gone
/// from the state although the form still showed its name. The edit keeps the state the pick made,
/// as it does on every other clock.
#[test]
fn a_picked_file_survives_an_edit_of_a_demand_program() {
    let _held = held();
    let text = |speed: i64| {
        format!(
            r#"bench 1
use host {{ File, asBytes }}
record State {{ total: int, name: String }}
pub builder B {{ speed: int in 1...5 = 1 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .demand }}
  fn init(p: B) -> State {{ return State(total: 0, name: "") }}
  fn step(st: inout State, p: B, files: [File max 2]) {{
    for f in files {{
      st.name = f.name
      for x in f.blob.asBytes() {{ st.total += int(x) }}
    }}
  }}
}}
pub let b = B().speed({speed})
"#
        )
    };
    let provider = Box::leak(Box::new(MemorySources::new()));
    let src = Source::new(provider, "main.bench", Box::leak(text(1).into_boxed_str()));
    let mut run = Run::start_source(&src, "b", RunOptions::default()).expect("starts");
    let f = file_json("notes.txt", b"hello");
    run.input(Input::event(s(1, 4), "files", json(&f))).expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    let state = wb_base::canonical(&run.state_json());
    assert!(state.contains(r#""name":"notes.txt""#), "{state}");
    assert!(state.contains(r#""total":532"#), "{state}");
    run.rebuild_now(&text(2)).expect("takes it");
    assert_eq!(run.revision(), 2);
    let after = wb_base::canonical(&run.state_json());
    assert!(
        after.contains(r#""name":"notes.txt""#),
        "the picked file is gone from the state: {after}"
    );
    assert!(after.contains(r#""total":532"#), "{after}");
}

#[test]
fn bytes_that_are_not_text_read_as_none() {
    let _held = held();
    let ck = checked(SUM);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    let f = file_json("bin", &[0xFF, 0xFE, 0x00]);
    run.input(Input::event(s(1, 4), "files", json(&f))).unwrap();
    run.run_until(s(1, 2)).unwrap();
    let text = wb_base::canonical(&run.state_json());
    assert!(
        text.contains(r#""text":"not text""#) && text.contains(r#""total":509"#),
        "{text}"
    );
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
                c: Some(crate::common::c_backend()),
                ..RunOptions::default()
            },
        )
        .unwrap();
        assert!(rp.diverged.is_none(), "{engine:?}: {:?}", rp.diverged);
        assert_eq!(rp.run.engine().used, engine, "{:?}", rp.run.engine().reason);
        assert_eq!(rp.run.hashes(), run.hashes(), "{engine:?}");
    }
}

#[test]
fn a_record_whose_blob_does_not_match_its_hash_is_refused() {
    let _held = held();
    let run = picked(EngineKind::Tree);
    let text = run.record().to_text();
    let hash = wb_base::sha256_hex(b"hello");
    let bad = text.replace(&wb_base::base64::encode(b"hello"), &wb_base::base64::encode(b"jello"));
    assert_ne!(bad, text, "the blob's bytes are in the record: {hash}");
    let e = RunRecord::from_json(&wb_base::parse(&bad).unwrap()).expect_err("refused");
    assert!(e.contains("blob") && e.contains("hash"), "{e}");
}

#[test]
fn a_blob_prints_as_its_first_six_digits_and_its_size() {
    let _held = held();
    let ck = checked(
        "
use host { File }
record State { last: File?, blob: Blob? }
pub builder B { speed: int in 1...5 = 1 }
pub language B {
  fn init(p: B) -> State { return State(last: none, blob: none) }
  fn step(st: inout State, p: B, files: [File max 2]) {
    for f in files { st.last = f
      st.blob = f.blob }
  }
}
pub let b = B()
"
        .replace("use host { File }", "use host { File, Blob }")
        .as_str(),
    );
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    let f = file_json("notes.txt", b"hello");
    run.input(Input::event(s(1, 4), "files", json(&f))).unwrap();
    run.run_until(s(1, 2)).unwrap();
    let shown = run.state().show_in(ck);
    assert!(shown.contains("blob 2cf24d (5 bytes)"), "{shown}");
    assert!(shown.contains("notes.txt"), "{shown}");
}

/// The page's core (compiled, in wasm) plays the same Program and file in `web/test/files-core.test.mjs`: both hold
/// the one hash in `web/test/fixtures/file-sum.hash`, so the engines here and the page agree.
#[test]
fn the_hash_the_page_core_is_held_to_is_every_engines_hash() {
    let _held = held();
    let program = include_str!("../../../../web/test/fixtures/file-sum.bench");
    let want = include_str!("../../../../web/test/fixtures/file-sum.hash").trim();
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let ck = Box::leak(Box::new(bench_check::check(
            "file-sum.bench",
            program,
            &bench_check::MemorySources::new(),
        )));
        assert!(ck.ok(), "{:#?}", ck.diagnostics);
        let mut run = Run::start(
            ck,
            "b",
            RunOptions {
                engine,
                c: Some(crate::common::c_backend()),
                ..RunOptions::default()
            },
        )
        .unwrap();
        let f = file_json("notes.txt", b"hello");
        run.input(Input::event(s(1, 1000), "files", json(&f))).unwrap();
        assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
        run.run_until(s(1, 2)).unwrap();
        let record = run.record();
        let last = record.hashes.last().and_then(|h| h.hash).expect("a final hash");
        assert_eq!(wb_run::hex(&last), want, "{engine:?}");
    }
}

/// A picked file is gone from the state after an edit on a `.demand` clock, while the same edit keeps
/// it on a tick clock: `Fresh::keep_state_of` (`src/run/epoch.rs`) runs `init` on every demand
/// rebuild, and a consumed File record is not re-applied, so the new state is `init`'s alone. This is
/// the recorded deviation of 2026-12-07 (delivery decisions, `TLXWIk`), pending confirmation; the
/// finding and the options: [project/2026-12-10-demand-file-lost-on-edit](../../../../project/2026-12-10-demand-file-lost-on-edit.md).
#[test]
fn a_picked_file_survives_an_edit_on_a_demand_clock() {
    let _held = held();
    let provider = Box::leak(Box::new(bench_check::MemorySources::new()));
    let src = Source::new(
        provider,
        "main.bench",
        Box::leak(format!("bench 1{SUM}").into_boxed_str()),
    );
    let mut run = Run::start_source(&src, "b", RunOptions::default()).expect("starts");
    let f = file_json("notes.txt", b"hello");
    run.input(Input::event(s(1, 4), "files", json(&f))).expect("logged");
    run.run_until(s(1, 4)).expect("runs");
    assert_eq!(
        run.state_json().get("name"),
        Some(&wb_base::Value::String("notes.txt".into())),
        "the pick reached the state"
    );
    run.rebuild_now(&format!(
        "bench 1{}",
        SUM.replace("speed: int in 1...5 = 1", "speed: int in 1...5 = 2")
    ))
    .expect("takes it");
    assert_eq!(
        run.state_json().get("name"),
        Some(&wb_base::Value::String("notes.txt".into())),
        "the edit kept the picked file"
    );
}
