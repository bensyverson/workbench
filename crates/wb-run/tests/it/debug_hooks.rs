//! A hook of the build in force as a call a debugger steps (`Run::hook_call`): lowered for the IR interpreter, with the
//! arguments a call made now would take, on a run whatever engine plays its hooks.

use crate::common::{checked, s};
use crate::seeded;
use bench_ir::interp::Interp;
use bench_rt::{Budget, Outcome};
use wb_run::{EngineKind, HookName, Run, RunOptions};

fn run(engine: EngineKind) -> Run<'static> {
    let ck = checked(seeded::SOURCE.strip_prefix("bench 1\n").expect("a header"));
    Run::start(
        ck,
        "walker",
        RunOptions {
            engine,
            ..RunOptions::default()
        },
    )
    .expect("a run")
}

fn call(run: &Run<'_>, hook: HookName) -> (Outcome, Vec<bench_rt::Val>) {
    let c = run.hook_call(hook).expect("a call");
    let mut it = Interp::new(&c.ir).expect("an interpreter");
    let done = it.execute(c.entry, c.args, Budget::default());
    let inouts = it.take_inouts().into_iter().map(|(_, v)| v).collect();
    (done.result.expect("the hook ran"), inouts)
}

#[test]
fn the_language_lists_its_hooks_in_the_order_a_run_calls_them() {
    let r = run(EngineKind::Tree);
    assert_eq!(
        r.hooks(),
        vec![HookName::Clock, HookName::Init, HookName::Step, HookName::Text]
    );
    assert_eq!(HookName::Step.word(), "step");
}

#[test]
fn text_on_the_ir_gives_the_runs_own_text_on_every_engine() {
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir] {
        let mut r = run(engine);
        r.run_until(s(1, 1)).expect("played");
        let want = r.text().expect("text");
        let (Outcome::Value(got), _) = call(&r, HookName::Text) else {
            panic!("text failed on {engine:?}");
        };
        assert_eq!(got.as_str(), want, "{engine:?}");
    }
}

#[test]
fn step_runs_the_next_instant_from_the_state_in_force_with_its_ports() {
    let mut r = run(EngineKind::Ir);
    r.run_until(s(1, 1)).expect("played");
    let before = r.state();
    let (_, inouts) = call(&r, HookName::Step);
    let after = inouts.first().expect("the state comes back first");
    assert_ne!(after.show(), before.show(), "one more instant moved the state");
    assert_eq!(
        r.state().show(),
        before.show(),
        "asking for the call changed nothing in the run"
    );
}

#[test]
fn step_before_any_instant_is_the_first_instant_and_leaves_the_run_alone() {
    let mut r = run(EngineKind::Ir);
    let before = r.state().show();
    let (_, inouts) = call(&r, HookName::Step);
    let stepped = inouts.first().expect("the state").show();
    assert_eq!(r.state().show(), before, "asking changed nothing");
    r.run_until(s(0, 1)).expect("played");
    assert_eq!(stepped, r.state().show(), "it is the run's first step");
    // the other hooks need no ports
    assert!(r.hook_call(HookName::Init).is_ok());
    assert!(r.hook_call(HookName::Clock).is_ok());
}

#[test]
fn step_with_no_instant_due_is_refused_by_name() {
    let ck = checked(
        "pub builder B { n: int = 1 }\nrecord S { n: int = 0 }\npub language B {\n  fn clock(p: B) -> Clock { return .demand }\n  fn init(p: B) -> S { return S() }\n  fn step(st: inout S, p: B) { st.n += 1 }\n}\npub let b = B()\n",
    );
    let r = Run::start(ck, "b", RunOptions::default()).expect("a run");
    let why = r.hook_call(HookName::Step).err().expect("refused");
    assert!(why.contains("no instant is due"), "{why}");
}

#[test]
fn a_hook_the_language_does_not_have_is_refused_by_name() {
    let ck = checked(
        "pub builder B { n: int = 1 }\nrecord S { n: int = 0 }\npub language B {\n  fn clock(p: B) -> Clock { return .demand }\n  fn init(p: B) -> S { return S() }\n}\npub let b = B()\n",
    );
    let r = Run::start(ck, "b", RunOptions::default()).expect("a run");
    let why = r.hook_call(HookName::Text).err().expect("refused");
    assert!(why.contains("no `text`"), "{why}");
}

#[test]
fn step_takes_the_inputs_pending_for_the_next_instant_without_taking_them_from_the_run() {
    use crate::common::json;
    use wb_run::Input;
    let ck = checked(
        r#"
record Hit { at: int }
record S { total: f64 = 0.0, hits: int = 0 }
pub builder B { n: int = 1 }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, level: f64 = 0.5, hit: [Hit max 4]) {
    st.total += level
    st.hits += hit.count
  }
}
pub let b = B()
"#,
    );
    let mut r = Run::start(ck, "b", RunOptions::default()).expect("a run");
    r.input(Input::value(s(1, 1), "level", json("2.5"))).expect("level");
    r.input(Input::event(s(1, 1), "hit", json(r#"{"at": 7}"#)))
        .expect("hit");
    let (_, inouts) = call(&r, HookName::Step);
    let stepped = inouts.first().expect("the state").show();
    assert!(stepped.contains("2.5") && stepped.contains(", 1"), "{stepped}");
    let (_, again) = call(&r, HookName::Step);
    assert_eq!(
        again.first().expect("state").show(),
        stepped,
        "asking twice gives the same call"
    );
    r.run_until(s(1, 1)).expect("played");
    assert_eq!(r.state().show(), stepped, "the run's own step is the same");
}
