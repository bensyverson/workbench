//! Resident sessions on wasmi (`session.test.mjs` of the check cdylib): a Program's hooks compiled as
//! the entries of one module, the state kept in a region that outlives each call and hashed from the
//! module's memory by the layout reader, held to bench-eval's hash and trap.

use crate::common::{leg, q, with};
use wb_base::{Value, parse};

const SRC: &str = r#"bench 1
union Tree { leaf(n: int), node(l: Tree, r: Tree) }
record Osc { level: f64, xs: [int] }
let boost = param(10, in: 0...100)
name Voice
name Key<T in f64, int, String> shared
pub builder B { x: int = 0, voice: [Voice: f64], bag: [Key<f64>: f64], ints: [Key<int>: int] }
record State {
  osc: Osc,
  n: int = 0,
  out gain = osc.level,
  held: Param<int>,
  tree: Tree = .leaf(n: 0),
  seen: Set<int> = Set<int>(),
  counts: [String: int] = [String: int](),
  pos: vec3 = vec3(0.0, 1.0, 2.0),
  pair: (int, String) = (1, "a"),
  maybe: int? = none,
  raw: Bytes = Bytes([1, 2, 3]),
  names: [String] = [String](),
  cur: Voice,
  table: [Key<T>: T],
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State {
    var t: [Key<T>: T] = []
    for (k, v) in p.bag { t[k] = v }
    for (k, v) in p.ints { t[k] = v }
    return State(osc: Osc(level: 1.5, xs: [int]()), held: boost, cur: p.voice.keys[0], table: t)
  }
  fn step(st: inout State, p: B, t: Time) {
    st.n += 1
    st.osc.level += 0.5
    st.osc.xs = [st.n, st.n + 1]
    st.seen.insert(st.n % 5)
    st.counts["k{st.n % 4}"] = st.n
    st.tree = .node(l: .leaf(n: st.n), r: .leaf(n: 1))
    st.pair = (st.n, "n{st.n % 3}")
    st.maybe = st.n
    st.names = ["x{st.n % 2}", "y"]
  }
  fn text(st: State, p: B) -> String { return "n {st.n} gain {st.held.value}" }
}
pub let b = B().voice(lead, 1.0).voice(pad, 2.0).bag(gain, 0.5).ints(count, 3)
"#;

fn session(extra: &str) -> String {
    let req = parse(&format!("{{\"src\": {}, {extra}}}", q(SRC))).expect("JSON");
    answer(&req)
}

fn answer(req: &Value) -> String {
    if req.get("twin").is_some() {
        crate::session::twin_case(req)
    } else if req.get("interleave").is_some() {
        crate::session::interleave_case(req)
    } else {
        crate::session::session_case(req)
    }
}

fn is_ok_steps(got: &str, steps: u32) -> bool {
    got.starts_with(&format!("ok steps={steps} "))
}

/// About 0.5 s; the workspace builds wasmi at `opt-level = 3` in the dev profile, or this takes about 5 s.
#[test]
fn a_session_runs_init_then_10000_steps_with_a_steady_live_block_count_and_bench_evals_hashes() {
    let got = session("\"steps\": 10000");
    assert!(
        got.starts_with("ok steps=10000 live=") && got.contains(" steady=true hash="),
        "{got}"
    );
    assert!(!got.contains("live=0 "), "the state's blocks are live: {got}");
}

#[test]
fn two_sessions_in_a_row_on_one_compiler_agree() {
    let (a, b) = (session("\"steps\": 50"), session("\"steps\": 50"));
    assert!(a.starts_with("ok "), "{a}");
    assert_eq!(a, b);
}

#[test]
fn a_trapped_step_discards_the_session_and_traps_as_bench_eval_does_and_the_next_session_runs() {
    let got = session("\"steps\": 5, \"cells\": 0");
    assert_eq!(got, "trap cells step=0 discarded=true refused=true next=true");
    assert!(session("\"steps\": 20").starts_with("ok "));
}

#[test]
fn generated_states_of_every_kind_hash_alike_from_the_modules_memory_and_read_back() {
    let got = session("\"steps\": 30, \"generate\": 150");
    assert!(is_ok_steps(&got, 30), "{got}");
}

#[test]
fn the_seeded_scenarios_state_type_hashes_alike_through_its_clock_init_and_text_hooks() {
    let req = parse(&format!(
        "{{\"src\": {}, \"steps\": 0, \"hooks\": [\"clock\", \"init\", \"text\"], \"generate\": 100}}",
        q(crate::seeded::SOURCE)
    ))
    .unwrap();
    let got = answer(&req);
    assert!(is_ok_steps(&got, 0), "{got}");
}

#[test]
fn the_stage_2_legs_states_hash_alike_init_text_checkpoints_and_generated_states() {
    for (name, entry) in [
        ("data-sonnet", "sales.bench"),
        ("data-haiku", "sales.bench"),
        ("langplay-sonnet", "playground.bench"),
        ("langplay-haiku", "playground.bench"),
    ] {
        let got = answer(&with(leg(name, entry), "\"steps\": 0, \"generate\": 60"));
        assert!(is_ok_steps(&got, 0), "{name}: {got}");
    }
}

#[test]
fn a_discarded_sessions_id_called_or_closed_again_does_not_disturb_a_newer_session() {
    assert_eq!(
        session("\"steps\": 5, \"cells\": 0, \"stale\": 1"),
        "stale b=true b_runs=true third=true"
    );
}

#[test]
fn two_sessions_of_one_module_run_side_by_side_each_with_its_own_allocator_state() {
    let got = session("\"twin\": 1, \"rounds\": 40");
    assert!(got.starts_with("ok live="), "{got}");
    assert!(!got.contains("live=0,") && !got.ends_with(",0"), "{got}");
}

#[test]
fn a_checkpoint_that_cannot_be_written_is_refused_and_discards_the_session() {
    assert_eq!(
        session("\"steps\": 3, \"bad_state\": 1"),
        "bad_state refused=true discarded=true next=true sessions=0"
    );
}

#[test]
fn sessions_of_one_module_in_every_order_leave_nothing_behind() {
    assert_eq!(session("\"interleave\": 1"), "ok sessions=0");
}

/// A param's literal edited opens on the module made before: the edited value is in the state and the trap lands as the tree's.
#[test]
fn a_session_on_an_edited_params_literal_opens_on_the_module_made_before() {
    let program = |b: u32| {
        format!(
            "bench 1\nlet boost = param({b}, in: 0...10000)\nrecord State {{ n: int = 0, held: Param<int>, m: [String: int] = [String: int]() }}\npub builder B {{ x: int = 0 }}\npub language B {{\n  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}\n  fn init(p: B) -> State {{ return State(held: boost) }}\n  fn step(st: inout State, p: B, t: Time) {{\n    st.n += boost.value\n    st.m[\"k{{st.n % 3}}\"] = st.n\n  }}\n  fn text(st: State, p: B) -> String {{ return \"n {{st.n}} held {{st.held.value}}\" }}\n}}\npub let b = B()\n"
        )
    };
    let ask = |b: u32, extra: &str| answer(&parse(&format!("{{\"src\": {}, {extra}}}", q(&program(b)))).unwrap());
    let a = ask(10, "\"steps\": 20");
    assert!(is_ok_steps(&a, 20), "{a}");
    let b = ask(1000, "\"steps\": 20");
    assert!(is_ok_steps(&b, 20), "{b}");
    assert_ne!(a, b, "the edited value is in the state");
    assert_eq!(
        ask(9999, "\"steps\": 5, \"cells\": 0"),
        "trap cells step=0 discarded=true refused=true next=true"
    );
}

/// `[decide.value-write]` on a compiled engine: a `<Name>.Value` written under an untyped name that
/// carries another type traps `name-type` in the resident session's step, at the same place as
/// bench-eval, and the session is discarded.
#[test]
fn a_value_written_under_a_name_of_another_type_traps_name_type_compiled() {
    let src = r#"bench 1
name Col<T in f64, String> shared
type Cells = [Col<T>: T]
union Decl { number(c: new Col<f64>), text(c: new Col<String>) }
record State { row: Cells, n: int }
pub builder Sheet { column: [Decl min 1] }
fn declared(d: Decl) -> Col {
  return match d {
    .number(c) => c
    .text(c) => c
  }
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    for d in p.column {
      match d {
        .number(c) => { row[c] = 1.5 }
        .text(c) => { row[c] = "a" }
      }
    }
    return State(row: row, n: 0)
  }
  fn step(st: inout State, p: Sheet, t: Time) {
    let cols = p.column.map(declared)
    if st.n > 0 {
      let v = st.row[cols[1]]
      if v != none {
        st.row[cols[0]] = v
      }
    }
    st.n += 1
  }
  fn text(st: State, p: Sheet) -> String { return "{st.n}" }
}
pub let a = Sheet().number(x).text(label)
"#;
    let req = parse(&format!("{{\"src\": {}, \"steps\": 2}}", q(src))).expect("JSON");
    assert_eq!(
        answer(&req),
        "trap name-type step=1 discarded=true refused=true next=true"
    );
}
