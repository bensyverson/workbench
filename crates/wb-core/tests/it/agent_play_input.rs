//! The agent's `play(until, inputs)` over the real session: rows reach a Program on a demand clock (which steps only
//! when an input arrives) and a composed workbench (inputs addressed `<part>.<input>`).

use super::agent::camera;
use wb_abi::{Frame, Request};
use wb_core::Session;

const COUNTER: &str = r#"bench 1
union Edit { add(n: int), reset }
pub builder Counter { start: int = 0 }
record State { out total: int, steps: int = 0 }
pub language Counter {
  fn clock(p: Counter) -> Clock { return .demand }
  fn init(p: Counter) -> State { return State(total: p.start) }
  fn step(st: inout State, p: Counter, edits: [Edit max 4], rng: inout Rng) {
    st.steps += 1
    for e in edits {
      match e {
        .add(n) => { st.total += n }
        .reset => { st.total = 0 }
      }
    }
  }
  fn text(st: State, p: Counter) -> String { return "total {st.total} after {st.steps} steps" }
}
pub let counter = Counter().start(5)
"#;

fn sample_id(f: &Frame) -> u32 {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a sample request")
}

fn opened(text: &str) -> Session {
    let mut s = Session::new();
    s.init();
    s.load("counter.bench", &text.encode_utf16().collect::<Vec<u16>>(), 0.0);
    s.agent_enable(true, 0.0);
    s
}

/// A row as the Bench string a snippet holds: its quotes and braces escaped.
fn bench_string(row: &str) -> String {
    let escaped = row.replace('"', "\\\"").replace('{', "\\{").replace('}', "\\}");
    format!("\"{escaped}\"")
}

#[test]
fn a_demand_clock_program_shows_what_the_rows_do() {
    let mut s = opened(COUNTER);
    let id = sample_id(&s.agent_ask("go", 1.0));
    let (_, first) = s.agent_tool(id, "return play()", 2.0);
    assert!(
        first.contains("total 5 after 0 steps"),
        "no input: the first state only: {first}"
    );
    let add = |n: u32, t: u32| {
        bench_string(&format!(
            r#"{{"T": "{t}", "kind": "event", "name": "add", "value": {{"n": {n}}}}}"#
        ))
    };
    let code = format!("return play(\"\", [{}, {}])", add(2, 1), add(3, 2));
    let (_, played) = s.agent_tool(id, &code, 3.0);
    assert!(played.contains("total 10 after 2 steps"), "{played}");
    // a row the Program does not take is refused, naming what it takes
    let bad = bench_string(r#"{"T": "1", "kind": "event", "name": "nope", "value": null}"#);
    let (_, refused) = s.agent_tool(id, &format!("return play(\"\", [{bad}])"), 4.0);
    assert!(refused.contains("nope") && refused.contains("exit 1"), "{refused}");
    // a malformed row is a usage error that shows the row's shape
    let (_, malformed) = s.agent_tool(id, "return play(\"\", [\"not json\"])", 5.0);
    assert!(malformed.contains("\"T\""), "{malformed}");
}

#[test]
fn a_composed_workbench_takes_rows_addressed_by_part_and_input() {
    let mut s = camera();
    let id = sample_id(&s.agent_ask("go", 1.0));
    let (_, quiet) = s.agent_tool(id, "return play(\"2\")", 2.0);
    let tap = bench_string(r#"{"T": "1", "kind": "event", "name": "stage.tap", "value": {"x": 0.2}}"#);
    let (_, tapped) = s.agent_tool(id, &format!("return play(\"2\", [{tap}])"), 3.0);
    assert!(!tapped.contains("exit 1"), "{tapped}");
    assert_ne!(quiet, tapped, "the tap changed what the parts hold at the last instant");
    let bad = bench_string(r#"{"T": "1", "kind": "event", "name": "nowhere.tap", "value": {}}"#);
    let (_, refused) = s.agent_tool(id, &format!("return play(\"2\", [{bad}])"), 4.0);
    assert!(
        refused.contains("<part>.<input>"),
        "the address form is taught: {refused}"
    );
}
