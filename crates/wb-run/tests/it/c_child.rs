//! The C engine's child process failing: a crash or a hang stops the run with a report, and the
//! run goes on being readable. (A trap in the child is a trap like any engine's: `engines.rs`.)
//! `timed_` since a hang is a wait.

use crate::common::{checked, json, s};
use bench_child::{CEngine, Sabotage};
use std::path::Path;
use std::time::{Duration, Instant};
use wb_run::{EngineKind, HashEvery, Input, Run, RunOptions, hex};

const COUNTER: &str = r#"
pub builder B { }
record State { out n: int = 0, xs: [int] = [int]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) {
    st.n += 1
    st.xs.push(st.n)
  }
  fn text(st: State, p: B) -> String { return "n {st.n} of {st.xs.count}" }
}
pub let b = B()
"#;

fn engine() -> CEngine {
    CEngine::discover()
        .unwrap_or_else(|e| panic!("{e}"))
        .cache_at(Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
}

/// The run on a child with `engine`'s fault in it, run past the fault: its stop's code and message, the text and the
/// hash of the state it still holds, and the same run's on the tree up to the last good step.
fn stopped_by(engine: &CEngine) -> (String, String) {
    let ck = checked(COUNTER);
    let mut run = Run::start(
        ck,
        "b",
        RunOptions {
            engine: EngineKind::C,
            c: Some(engine),
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, EngineKind::C, "{:?}", run.engine().reason);
    let _ = run.run_until(s(5, 1));
    let e = run.stopped().expect("the fault stops the run").clone();
    let good = run.hashes().last().expect("steps before the fault").clone();
    let mut tree = Run::start(ck, "b", RunOptions::default()).unwrap();
    let _ = tree.run_until(good.t);
    assert_eq!(
        hex(&good.hash.unwrap()),
        hex(&tree.hashes().last().unwrap().hash.unwrap())
    );
    assert_eq!(
        run.text().unwrap(),
        tree.text().unwrap(),
        "the last good state is read back"
    );
    (e.code.to_string(), e.message)
}

#[test]
fn a_child_that_crashes_stops_the_run_with_a_report() {
    // the clock, init and two steps, then a bad access
    let (code, message) = stopped_by(&engine().sabotage(Sabotage::Crash(5)));
    assert_eq!(code, "N004", "{message}");
    assert!(message.contains("child process crashed (signal 11)"), "{message}");
}

#[test]
fn timed_a_child_that_hangs_is_killed_and_reported() {
    let engine = engine().sabotage(Sabotage::Hang(5)).timeout(Duration::from_millis(300));
    let since = Instant::now();
    let (code, message) = stopped_by(&engine);
    assert_eq!(code, "N004", "{message}");
    assert!(message.contains("did not answer in 300ms and was killed"), "{message}");
    assert!(since.elapsed() < Duration::from_secs(10), "{:?}", since.elapsed());
}

const SUM: &str = "
use host { File, asBytes }
record State { total: int }
pub builder B { speed: int in 1...5 = 1 }
pub language B {
  fn init(p: B) -> State { return State(total: 0) }
  fn step(st: inout State, p: B, files: [File max 2]) {
    for f in files { for x in f.blob.asBytes() { st.total += int(x) } }
  }
  fn text(st: State, p: B) -> String { return \"{st.total}\" }
}
pub let b = B()
";

/// A blob is the parent's to hold: the child asks for its size and bytes while the step runs.
#[test]
fn a_step_in_the_child_reads_a_blob_the_parent_holds() {
    let (hash, size) = bench_rt::blob::put((0..=255u8).cycle().take(70_000).collect());
    let file = format!(r#"{{"name": "n", "media": "text/plain", "blob": {{"size": {size}, "hash": "{hash}"}}}}"#);
    let backend = engine();
    let run = |kind: EngineKind| {
        let options = RunOptions {
            engine: kind,
            c: Some(&backend),
            ..RunOptions::default()
        };
        let mut run = Run::start(checked(SUM), "b", options).unwrap();
        assert_eq!(run.engine().used, kind, "{:?}", run.engine().reason);
        run.input(Input::event(s(1, 4), "files", json(&file))).unwrap();
        run.run_until(s(1, 2)).unwrap();
        (run.text().unwrap(), hex(&run.hashes().last().unwrap().hash.unwrap()))
    };
    let got = run(EngineKind::C);
    assert_eq!(got, run(EngineKind::Tree));
    assert_ne!(got.0, "0");
}

/// A run of `COUNTER` to T = 1 on a child that goes away after answering its sixth call (the clock, `init`, four
/// steps), and the same run on the tree walker.
fn run_then_lose(backend: &CEngine, hash_every: HashEvery) -> (Run<'_>, Run<'static>) {
    let options = RunOptions {
        engine: EngineKind::C,
        c: Some(backend),
        hash_every,
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(COUNTER), "b", options).unwrap();
    run.run_until(s(3, 4)).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let tree_options = RunOptions {
        hash_every,
        ..RunOptions::default()
    };
    let mut tree = Run::start(checked(COUNTER), "b", tree_options).unwrap();
    tree.run_until(s(3, 4)).unwrap();
    (run, tree)
}

#[test]
fn timed_a_child_lost_between_calls_loses_no_state_and_is_rewound_past() {
    let backend = engine().sabotage(Sabotage::Exit(6));
    let (mut run, mut tree) = run_then_lose(&backend, HashEvery::End);
    assert_eq!(run.state_json(), tree.state_json());
    assert_eq!(run.record().hashes, tree.record().hashes);
    run.rewind(s(1, 2), wb_run::Later::Drop).unwrap();
    tree.rewind(s(1, 2), wb_run::Later::Drop).unwrap();
    assert_eq!(run.state_json(), tree.state_json());
}

#[test]
fn timed_a_step_that_finds_the_child_gone_says_it_crashed_and_the_run_rewinds_past_it() {
    let backend = engine().sabotage(Sabotage::Exit(6));
    let (mut run, mut tree) = run_then_lose(&backend, HashEvery::End);
    let e = run.run_until(s(5, 4)).expect_err("the child is gone");
    assert_eq!(e.code, "N004", "{}", e.message);
    assert!(
        e.message.contains("child process crashed (exit code 7)"),
        "{}",
        e.message
    );
    assert_eq!(run.state_json(), tree.state_json(), "the last good state");
    assert_eq!(run.record().hashes, tree.record().hashes);
    run.rewind(s(1, 2), wb_run::Later::Drop).unwrap();
    run.run_until(s(3, 4)).unwrap();
    tree.rewind(s(1, 2), wb_run::Later::Drop).unwrap();
    tree.run_until(s(3, 4)).unwrap();
    assert_eq!(run.record().hashes, tree.record().hashes);
}

/// With a hash at every step the parent has read the state before the child goes, so the first to find out is the
/// rewind's write.
#[test]
fn timed_a_rewind_is_the_first_to_find_the_child_gone() {
    let backend = engine().sabotage(Sabotage::Exit(6));
    let (mut run, mut tree) = run_then_lose(&backend, HashEvery::Step);
    run.rewind(s(1, 2), wb_run::Later::Drop).unwrap();
    tree.rewind(s(1, 2), wb_run::Later::Drop).unwrap();
    assert_eq!(run.state_json(), tree.state_json());
    assert_eq!(run.record().hashes, tree.record().hashes);
}

/// The waits on the child that twenty more steps of `source` cost, once it is under way.
fn trips_over_twenty_steps(source: &str) -> u64 {
    let backend = engine();
    let options = RunOptions {
        engine: EngineKind::C,
        c: Some(&backend),
        hash_every: HashEvery::End,
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(source), "b", options).unwrap();
    assert_eq!(run.engine().used, EngineKind::C, "{:?}", run.engine().reason);
    run.run_until(s(5, 1)).unwrap();
    let before = backend.round_trips();
    run.run_until(s(10, 1)).unwrap();
    backend.round_trips() - before
}

/// A step waits for its hook's call and for the block each port's list is written into; the session's own reads and
/// its drops cost no wait of their own.
#[test]
fn a_step_waits_on_the_child_for_its_calls_and_little_else() {
    let none = trips_over_twenty_steps(COUNTER);
    assert!(none <= 20 + 8, "{none} waits in 20 steps with no ports");
    let one = trips_over_twenty_steps(SUM);
    assert!(one <= 20 * 2 + 8, "{one} waits in 20 steps with a port");
}

/// A file whose bytes the store does not hold: the child reads a blob that is gone, and the run says the
/// blob is missing — not that the region is out of memory (leaf 8ikpVC, kXF32O).
#[test]
fn a_missing_blob_is_reported_as_a_missing_blob() {
    let hash = wb_base::sha256_hex(b"nowhere");
    let file = format!(r#"{{"name": "n", "media": "text/plain", "blob": {{"size": 7, "hash": "{hash}"}}}}"#);
    let backend = engine();
    let mut run = Run::start(
        checked(SUM),
        "b",
        RunOptions {
            engine: EngineKind::C,
            c: Some(&backend),
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, EngineKind::C, "{:?}", run.engine().reason);
    run.input(Input::event(s(1, 4), "files", json(&file))).unwrap();
    let e = run.run_until(s(1, 2)).expect_err("a missing blob stops the run");
    assert_eq!(e.code.to_string(), "N004");
    assert!(
        e.message.contains("no blob under that hash"),
        "the run says which blob is missing: {}",
        e.message
    );
}
