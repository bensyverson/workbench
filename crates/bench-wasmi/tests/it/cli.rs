//! `wb bench run` and `wb bench play` with the wasmi engine as the host's compiler: the same rows,
//! exit codes and records as the tree walker (the node tests of the check cdylib, on wasmi).

use crate::case::OneFile;
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_base::{Value, parse};

thread_local! {
    static COMPILER: &'static RefCell<Compiler> = Box::leak(Box::new(RefCell::new(bench_wasmi::compiler())));
}

struct Answer {
    code: i32,
    stderr: String,
    stdout: String,
}

fn wb(argv: &[&str], text: &str) -> Answer {
    let host = OneFile(text.to_string(), COMPILER.with(|c| *c));
    let args: Vec<String> = argv.iter().map(ToString::to_string).collect();
    let out = wb_commands::run_cli(&args, &host);
    Answer {
        code: match out.exit {
            wb_commands::Exit::Ok => 0,
            e => e as i32,
        },
        stderr: out.stderr,
        stdout: out.stdout,
    }
}

const SRC: &str = r#"bench 1
fn half(x: int) -> int fails { if x % 2 != 0 { fail("odd") }
return x / 2 }
fn bad(z: int) -> int { return 10 / z }
fn spin() { while true { } }
record P { x: int, tag: String }
fn mk(n: int) -> P { return P(x: n * 2, tag: "t") }
fn xs() -> [String] { return ["a", "bc"] }
fn near(x: f64, y: f64) -> f64 { return hypot(x, y) + sin(x) }
fn table() -> int { let m: [Set<int>: int] = [Set([1]): 2]
return m.count }
"#;

#[test]
fn engine_wasm_prints_the_tree_walkers_rows_failures_and_traps() {
    for (func, args) in [
        ("half", Some("[4]")),
        ("half", Some("[3]")),
        ("bad", Some("[0]")),
        ("bad", Some("[5]")),
        ("spin", None),
        ("mk", Some("[21]")),
        ("xs", None),
        ("near", Some("[3.0, 4.0]")),
    ] {
        let run = |engine: &str| {
            let mut argv = vec!["bench", "run", "f.bench", func];
            argv.extend(args);
            argv.extend(["--engine", engine, "--steps", "20000"]);
            wb(&argv, SRC)
        };
        let want = run("tree");
        for engine in ["ir", "lir", "wasm"] {
            let got = run(engine);
            assert_eq!(got.stdout, want.stdout, "{func} {args:?} on {engine}");
            assert_eq!(got.code, want.code, "{func} {args:?} on {engine}");
            assert_eq!(got.stderr, want.stderr, "{func} {args:?} on {engine}");
        }
    }
}

#[test]
fn a_program_the_lowering_refuses_runs_on_the_ir_interpreter_and_the_run_says_so() {
    let tree = wb(&["bench", "run", "f.bench", "table", "--engine", "tree"], SRC);
    let wasm = wb(&["bench", "run", "f.bench", "table", "--engine", "wasm"], SRC);
    assert_eq!(wasm.stdout, tree.stdout);
    assert_eq!(wasm.code, 0);
    assert!(
        wasm.stderr.contains("`table` ran on the IR interpreter: "),
        "{}",
        wasm.stderr
    );
}

/// The run really went through wasmi: a compiled run leaves no note, and the module is in the cache.
#[test]
fn a_compiled_run_leaves_no_note_and_a_module_in_the_cache() {
    let host_compiler = COMPILER.with(|c| *c);
    let got = wb(&["bench", "run", "f.bench", "mk", "[21]", "--engine", "wasm"], SRC);
    assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{}", got.stderr);
    assert!(host_compiler.borrow().cached() >= 1, "the compiler holds the module");
}

const PLAY: &str = r#"bench 1
union Tree { leaf(n: int), node(l: Tree, r: Tree) }
record Osc { level: f64, xs: [int] }
let boost = param(10, in: 0...100)
pub builder B { x: int = 0 }
record State {
  osc: Osc,
  n: int = 0,
  out gain = osc.level,
  held: Param<int>,
  tree: Tree = .leaf(n: 0),
  seen: Set<int> = Set<int>(),
  counts: [String: int] = [String: int](),
  pair: (int, String) = (1, "a"),
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(osc: Osc(level: 1.5, xs: [int]()), held: boost) }
  fn step(st: inout State, p: B, t: Time) {
    st.n += 1
    st.osc.level += 0.5
    st.osc.xs = [st.n, st.n + 1]
    st.seen.insert(st.n % 5)
    st.counts["k{st.n % 4}"] = st.n
    st.tree = .node(l: .leaf(n: st.n), r: .leaf(n: 1))
    st.pair = (st.n, "n{st.n % 3}")
  }
  fn text(st: State, p: B) -> String { return "n {st.n} gain {st.held.value}" }
}
pub let b = B()
"#;

const FM_SYNTH: &str = r#"bench 1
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

fn play(engine: &str, src: &str, program: &str, until: &str) -> Answer {
    wb(
        &[
            "bench",
            "play",
            "f.bench",
            "--program",
            program,
            "--until",
            until,
            "--json",
            "--engine",
            engine,
        ],
        src,
    )
}

/// The run's JSON without the engine report, which differs by design, and that report.
fn record(a: &Answer) -> (Value, Value) {
    let Value::Object(mut j) = parse(&a.stdout).unwrap_or_else(|e| panic!("{e:?}: {}", a.stdout)) else {
        panic!("an object: {}", a.stdout)
    };
    let engine = j.remove("engine").expect("an engine report");
    (engine, Value::Object(j))
}

fn used(engine: &Value) -> &str {
    engine.get("used").and_then(Value::as_str).unwrap_or("?")
}

fn same_record(src: &str, program: &str, until: &str) -> (Value, Value) {
    let (tree, wasm) = (play("tree", src, program, until), play("wasm", src, program, until));
    assert_eq!(tree.code, wasm.code, "{}", wasm.stderr);
    let ((_, a), (engine, b)) = (record(&tree), record(&wasm));
    assert_eq!(wb_base::canonical(&b), wb_base::canonical(&a));
    (engine, b)
}

#[test]
fn bench_play_on_wasm_plays_the_hooks_compiled_and_gives_the_tree_walkers_record() {
    let (engine, rest) = same_record(PLAY, "b", "20");
    assert_eq!(used(&engine), "wasm", "{engine:?}");
    assert!(
        rest.get("steps").and_then(Value::as_array).unwrap().len() >= 80,
        "a run of 80 steps"
    );
}

#[test]
fn a_program_the_compiler_refuses_plays_on_the_ir_interpreter_and_says_why() {
    // `==` on a `Param` is not compiled (bench-lir README, "Refusals").
    let src = PLAY.replace(
        "return \"n {st.n} gain {st.held.value}\"",
        "return \"n {st.n} gain {st.held.value} {st.held == boost}\"",
    );
    let (engine, _) = same_record(&src, "b", "20");
    assert_eq!(used(&engine), "ir");
    assert!(
        engine
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("")
            .contains("compiler cannot run it"),
        "{engine:?}"
    );
}

#[test]
fn a_step_that_draws_from_the_rng_plays_compiled_with_the_tree_walkers_record() {
    let src = PLAY.replace(
        "fn step(st: inout State, p: B, t: Time) {",
        "fn step(st: inout State, p: B, t: Time, rng: inout Rng) {\n    let r = rng.next()\n    st.n += int(r * 3.0)",
    );
    let (engine, _) = same_record(&src, "b", "20");
    assert_eq!(used(&engine), "wasm", "{engine:?}");
}

#[test]
fn a_trapped_compiled_step_stops_the_run_with_the_tree_walkers_record() {
    let src = PLAY.replace(
        "    st.n += 1\n",
        "    st.n += 1\n    if st.n == 6 {\n      let empty = [int]()\n      st.n = empty[3]\n    }\n",
    );
    let (engine, rest) = same_record(&src, "b", "20");
    assert_eq!(used(&engine), "wasm", "{engine:?}");
    assert!(
        rest.get("stopped").is_some_and(|s| *s != Value::Null),
        "the run stopped in a step"
    );
}

#[test]
fn an_fm_shaped_tick_program_plays_compiled_with_the_tree_walkers_record() {
    let (engine, _) = same_record(FM_SYNTH, "synth", "10");
    assert_eq!(used(&engine), "wasm", "{engine:?}");
}
