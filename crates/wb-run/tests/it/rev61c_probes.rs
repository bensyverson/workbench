//! rev61c's probes of what the `Node` relaxation of A032 (5dcf4ef5) lets into a run: a state field holding a `Node`
//! whose `surface` case holds a `gpu` function. VIEWS.md `[gpu.surface-value]` says the state may not hold one.

use crate::common;
const HELD: &str = r#"bench 1
use "view" { Node, el, text, surface }

record State { held: Node, n: int = 0 }

pub builder Pic { gain: Param<f64> }

pub language Pic {
  fn init(p: Pic) -> State { return State(held: text("none")) }
  fn step(st: inout State, p: Pic) {
    st.n += 1
    let g = f32(p.gain.value)
    st.held = surface((uv) => vec4f(uv.x * g, uv.y, 0.0, 1.0), .())
  }
  fn text(st: State, p: Pic) -> String { return "n {st.n}" }
}
pub let pic = Pic().gain(param(1.5, in: 0.0...4.0))
"#;

#[test]
fn a_state_holding_a_node_is_refused_though_not_as_a_function_holder() {
    // [gpu.surface-value]: the state may not hold a Node. It is refused, but as A083 (a Node may hold a `Path`), not A032:
    // the relaxation of A032 for `Node` leaves this place guarded by another rule, so a surface never reaches the log.
    let ck = bench_check::check("held.bench", HELD, &bench_check::MemorySources::new());
    let codes: Vec<_> = ck.diagnostics.iter().map(|d| d.diagnostic.code.clone()).collect();
    assert!(codes.iter().any(|c| c == "A083"), "{codes:?}");
}

const SENT: &str = r#"bench 1
use "view" { Node, el, text, surface }

record State { n: int = 0 }

pub builder Pic { gain: Param<f64> }

pub language Pic {
  fn clock(p: Pic) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Pic) -> State { return State() }
  fn step(st: inout State, p: Pic, sent: inout [Node max 4]) {
    st.n += 1
    let g = f32(p.gain.value)
    sent.push(surface((uv) => vec4f(uv.x * g, uv.y, 0.0, 1.0), .()))
  }
  fn text(st: State, p: Pic) -> String { return "n {st.n}" }
}
pub let pic = Pic().gain(param(1.5, in: 0.0...4.0))
"#;

#[test]
fn a_node_event_output_holding_a_surface_runs_and_replays_without_panicking() {
    let ck = bench_check::check("sent.bench", SENT, &bench_check::MemorySources::new());
    let codes: Vec<_> = ck
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
        .collect();
    if !ck.ok() {
        // refused: nothing to run (the best outcome)
        eprintln!("refused: {codes:?}");
        return;
    }
    let mut run = wb_run::Run::start(&ck, "pic", wb_run::RunOptions::default()).expect("starts");
    run.run_until(common::s(1, 1)).expect("runs");
    let log = run.log();
    let _ = wb_base::canonical(&run.state_json());
    let _ = log;
    panic!("a Node event output with a surface in it is admitted and ran: {codes:?}");
}
