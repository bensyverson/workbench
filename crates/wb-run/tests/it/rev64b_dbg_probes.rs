//! Review probes for the step hook's next ports (rev64b-dbg).

use crate::common::{checked, json, s};
use crate::seeded;
use bench_ir::interp::Interp;
use bench_rt::Budget;
use wb_run::{EngineKind, HookName, Input, Run, RunOptions};

fn hooked_state(r: &Run<'_>) -> String {
    let c = r.hook_call(HookName::Step).expect("a call");
    let mut it = Interp::new(&c.ir).expect("an interpreter");
    it.execute(c.entry, c.args, Budget::default()).result.expect("ran");
    it.take_inouts().into_iter().next().expect("state").1.show()
}

/// Every instant of the seeded run, on every engine: the hook's state is the state the run's next step makes, and asking
/// leaves the run's hashes alone.
#[test]
fn the_hook_is_the_runs_next_step_at_every_instant_on_every_engine() {
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir] {
        let ck = checked(seeded::SOURCE.strip_prefix("bench 1\n").expect("a header"));
        let mut r = Run::start(
            ck,
            "walker",
            RunOptions {
                engine,
                ..RunOptions::default()
            },
        )
        .expect("a run");
        for _ in 0..25 {
            let Some(next) = r.next_instant() else { break };
            let before = r.hashes().len();
            let want = hooked_state(&r);
            assert_eq!(r.hashes().len(), before, "asking stepped the run");
            r.run_until(next).expect("played");
            assert_eq!(r.state().show(), want, "{engine:?} at {next:?}");
        }
    }
}

const DEMAND: &str = r#"
record Hit { at: int }
record S { total: f64 = 0.0, hits: int = 0, steps: int = 0 }
pub builder B { n: int = 1 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, level: f64 = 0.5, hit: [Hit max 1]) {
    st.total += level
    st.hits += hit.count
    st.steps += 1
  }
}
pub let b = B()
"#;

/// A demand clock with an overflowing event port (carry) and a value input: hook then run, at each instant.
#[test]
fn a_demand_run_with_overflow_and_values_matches_the_hook_at_each_instant() {
    let mut r = Run::start(checked(DEMAND), "b", RunOptions::default()).expect("a run");
    r.input(Input::value(s(1, 1), "level", json("2.5"))).expect("level");
    for k in 0..3 {
        r.input(Input::event(s(1, 1), "hit", json(&format!(r#"{{"at": {k}}}"#))))
            .expect("hit");
    }
    r.input(Input::value(s(1, 2), "level", json("4.0"))).expect("level");
    for _ in 0..6 {
        let Some(next) = r.next_instant() else { break };
        let want = hooked_state(&r);
        r.run_until(next).expect("played");
        assert_eq!(r.state().show(), want, "at {next:?}");
    }
}

/// (TO FILE: low.) A value input set to what it already is wakes no demand step (`woken`), but `next_ports` only asks `next_instant`.
#[test]
#[ignore = "red probe for the hook stepping an instant a demand run does not step"]
fn red_probe_demand_value_equal_to_held_is_not_a_step_but_the_hook_steps_it() {
    let mut r = Run::start(checked(DEMAND), "b", RunOptions::default()).expect("a run");
    r.input(Input::value(s(1, 1), "level", json("2.5"))).expect("level");
    r.run_until(s(1, 1)).expect("played");
    r.input(Input::value(s(2, 1), "level", json("2.5")))
        .expect("same level");
    let n = r.hashes().len();
    let hook = r.hook_call(HookName::Step);
    r.run_until(s(2, 1)).expect("played");
    assert_eq!(r.hashes().len(), n, "the run made no step");
    assert!(hook.is_err(), "so the hook has no instant to step");
}
