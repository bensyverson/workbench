//! The engine seam: a run's record is the same on bench-eval (the tree walker), on the IR
//! interpreter and on the compiled hooks (the LIR interpreter, the state resident in a session's
//! region and hashed there): the init hash, every rebuild's init hash, every step's instant, hash and inputs,
//! the emitted records, where it stopped, and the state and text after it, at the default budget
//! and with each of steps, depth and cells cut one short of what a step used. A build the IR does
//! not lower falls back to bench-eval with the reason; a step that traps on the IR interpreter
//! (which moves the state into the step) gives back the last good state.

use crate::common;
use crate::leg_files;
use crate::seeded;

use bench_check::Checked;
use bench_rt::Budget;
use common::{checked, json, s};
use leg_files::checked_leg;
use wb_run::{EngineKind, Input, Later, Run, RunError, RunOptions, hex, replay};

const ENGINES: [EngineKind; 3] = [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir];

/// The engines a run is held against the tree on.
const OTHERS: [EngineKind; 2] = [EngineKind::Ir, EngineKind::Lir];

#[test]
fn the_seeded_scenario_gives_the_golden_text_on_the_tree_and_the_ir() {
    let golden = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/seeded.txt")).unwrap();
    for engine in [EngineKind::Tree, EngineKind::Ir] {
        assert_eq!(seeded::run_text_on(engine), golden, "{engine:?}");
    }
}

/// The seeded scenario's `step` draws from the `Rng` (`rng.next()`), a call the lowering does not
/// compile yet ("change next", bench-lir's README, "Refusals"): asked for on the compiled hooks it
/// runs on the IR interpreter and says why (the golden text itself is held on the IR above). When
/// `next` is lowered, put the compiled engine in `the_seeded_scenario_gives_the_golden_text_on_the_tree_and_the_ir`
/// and drop this test (leaf `4t2h3R`'s criterion `GoR` waits for it).
#[test]
fn the_seeded_scenario_falls_back_from_the_compiled_hooks_with_the_reason() {
    let ck: &'static Checked = Box::leak(Box::new(bench_check::check(
        "main.bench",
        seeded::SOURCE,
        &bench_check::MemorySources::new(),
    )));
    let run = Run::start(
        ck,
        "walker",
        RunOptions {
            seed: 2026,
            engine: EngineKind::Lir,
            ..RunOptions::default()
        },
    )
    .unwrap();
    let used = run.engine().clone();
    assert_eq!((used.requested, used.used), (EngineKind::Lir, EngineKind::Ir));
    assert!(
        used.reason.unwrap_or_default().contains("next"),
        "the reason names the form"
    );
}

fn options(engine: EngineKind, budget: Budget) -> RunOptions<'static> {
    RunOptions {
        engine,
        budget,
        ..RunOptions::default()
    }
}

/// Everything a run's record and its reads give, one line each.
fn record_lines(run: &mut Run) -> Vec<String> {
    let mut out = vec![format!("init {}", hex(&run.init_hash()))];
    for h in run.rebuild_inits() {
        out.push(format!("rebuild init {}", hex(h)));
    }
    for h in run.hashes() {
        out.push(format!("step {} {} {:?}", h.t.text(), hex(&h.hash), h.inputs));
    }
    for e in run.emitted() {
        out.push(format!("emitted {} {} {:?}", e.t.text(), e.port, e.record));
    }
    out.push(format!("stopped {:?}", run.stopped()));
    out.push(format!("notes {:?}", run.notes()));
    out.push(format!("state {}", wb_base::canonical(&run.state_json())));
    out.push(format!("text {:?}", run.text()));
    out
}

/// A script's run on `engine` under `budget`: the start's refusal, or the record's lines and
/// what the last `run_until` gave.
fn scripted(
    ck: &'static Checked,
    program: &str,
    inputs: &[Input],
    until: (i64, i64),
    engine: EngineKind,
    budget: Budget,
) -> Result<(Vec<String>, Run<'static>), RunError> {
    let mut run = Run::start(ck, program, options(engine, budget))?;
    assert_eq!(run.engine().used, engine, "{program}: {:?}", run.engine().reason);
    for i in inputs {
        run.input(i.clone()).unwrap();
    }
    let ran = run.run_until(s(until.0, until.1));
    let mut lines = record_lines(&mut run);
    lines.push(format!("ran {ran:?}"));
    Ok((lines, run))
}

fn lines_of(r: &Result<(Vec<String>, Run<'static>), RunError>) -> Result<Vec<String>, RunError> {
    match r {
        Ok((l, _)) => Ok(l.clone()),
        Err(e) => Err(e.clone()),
    }
}

/// The script on every engine at the default budget, then with each of steps, depth and cells
/// one short of the most a step used; gives how many cut runs stopped in a step.
fn same_on_both(ck: &'static Checked, program: &str, inputs: &[Input], until: (i64, i64)) -> usize {
    let full = scripted(ck, program, inputs, until, EngineKind::Tree, Budget::default()).unwrap();
    for other in OTHERS {
        let got = scripted(ck, program, inputs, until, other, Budget::default());
        assert_eq!(
            Ok(full.0.clone()),
            lines_of(&got),
            "{program}: default budget on {other:?}"
        );
        let record = full.1.record();
        let rp = replay(ck, &record, options(other, Budget::default())).unwrap();
        assert!(
            rp.diverged.is_none(),
            "{program}: the tree's record on {other:?}: {:?}",
            rp.diverged
        );
    }
    let peak = full.1.peak();
    let d = Budget::default();
    // A count no step used (a step that allocates nothing) has nothing to cut.
    let cuts = [
        (peak.steps > 0).then(|| Budget {
            steps: peak.steps - 1,
            ..d
        }),
        (peak.depth > 0).then(|| Budget {
            depth: peak.depth - 1,
            ..d
        }),
        (peak.cells > 0).then(|| Budget {
            cells: peak.cells - 1,
            ..d
        }),
    ];
    let mut stopped = 0;
    for b in cuts.into_iter().flatten() {
        let tree = scripted(ck, program, inputs, until, EngineKind::Tree, b);
        for other in OTHERS {
            let got = scripted(ck, program, inputs, until, other, b);
            assert_eq!(lines_of(&tree), lines_of(&got), "{program}: cut to {b:?} on {other:?}");
        }
        if let Ok((_, run)) = &tree {
            assert!(
                run.stopped().is_some(),
                "{program}: {b:?} is one short of a step, which traps"
            );
            stopped += 1;
        }
    }
    stopped
}

fn ev(t: (i64, i64), case: &str, value: &str) -> Input {
    Input::event(s(t.0, t.1), case, json(value))
}

#[test]
fn the_playground_legs_give_the_same_record_on_both_engines() {
    let mut stopped = 0;
    for (leg, program) in [("langplay-sonnet", "lisp"), ("langplay-haiku", "playground")] {
        let mut inputs = vec![
            ev((1, 2), "pick", r#"{"language": "logic", "example": 2}"#),
            ev((1, 1), "select", r#"{"node": 1}"#),
            ev((3, 2), "depth", r#"{"levels": 3}"#),
            ev((2, 1), "grammar", r#"{"text": "x <- 'y'"}"#),
        ];
        for k in 1..=10 {
            inputs.push(ev((5, 2), "source", &format!(r#"{{"text": "(+ {k} 1)"}}"#)));
        }
        stopped += same_on_both(checked_leg(leg, "playground.bench"), program, &inputs, (3, 1));
    }
    assert!(stopped >= 2, "the cuts stopped {stopped} runs in a step");
}

#[test]
fn the_data_legs_give_the_same_record_on_both_engines() {
    let mut stopped = 0;
    for leg in ["data-sonnet", "data-haiku"] {
        let inputs = vec![
            Input::param(s(1, 2), "minUnits", json("120")),
            ev((1, 1), "pick", r#"{"table": "big", "row": 4}"#),
            Input::param(s(3, 2), "minUnits", json("10")),
            ev((2, 1), "pick", r#"{"table": "monthly", "row": 3}"#),
            ev((2, 1), "pick", r#"{"table": "monthly", "row": 1}"#),
        ];
        stopped += same_on_both(checked_leg(leg, "sales.bench"), "sales", &inputs, (3, 1));
    }
    assert!(stopped >= 2, "the cuts stopped {stopped} runs in a step");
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
record State { out x: f64 in 0.0...1.0 = 0.0 }
fn wide() -> f64 { return 2.5 }
pub language B {
  fn init(p: B) -> State { return State(x: wide().clamped()) }
  fn text(st: State, p: B) -> String { return "{st.x}" }
}
pub let b = B()
"#;
    let mut run = Run::start(checked(src), "b", options(EngineKind::Ir, Budget::default())).unwrap();
    let used = run.engine().clone();
    assert_eq!((used.requested, used.used), (EngineKind::Ir, EngineKind::Tree));
    let why = used.reason.unwrap_or_default();
    assert!(why.contains("IR"), "{why}");
    assert_eq!(run.text().unwrap(), "1");
    let tree = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    assert_eq!(tree.engine().reason, None);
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
    assert_eq!(texts[0], texts[1]);
    assert_eq!(texts[0], texts[2]);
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
            run.hashes().last().map(|h| hex(&h.hash)),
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

/// An FM-shaped Program: a demand-clock voice manager taking key events (a list of voices, bounded,
/// notes held and released).
const FM_VOICES: &str = r#"
union Key { down(note: int, vel: f64), up(note: int) }
record Voice { note: int, phase: f64, env: f64, held: bool }
pub builder Mgr { }
record Voices { out active: int = 0, voices: [Voice] = [Voice](), age: int = 0 }
pub language Mgr {
  fn clock(p: Mgr) -> Clock { return .demand }
  fn init(p: Mgr) -> Voices { return Voices() }
  fn step(st: inout Voices, p: Mgr, keys: [Key max 8]) {
    st.age += 1
    for k in keys {
      match k {
        .down(note, vel) => {
          if st.voices.count < 8 {
            st.voices.push(Voice(note: note, phase: 0.0, env: vel, held: true))
          }
        }
        .up(note) => {
          var i = 0
          while i < st.voices.count {
            if st.voices[i].note == note { st.voices[i].held = false }
            i += 1
          }
        }
      }
    }
    st.active = st.voices.count
  }
  fn text(st: Voices, p: Mgr) -> String { return "{st.active} voices after {st.age}" }
}
pub let mgr = Mgr()
"#;

/// An FM-shaped tick Program: each step renders a block of samples through a two-operator chain
/// (a modulator into a carrier) into its state.
const FM_SYNTH: &str = r#"
pub builder Synth { ratio: f64 = 2.0, index: f64 = 1.5 }
record State { out n: int = 0, phase: f64 = 0.0, block: [f64] = [f64](), peak: f64 = 0.0 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State() }
  fn step(st: inout State, p: Synth, t: Time) {
    var out = [f64]()
    var ph = st.phase
    for _ in 0..<16 {
      let mod = sin(ph * p.ratio) * p.index
      let s = sin(ph + mod)
      out.push(s)
      if s > st.peak { st.peak = s }
      ph += 0.05
    }
    st.phase = ph
    st.block = out
    st.n += 1
  }
  fn text(st: State, p: Synth) -> String { return "block {st.n} peak {st.peak:.4}" }
}
pub let synth = Synth()
"#;

/// The FM-shaped fixtures give one record on every engine, at the default budget and with each
/// budget cut one short; the compiled engine ran them (`scripted` asserts no fallback).
#[test]
fn the_fm_shaped_programs_give_the_same_record_on_every_engine() {
    let voices = vec![
        ev((1, 4), "down", r#"{"note": 60, "vel": 0.8}"#),
        ev((1, 2), "down", r#"{"note": 64, "vel": 0.5}"#),
        ev((1, 2), "up", r#"{"note": 60}"#),
        ev((1, 1), "down", r#"{"note": 67, "vel": 1.0}"#),
        ev((3, 2), "up", r#"{"note": 64}"#),
    ];
    let a = same_on_both(checked(FM_VOICES), "mgr", &voices, (2, 1));
    let b = same_on_both(checked(FM_SYNTH), "synth", &[], (3, 1));
    assert!(a + b >= 2, "the cuts stopped {a} + {b} runs in a step");
}
