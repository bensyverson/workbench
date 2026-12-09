//! A `Param` held in a field of a record or a builder (leaf `0731Sg`): the design says a Param is
//! an id of a host-owned value, read live by `.value` (native definitions design, rule 4), so a
//! field that holds one must read what the param is now, and a slider move must not rebuild the
//! Program (and restart its state) for it.

use crate::common;
use common::{checked, json, s};
use wb_run::{Input, Run, RunOptions};

fn program(read: &str) -> String {
    format!(
        r#"
let boost = param(10, in: 0...100)
record Cfg {{ speed: Param<int>, k: int = 1 }}
let cfg: Cfg = Cfg(speed: boost)
pub builder B {{ x: int = 0 }}
record State {{ total: int = 0, steps: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, t: Time) {{
    st.steps += 1
    st.total = {read}
  }}
}}
pub let b = B()
"#
    )
}

fn total(run: &Run) -> f64 {
    run.state_json().get("total").and_then(|v| v.as_f64()).unwrap()
}

/// What holds today: the value is right, because the constant that embeds the param is built again.
#[test]
fn a_param_in_a_record_field_reads_what_the_param_is_now() {
    let ck = checked(&program("cfg.speed.value"));
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 2)).unwrap();
    assert_eq!(total(&run), 10.0);
    run.input(Input::param(s(3, 4), "boost", json("20"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(total(&run), 20.0, "the field reads the param as it is now");
}

/// Rule 4 (a Param is an id read live): a slider that only a hook reads does not restart the state.
/// A Param stored in a field is a reference to the top-level param, so `set_param` reaches it.
#[test]
fn red_probe_a_param_in_a_record_field_does_not_restart_the_state() {
    let ck = checked(&program("cfg.speed.value"));
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 2)).unwrap();
    run.input(Input::param(s(3, 4), "boost", json("20"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(
        run.revision(),
        1,
        "a slider move that only a hook reads does not rebuild"
    );
}

/// Only a constant computed from the param's value still rebuilds: the build reads it.
#[test]
fn a_constant_computed_from_the_params_value_still_rebuilds() {
    let src = program("cfg.k").replace("Cfg(speed: boost)", "Cfg(speed: boost, k: boost.value)");
    let ck = checked(&src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 2)).unwrap();
    assert_eq!(total(&run), 10.0);
    run.input(Input::param(s(3, 4), "boost", json("20"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(run.revision(), 2, "the constant `k` was computed from the value");
    assert_eq!(total(&run), 20.0);
}

/// A slider move that does not rebuild is still in the record: the state's hashes replay.
#[test]
fn a_run_with_a_held_param_moved_replays() {
    let ck = checked(&program("cfg.speed.value"));
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 2)).unwrap();
    run.input(Input::param(s(3, 4), "boost", json("70"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(total(&run), 70.0);
    assert_eq!(run.revision(), 1);
    let again = wb_run::replay(ck, &run.record(), Default::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
}

fn hashes(run: &Run) -> Vec<String> {
    run.hashes().iter().map(|h| format!("{h:?}")).collect()
}

/// A Param kept in the state (it is allowed) reads the live param; a rewind past a checkpoint and
/// forward again, with the later history dropped or kept, and a replay all give the straight run's
/// hashes: the run stays a function of its record.
#[test]
fn a_param_in_the_state_survives_a_rewind_and_a_replay() {
    let src = r#"
let boost = param(10, in: 0...100)
pub builder B { x: int = 0 }
record State { total: int = 0, held: Param<int> }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(held: boost) }
  fn step(st: inout State, p: B, t: Time) { st.total = st.held.value }
}
pub let b = B()
"#;
    let ck = checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    run.input(Input::param(s(5, 4), "boost", json("20"))).unwrap();
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(total(&run), 20.0, "the state's Param reads the live param");
    assert_eq!(run.revision(), 1);
    let straight = hashes(&run);
    let again = wb_run::replay(ck, &run.record(), Default::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    run.rewind(s(1, 1), wb_run::Later::Drop).unwrap();
    run.input(Input::param(s(5, 4), "boost", json("20"))).unwrap();
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(hashes(&run), straight, "rewound, dropped, then the same input");
    run.rewind(s(1, 2), wb_run::Later::Keep).unwrap();
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(hashes(&run), straight, "rewound, the later history kept");
    assert_eq!(total(&run), 20.0);
}

/// A Param held in the state keeps reading live after a rebuild (issue 7QhRmB): `boost` is read
/// by a constant, so its input rebuilds the Program and `init` makes the state again; `speed`,
/// held in the state, set before the rebuild and after it, must read each value, on both
/// engines.
#[test]
fn a_param_in_the_state_reads_live_after_a_rebuild() {
    let src = r#"
let boost = param(1, in: 0...100)
let speed = param(10, in: 0...100)
let base: int = boost.value * 2
pub builder B { x: int = 0 }
record State { total: int = 0, k: int = 0, held: Param<int> }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(k: base, held: speed) }
  fn step(st: inout State, p: B, t: Time) { st.total = st.held.value }
}
pub let b = B()
"#;
    let ck = checked(src);
    for engine in [wb_run::EngineKind::Tree, wb_run::EngineKind::Ir] {
        let options = RunOptions {
            engine,
            ..RunOptions::default()
        };
        let mut run = Run::start(ck, "b", options).unwrap();
        assert_eq!(run.engine().used, engine);
        run.input(Input::param(s(1, 4), "speed", json("20"))).unwrap();
        run.input(Input::param(s(3, 4), "boost", json("5"))).unwrap();
        run.input(Input::param(s(5, 4), "speed", json("30"))).unwrap();
        run.run_until(s(1, 2)).unwrap();
        assert_eq!(total(&run), 20.0, "{engine:?}: before the rebuild");
        run.run_until(s(1, 1)).unwrap();
        assert_eq!(run.revision(), 2, "{engine:?}: a constant reads boost");
        assert_eq!(
            total(&run),
            20.0,
            "{engine:?}: the rebuilt state's Param reads the value set before"
        );
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(total(&run), 30.0, "{engine:?}: and the value set after the rebuild");
        let again = wb_run::replay(ck, &run.record(), options).unwrap();
        assert!(again.diverged.is_none(), "{engine:?}: {:?}", again.diverged);
    }
}

/// The checker lets a package file hold a param of the entry's name; a played value reaches the first of them (the
/// run's `set_param`), so the views' overrides name that one alone and read what the run plays.
#[test]
fn a_played_param_is_overridden_in_the_first_let_of_its_name_only_as_the_run_plays_it() {
    let m = bench_check::MemorySources::new().with_package(
        "pk",
        "bench 1\nlet gain = param(3, in: 0...100)\nexport fn modgain() -> int { return gain.value }\n",
    );
    let entry = r#"bench 1
use pk { modgain }
let gain = param(10, in: 0...100)
record State { a: int = 0, b: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time) {
    st.a = gain.value
    st.b = modgain()
  }
}
pub let b = B()
"#;
    let ck = bench_check::check("main.bench", entry, &m);
    assert!(ck.diagnostics.is_empty(), "the checker takes both lets");
    let over = wb_run::param_overrides(&ck, &[("gain".to_string(), 7.0)]);
    assert_eq!(over.len(), 1, "one let is played");
    assert_eq!(over[0].0.file, bench_check::FileId(0), "the first, the entry's");
    let mut run = Run::start(&ck, "b", RunOptions::default()).unwrap();
    run.input(Input::param(s(3, 4), "gain", json("7"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let state = run.state_json();
    assert_eq!(state.get("a").and_then(|v| v.as_f64()), Some(7.0));
    assert_eq!(
        state.get("b").and_then(|v| v.as_f64()),
        Some(3.0),
        "the run plays the first only"
    );
}
