//! The composed run's timeline under a byte budget (leaf `kYkKWX`): the workbench's budget is one
//! budget for the whole run, divided between its parts and the run itself, and a thinned composed
//! run rewinds to the state and hashes an unthinned one would have.

use super::*;
use crate::composed::{Composed, PartRec, WireRec};
use crate::log::HashEvery;
use crate::run::{CHECKPOINT_BUDGET, RunOptions};
use bench_check::{MemorySources, check};

/// Two ticking parts and a value wire: the producer's `level` feeds the consumer's `warm`.
const GEN: &str = r#"bench 1
export builder Gen { }
record GState { out level: f64, steps: int = 0 }
pub language Gen {
  fn clock(p: Gen) -> Clock { return .tick(seconds: 1) }
  fn init(p: Gen) -> GState { return GState(level: 0.0, steps: 0) }
  fn step(st: inout GState, p: Gen) {
    st.steps += 1
    st.level = f64(st.steps)
  }
}
pub let gen = Gen()
"#;

const SINK: &str = r#"bench 1
export builder Sink { }
record SState { got: f64 = 0.0, steps: int = 0 }
pub language Sink {
  fn clock(p: Sink) -> Clock { return .tick(seconds: 1) }
  fn init(p: Sink) -> SState { return SState(got: 0.0, steps: 0) }
  fn step(st: inout SState, p: Sink, warm: f64 = 0.0) {
    st.steps += 1
    st.got = warm
  }
}
pub let sink = Sink()
"#;

/// A producer of a nested list: a 100 x 100 `[[int]]`, a fresh one each step, on a value wire.
const GRID_GEN: &str = r#"bench 1
export builder Gen { }
record GState { out grid: [[int]], steps: int = 0 }
pub language Gen {
  fn clock(p: Gen) -> Clock { return .tick(seconds: 1) }
  fn init(p: Gen) -> GState { return GState(grid: [[0]], steps: 0) }
  fn step(st: inout GState, p: Gen) {
    st.steps += 1
    st.grid = List(100, (i) => List(100, (j) => i * 100 + j))
  }
}
pub let gen = Gen()
"#;

const GRID_SINK: &str = r#"bench 1
export builder Sink { }
record SState { got: [[int]] = [[0]], steps: int = 0 }
pub language Sink {
  fn clock(p: Sink) -> Clock { return .tick(seconds: 1) }
  fn init(p: Sink) -> SState { return SState() }
  fn step(st: inout SState, p: Sink, warm: [[int]] = [[0]]) {
    st.steps += 1
    st.got = warm
  }
}
pub let sink = Sink()
"#;

const ENTRY: &str = r#"bench 1
use gen { Gen }
use sink { Sink }
"#;

fn composed(from: &str) -> Composed {
    let part = |name: &str, package: &str| PartRec {
        name: name.to_string(),
        package: package.to_string(),
        clock: "tick 1/1".to_string(),
        ports: Vec::new(),
        frames: Vec::new(),
    };
    Composed {
        workbench: "w".to_string(),
        parts: vec![part("gen", "gen"), part("sink", "sink")],
        order: vec!["gen".to_string(), "sink".to_string()],
        wires: vec![wire(from, "sink.in.warm")],
        param_wires: Vec::new(),
        params: Vec::new(),
        edges: Vec::new(),
        clock: "display".to_string(),
        page_controls: Vec::new(),
        hidden: Vec::new(),
        page: None,
    }
}

fn wire(from: &str, to: &str) -> WireRec {
    WireRec {
        from: from.to_string(),
        to: to.to_string(),
        kind: "value",
        from_type: String::new(),
        to_type: String::new(),
        delay: false,
        overflow: None,
        renames: Vec::new(),
        sets: Vec::new(),
        conversions: Vec::new(),
        queue: None,
    }
}

fn start(options: RunOptions<'static>) -> WorkbenchRun<'static> {
    start_with(GEN, SINK, "gen.out.level", options)
}

fn start_with(
    gen_src: &'static str,
    sink_src: &'static str,
    from: &'static str,
    options: RunOptions<'static>,
) -> WorkbenchRun<'static> {
    let sources: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("gen", gen_src)
            .with_package("sink", sink_src),
    ));
    let ck: &'static bench_check::Checked = Box::leak(Box::new(check("main.bench", ENTRY, sources)));
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let composed: &'static Composed = Box::leak(Box::new(composed(from)));
    WorkbenchRun::start(ck, composed, options).expect("starts")
}

fn s(n: i64) -> Seconds {
    Seconds::new(n, 1).expect("seconds")
}

/// The workbench's budget is one budget: each part and the run itself get an equal share, so the
/// checkpoints of the whole workbench stay under it (leaf `kYkKWX`: each part had its own whole
/// budget).
#[test]
fn a_composed_run_divides_one_budget_between_its_parts_and_itself() {
    let run = start(RunOptions::default());
    let share = CHECKPOINT_BUDGET / 3;
    assert_eq!(run.checkpoint_budget, share, "the run's own share");
    for name in run.part_names() {
        assert_eq!(
            run.part(name).expect("a part").checkpoint_budget(),
            share,
            "part {name}'s share"
        );
    }
}

/// A composed checkpoint counts a wire's value all the way down: a nested array's elements, not
/// only its outermost node, are what the budget counts (leaf `kYkKWX`: a `[[int]]` wire measured
/// as one array and the composed run grew without bound).
#[test]
fn a_composed_checkpoint_counts_a_nested_wire_value() {
    let grid = wb_base::Value::Array(
        (0..1000)
            .map(|i| wb_base::Value::Array((0..100).map(|j| wb_base::Value::Number((i * 100 + j) as f64)).collect()))
            .collect(),
    );
    let nested = super::checkpoint_bytes(&[], &[Some(grid)]);
    let flat = 100_000 * std::mem::size_of::<wb_base::Value>();
    assert!(
        nested >= flat,
        "100,000 numbers cost their values, not one array's node: {nested} < {flat}"
    );
    // a scalar still measures as the one value it is, plus the checkpoint's own node
    assert_eq!(
        super::checkpoint_bytes(&[], &[Some(wb_base::Value::Number(1.0))]),
        std::mem::size_of::<wb_base::Value>() + 64
    );
}

/// A composed run counts a nested wire's bytes toward its budget: a 100 x 100 `[[int]]` each
/// instant, deep-cloned into every checkpoint, thins the composed checkpoints — the outermost
/// node alone would measure a few KB and keep them all (leaf `kYkKWX`).
#[test]
fn a_composed_run_counts_a_nested_wire_toward_its_budget() {
    let options = RunOptions {
        checkpoint_every: Seconds::ZERO,
        ..RunOptions::default()
    };
    let mut straight = start_with(GRID_GEN, GRID_SINK, "gen.out.grid", options);
    straight.checkpoint_budget = usize::MAX;
    straight.run_until(s(3));
    let straight_cps = straight.checkpoints().len();
    let mut thinned = start_with(GRID_GEN, GRID_SINK, "gen.out.grid", options);
    // room for well under one grid's true size (about 1.5 MB), well over its outermost node's
    thinned.checkpoint_budget = 1 << 17;
    thinned.run_until(s(3));
    assert!(
        thinned.checkpoints().len() < 4 && thinned.checkpoints().len() < straight_cps,
        "the nested bytes thin the composed checkpoints: {:?} of {}",
        thinned.checkpoints().len(),
        straight_cps
    );
}

/// A thinned composed run is the unthinned run: a rewind replays from what stays and lands on the
/// same instant hashes and the same part states (leaf `kYkKWX`).
#[test]
fn a_thinned_composed_run_rewinds_to_the_same_hashes_as_an_unthinned_one() {
    let options = RunOptions {
        checkpoint_every: Seconds::ZERO,
        hash_every: HashEvery::Step,
        ..RunOptions::default()
    };
    let mut straight = start(options);
    straight.run_until(s(5));
    let hashes = |run: &WorkbenchRun| run.hashes().iter().map(|h| (h.t, h.parts.clone())).collect::<Vec<_>>();
    let states: Vec<_> = straight
        .part_names()
        .iter()
        .map(|p| wb_base::canonical(&straight.state_json(p).expect("a state")))
        .collect();
    let straight_cps = straight.checkpoints().len();

    // the same run, everything thinned to the floor: a checkpoint or two each, spread or not
    let mut thinned = start(options);
    thinned.checkpoint_budget = 1;
    for i in 0..thinned.parts.len() {
        thinned.parts[i].set_checkpoint_budget(1);
    }
    thinned.run_until(s(5));
    assert!(
        thinned.checkpoints().len() < straight_cps,
        "the composed run's own checkpoints thinned"
    );
    // a rewind into the thinned-out past replays from what stays
    thinned.rewind(s(2), Later::Drop);
    thinned.run_until(s(5));
    assert_eq!(hashes(&thinned), hashes(&straight), "every instant hashes as before");
    let after: Vec<_> = thinned
        .part_names()
        .iter()
        .map(|p| wb_base::canonical(&thinned.state_json(p).expect("a state")))
        .collect();
    assert_eq!(after, states, "the parts land on the states the run would have");
}
