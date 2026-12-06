//! A `Param` held in a field of a record or a builder (leaf `0731Sg`): the design says a Param is
//! an id of a host-owned value, read live by `.value` (native definitions design, rule 4), so a
//! field that holds one must read what the param is now, and a slider move must not rebuild the
//! Program (and restart its state) for it.

mod common;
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

/// The design (rule 4: a Param is an id read live) would not restart the state for a slider that
/// only a hook reads. It needs a decision in bench-eval (a Param stored in a field is a reference,
/// or a copy `set_param` updates), so it waits; see the README, "A Param held in a field".
#[test]
#[ignore = "needs a design decision for 0731Sg item 4: Param by reference in bench-eval"]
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
