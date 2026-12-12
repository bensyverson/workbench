//! The engine seam: a run's record is the same on bench-eval (the tree walker), on the IR
//! interpreter and on the compiled hooks (the LIR interpreter, the state resident in a session's
//! region and hashed there): the init hash, every rebuild's init hash, every step's instant, hash and inputs,
//! the emitted records, where it stopped, and the state and text after it, at the default budget
//! and with each of steps, depth and cells cut one short of what a step used. A build the IR does
//! not lower falls back to bench-eval with the reason; a step that traps on the IR interpreter
//! (which moves the state into the step) gives back the last good state.

use crate::common;
use crate::leg_files;
use crate::parity;
use crate::seeded;

use bench_check::Checked;
use bench_rt::Budget;
use common::{c_backend, checked, json, s};
use leg_files::checked_leg;
use wb_run::{EngineKind, Input, Later, Run, RunError, RunOptions, hex};

const ENGINES: [EngineKind; 4] = [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C];

/// The engines a run is held against the tree on.
const OTHERS: [EngineKind; 3] = [EngineKind::Ir, EngineKind::Lir, EngineKind::C];

#[test]
fn the_seeded_scenario_gives_the_golden_text_on_the_tree_the_ir_and_the_lir_engine() {
    let golden = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/seeded.txt")).unwrap();
    for engine in ENGINES {
        let got = seeded::run_text_with(RunOptions {
            engine,
            c: Some(c_backend()),
            ..RunOptions::default()
        });
        assert_eq!(got, golden, "{engine:?}");
    }
}

/// Every seed's draws are the tree's on the compiled hooks: the `Rng`'s state carries from step
/// to step through the session (a state with its high bit set included).
#[test]
fn the_seeded_scenarios_draws_agree_on_every_seed() {
    for seed in [0u32, 1, 2026, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff, 123_456_789] {
        let ck: &'static Checked = Box::leak(Box::new(bench_check::check(
            "main.bench",
            seeded::SOURCE,
            &bench_check::MemorySources::new(),
        )));
        let hashes = |engine: EngineKind| {
            let mut run = Run::start(
                ck,
                "walker",
                RunOptions {
                    seed,
                    engine,
                    c: Some(c_backend()),
                    ..RunOptions::default()
                },
            )
            .unwrap();
            assert_eq!(run.engine().used, engine, "seed {seed}: {:?}", run.engine().reason);
            let _ = run.run_until(s(2, 1));
            run.hashes()
                .iter()
                .map(|h| (h.t.text(), hex(&h.hash.expect("hashed every step"))))
                .collect::<Vec<_>>()
        };
        let want = hashes(EngineKind::Tree);
        assert!(!want.is_empty());
        assert_eq!(hashes(EngineKind::Lir), want, "seed {seed}");
        assert_eq!(hashes(EngineKind::C), want, "seed {seed}");
    }
}

fn options(engine: EngineKind, budget: Budget) -> RunOptions<'static> {
    RunOptions {
        engine,
        budget,
        c: Some(c_backend()),
        ..RunOptions::default()
    }
}

/// Everything a run's record and its reads give, one line each.
fn record_lines(run: &mut Run) -> Vec<String> {
    parity::record_lines(run)
}

/// A script's run on `engine` under `budget` (the native host: no compiler), the start's refusal
/// or the record's lines and the run; a run that fell back from `engine` fails the test.
fn scripted(
    ck: &'static Checked,
    program: &'static str,
    inputs: &[Input],
    until: (i64, i64),
    engine: EngineKind,
    budget: Budget,
) -> Result<(Vec<String>, Run<'static>), RunError> {
    let script = parity::Script {
        program,
        inputs: inputs.to_vec(),
        until,
    };
    parity::scripted(native(), ck, &script, engine, budget).unwrap_or_else(|e| panic!("{e}"))
}

/// The native host: the tree held against the IR interpreter, the LIR engine and the C engine.
fn native() -> parity::Host<'static> {
    parity::Host {
        others: &OTHERS,
        compiler: None,
        c: Some(c_backend()),
    }
}

/// The script held on every engine, at the default budget and with each budget cut one short.
fn same_on_both(ck: &'static Checked, script: &parity::Script) -> usize {
    parity::same_on_all(native(), ck, script).unwrap_or_else(|e| panic!("{e}"))
}

fn ev(t: (i64, i64), case: &str, value: &str) -> Input {
    parity::ev(t, case, value)
}

#[test]
fn the_playground_legs_give_the_same_record_on_every_engine() {
    let mut stopped = 0;
    for (leg, program) in [("langplay-sonnet", "lisp"), ("langplay-haiku", "playground")] {
        stopped += same_on_both(checked_leg(leg, "playground.bench"), &parity::playground(program));
    }
    assert!(stopped >= 2, "the cuts stopped {stopped} runs in a step");
}

fn the_data_legs_give_the_same_record_on_every_engine(legs: &[&str]) {
    let mut stopped = 0;
    for leg in legs {
        stopped += same_on_both(checked_leg(leg, "sales.bench"), &parity::data());
    }
    assert!(stopped >= legs.len(), "the cuts stopped {stopped} runs in a step");
}

/// The fast suite's sample of the two legs below: the first.
#[test]
fn the_first_data_leg_gives_the_same_record_on_every_engine() {
    the_data_legs_give_the_same_record_on_every_engine(&["data-sonnet"]);
}

#[test]
#[ignore = "prerelease"]
fn the_data_legs_give_the_same_record_on_every_engine_both() {
    the_data_legs_give_the_same_record_on_every_engine(&["data-sonnet", "data-haiku"]);
}

/// The seeded scenario, with its `Rng` draws, held on every engine at each cut budget.
#[test]
fn the_seeded_scenario_gives_the_same_record_on_every_engine() {
    let ck: &'static Checked = Box::leak(Box::new(bench_check::check(
        "main.bench",
        seeded::SOURCE,
        &bench_check::MemorySources::new(),
    )));
    let stopped = same_on_both(ck, &parity::seeded());
    assert!(stopped >= 1, "the cuts stopped {stopped} runs in a step");
}

/// The FM-shaped fixtures give one record on every engine, at the default budget and with each
/// budget cut one short; the compiled engine ran them (`scripted` fails on a fallback).
#[test]
fn the_fm_shaped_programs_give_the_same_record_on_every_engine() {
    let a = same_on_both(checked(parity::FM_VOICES), &parity::fm_voices());
    let b = same_on_both(checked(parity::FM_SYNTH), &parity::fm_synth());
    assert!(a + b >= 2, "the cuts stopped {a} + {b} runs in a step");
}

/// A ticking Program whose step traps when a `boom` record arrives, after many steps.
const TRAPS: &str = r#"
union Ev { boom, add(n: int) }
pub builder B { }
record State { out n: int = 0, xs: [int] = [int]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, evs: [Ev max 4]) {
    st.n += 1
    st.xs.push(st.n)
    for e in evs {
      match e {
        .boom => {
          let empty = [int]()
          st.n = empty[3]
        }
        .add(n) => { st.n += n }
      }
    }
  }
  fn text(st: State, p: B) -> String { return "n {st.n} of {st.xs.count}" }
}
pub let b = B()
"#;

#[test]
fn a_step_that_traps_leaves_the_last_good_state_on_both_engines() {
    // The trap after 100 steps: past more than one base of the IR's restore.
    for at in [(1, 4), (25, 1), (100, 4)] {
        let inputs = vec![ev((1, 8), "add", r#"{"n": 5}"#), ev(at, "boom", "null")];
        let mut lines = Vec::new();
        for engine in ENGINES {
            let (l, run) = scripted(checked(TRAPS), "b", &inputs, (30, 1), engine, Budget::default()).unwrap();
            let e = run.stopped().expect("the boom traps");
            assert_eq!((e.code, e.t), ("N015", Some(s(at.0, at.1))), "{engine:?}");
            let last = run.hashes().last().map(|h| h.hash);
            lines.push((l, last));
        }
        for l in &lines[1..] {
            assert_eq!(&lines[0], l, "trap at {at:?}");
        }
    }
}

#[test]
fn a_build_the_ir_does_not_lower_runs_on_bench_eval_with_the_reason() {
    let src = r#"
pub builder B { }
record State { out x: f64 = 0.0 }
pub language B {
  fn init(p: B) -> State {
    let f: (f64) -> f64
    f = (x: f64) => x * 2
    return State(x: f(1.0))
  }
  fn text(st: State, p: B) -> String { return "{st.x}" }
}
pub let b = B()
"#;
    let mut run = Run::start(checked(src), "b", options(EngineKind::Ir, Budget::default())).unwrap();
    let used = run.engine().clone();
    assert_eq!((used.requested, used.used), (EngineKind::Ir, EngineKind::Tree));
    let why = used.reason.unwrap_or_default();
    assert!(why.contains("IR"), "{why}");
    assert_eq!(run.text().unwrap(), "2");
    let tree = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    assert_eq!(tree.engine().reason, None);
}

/// A Program that converts an event's value to a `Unit`, an alias of a ranged type (the trapping
/// alternative to `.clamped()`): the values in range and the record they leave on every engine.
const UNITS: &str = r#"
type Unit = f64 in 0.0...1.0
union Ev { set(v: f64) }
pub builder B { }
record State { out n: int = 0, u: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, evs: [Ev max 4]) {
    st.n += 1
    for e in evs {
      match e {
        .set(v) => { st.u = Unit(v) }
      }
    }
  }
  fn text(st: State, p: B) -> String { return "n {st.n} u {st.u}" }
}
pub let b = B()
"#;

#[test]
fn a_range_conversion_gives_the_same_values_on_every_engine() {
    // The range's two ends. JSON inputs cannot carry a nan or an infinity, so those extremes
    // and the integer range are in bench-lir's sweep
    // (crates/bench-lir/tests/it/lower_range_convert.rs).
    let inputs = || {
        vec![
            ev((1, 1), "set", r#"{"v": 0.0}"#),
            ev((2, 1), "set", r#"{"v": 0.25}"#),
            ev((3, 1), "set", r#"{"v": 1.0}"#),
        ]
    };
    let ck = checked(UNITS);
    same_on_both(
        ck,
        &parity::Script {
            program: "b",
            inputs: inputs(),
            until: (4, 1),
        },
    );
    for engine in ENGINES {
        let (_, mut run) = scripted(ck, "b", &inputs(), (4, 1), engine, Budget::default()).unwrap();
        assert!(
            run.text().unwrap().ends_with(" u 1"),
            "{engine:?}: {}",
            run.text().unwrap()
        );
    }
}

/// A Program whose step converts a `u64` past `i64::MAX` ([num.wide]: read by its own
/// signedness, a large positive) and an `f32` value into an `f32` range ([range.type]: an `f32`
/// range holds `f32` values "the same in every way"): the records they leave on every engine.
const WIDE: &str = r#"
type Unit = f64 in 0.0...1.0
type Pt = f32 in -1.0...1.0
type Big = f64 in 0...2e19
union Ev { set(v: f64), big }
pub builder B { }
record State { out n: int = 0, u: f64 = 0.0, p: f32 in -1.0...1.0 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, evs: [Ev max 4]) {
    st.n += 1
    for e in evs {
      match e {
        .set(v) => { st.u = Unit(v) }
        .big => {
          let x: u64 = 18446744073709551615
          st.u = Big(x)
        }
      }
    }
    st.p = Pt(0.1)
  }
  fn text(st: State, p: B) -> String { return "n {st.n} u {st.u} p {st.p}" }
}
pub let b = B()
"#;

#[test]
fn a_wide_u64_and_an_f32_range_conversion_give_the_same_values_on_every_engine() {
    let inputs = || {
        vec![
            ev((1, 1), "big", "null"),
            ev((2, 1), "set", r#"{"v": 0.5}"#),
            ev((3, 1), "big", "null"),
        ]
    };
    let ck = checked(WIDE);
    same_on_both(
        ck,
        &parity::Script {
            program: "b",
            inputs: inputs(),
            until: (4, 1),
        },
    );
    for engine in ENGINES {
        let (_, mut run) = scripted(ck, "b", &inputs(), (4, 1), engine, Budget::default()).unwrap();
        let text = run.text().unwrap();
        // The last step's `big` left the u64::MAX read as a large positive. The `p` field shows
        // "0.1" either way (an f32 formats so); the rounding itself is held by the per-step state
        // hashes `same_on_both` compares: an unrounded 0.1 would hash apart from the f32 one.
        assert!(text.ends_with("u 18446744073709552000 p 0.1"), "{engine:?}: {text}");
    }
}

#[test]
fn a_range_conversion_out_of_range_traps_on_every_engine() {
    // One past each end (the next double past 1, and a value below 0); as above, nan and the
    // integer range are in bench-lir's sweep.
    for (v, at) in [("1.0000000000000002220446049250313", (2, 1)), ("-1e-15", (3, 1))] {
        let inputs = vec![
            ev((1, 1), "set", r#"{"v": 0.5}"#),
            ev(at, "set", &format!(r#"{{"v": {v}}}"#)),
        ];
        let mut lines = Vec::new();
        for engine in ENGINES {
            let (l, run) = scripted(checked(UNITS), "b", &inputs, (5, 1), engine, Budget::default()).unwrap();
            let e = run.stopped().expect("the conversion traps");
            assert_eq!(e.code, "N015", "{engine:?}");
            assert!(e.message.contains("conversion"), "{engine:?}: {}", e.message);
            lines.push(l);
        }
        for l in &lines[1..] {
            assert_eq!(&lines[0], l, "the records differ for {v}");
        }
    }
}

/// A build the compiler refuses (`==` on a `Param`, which would compare reference slots) runs on
/// the IR interpreter and the run says why; the record is the tree's.
#[test]
fn a_build_the_compiler_refuses_runs_on_the_ir_with_the_reason() {
    let src = r#"
pub builder B { }
record Cfg { speed: Param<f64> }
record State { out same: bool = false }
let boost = param(1.0, in: 0.0...10.0)
let cfg: Cfg = Cfg(speed: boost)
pub language B {
  fn init(p: B) -> State { return State(same: cfg.speed == boost) }
  fn text(st: State, p: B) -> String { return "{st.same}" }
}
pub let b = B()
"#;
    {
        let engine = EngineKind::Lir;
        let mut run = Run::start(checked(src), "b", options(engine, Budget::default())).unwrap();
        let used = run.engine().clone();
        assert_eq!((used.requested, used.used), (engine, EngineKind::Ir), "{engine:?}");
        let why = used.reason.unwrap_or_default();
        assert!(why.contains("Param"), "{why}");
        let mut tree = Run::start(checked(src), "b", RunOptions::default()).unwrap();
        assert_eq!(run.text().unwrap(), tree.text().unwrap());
        assert_eq!(hex(&run.init_hash()), hex(&tree.init_hash()));
    }
}

/// A rebuild to a new text of the same program stays on the engine asked for (natively on the LIR
/// engine; the compiled engine's own run is in `bench-wasm-check/tests/run_parity.test.mjs`).
#[test]
fn a_rebuild_of_an_unchanged_program_stays_on_the_engine() {
    for engine in OTHERS {
        assert_eq!(parity::rebuild_of_an_unchanged_program(native(), engine), Ok(2));
    }
}

/// A param read live by a hook, held in a constant's field, and read by a constant (which
/// rebuilds), on both engines.
const PARAMS: &str = r#"
pub builder B { }
record Cfg { speed: Param<f64> }
record State { out x: f64 = 0.0, out k: f64 = 0.0 }
let boost = param(1.0, in: 0.0...10.0)
let cfg: Cfg = Cfg(speed: boost)
let base: f64 = boost.value * 3.0
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: B) -> State { return State(k: base) }
  fn step(st: inout State, p: B) { st.x += boost.value + cfg.speed.value }
  fn text(st: State, p: B) -> String { return "x {st.x} k {st.k}" }
}
pub let b = B()
"#;

#[test]
fn params_reach_the_ir_engine_live_and_through_a_rebuild() {
    let inputs = vec![
        Input::param(s(3, 4), "boost", json("2")),
        Input::param(s(9, 4), "boost", json("4")),
    ];
    let mut texts = Vec::new();
    for engine in ENGINES {
        let (l, run) = scripted(checked(PARAMS), "b", &inputs, (3, 1), engine, Budget::default()).unwrap();
        assert_eq!(run.engine().used, engine);
        assert!(
            run.revision() > 1,
            "{engine:?}: a constant reads the param, so it rebuilds"
        );
        texts.push(l);
    }
    for t in &texts[1..] {
        assert_eq!(&texts[0], t);
    }
    assert!(texts[1].iter().any(|l| l.contains("k 12")), "{:?}", texts[1]);
}

/// Like `TRAPS`, with a constant that reads a param, so a param input rebuilds.
const TRAPS_REBUILD: &str = r#"
union Ev { boom, add(n: int) }
pub builder B { }
let k = param(1.0, in: 0.0...10.0)
let base: f64 = k.value * 3.0
record State { out n: int = 0, out b: f64 = 0.0, xs: [int] = [int]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(b: base) }
  fn step(st: inout State, p: B, evs: [Ev max 4]) {
    st.n += 1
    st.xs.push(st.n)
    for e in evs {
      match e {
        .boom => {
          let empty = [int]()
          st.n = empty[3]
        }
        .add(n) => { st.n += n }
      }
    }
  }
  fn text(st: State, p: B) -> String { return "n {st.n} b {st.b}" }
}
pub let b = B()
"#;

/// After a trapped step the state, text and hash are the last good ones; then a rewind past it and
/// a rebuild (a param a constant reads) go on from there: every engine gives the tree's record.
#[test]
fn a_rewind_and_a_rebuild_after_a_trapped_step_agree_on_every_engine() {
    let mut records = Vec::new();
    for engine in ENGINES {
        let mut run = Run::start(checked(TRAPS_REBUILD), "b", options(engine, Budget::default())).unwrap();
        assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
        run.input(ev((1, 8), "add", r#"{"n": 5}"#)).unwrap();
        run.input(ev((25, 1), "boom", "null")).unwrap();
        let ran = run.run_until(s(30, 1));
        assert!(run.stopped().is_some(), "{engine:?}: the boom traps ({ran:?})");
        let after_trap = (
            wb_base::canonical(&run.state_json()),
            run.text(),
            run.hashes().last().map(|h| hex(&h.hash.expect("hashed every step"))),
        );
        run.rewind(s(10, 1), Later::Drop).unwrap();
        run.input(Input::param(s(11, 1), "k", json("2"))).unwrap();
        let ran = run.run_until(s(20, 1));
        assert!(run.revision() > 1, "{engine:?}: the param rebuilds");
        let mut lines = record_lines(&mut run);
        lines.push(format!("after trap {after_trap:?}; then {ran:?}"));
        records.push(lines);
    }
    for r in &records[1..] {
        assert_eq!(&records[0], r);
    }
}
