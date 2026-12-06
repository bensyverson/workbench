//! The engine seam: a run's record is the same on bench-eval (the tree walker) and on the IR
//! interpreter: the init hash, every rebuild's init hash, every step's instant, hash and inputs,
//! the emitted records, where it stopped, and the state and text after it, at the default budget
//! and with each of steps, depth and cells cut one short of what a step used. A build the IR does
//! not lower falls back to bench-eval with the reason; a step that traps on the IR interpreter
//! (which moves the state into the step) gives back the last good state.

mod common;
#[path = "legs/mod.rs"]
mod leg_files;
#[path = "seeded/mod.rs"]
mod seeded;

use bench_check::Checked;
use bench_rt::Budget;
use common::{checked, json, s};
use leg_files::checked_leg;
use wb_run::{EngineKind, Input, Run, RunError, RunOptions, hex, replay};

const ENGINES: [EngineKind; 2] = [EngineKind::Tree, EngineKind::Ir];

#[test]
fn the_seeded_scenario_gives_the_golden_text_on_both_engines() {
    let golden = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/seeded.txt")).unwrap();
    for engine in ENGINES {
        assert_eq!(seeded::run_text_on(engine), golden, "{engine:?}");
    }
}

fn options(engine: EngineKind, budget: Budget) -> RunOptions {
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

/// The script on both engines at the default budget, then with each of steps, depth and cells
/// one short of the most a step used; gives how many cut runs stopped in a step.
fn same_on_both(ck: &'static Checked, program: &str, inputs: &[Input], until: (i64, i64)) -> usize {
    let full = scripted(ck, program, inputs, until, EngineKind::Tree, Budget::default()).unwrap();
    let ir = scripted(ck, program, inputs, until, EngineKind::Ir, Budget::default());
    assert_eq!(Ok(full.0.clone()), lines_of(&ir), "{program}: default budget");
    let record = full.1.record();
    let rp = replay(ck, &record, options(EngineKind::Ir, Budget::default())).unwrap();
    assert!(
        rp.diverged.is_none(),
        "{program}: the tree's record on the IR: {:?}",
        rp.diverged
    );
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
        let ir = scripted(ck, program, inputs, until, EngineKind::Ir, b);
        assert_eq!(lines_of(&tree), lines_of(&ir), "{program}: cut to {b:?}");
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
        assert_eq!(lines[0], lines[1], "trap at {at:?}");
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
    assert!(texts[1].iter().any(|l| l.contains("k 12")), "{:?}", texts[1]);
}
