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
fn step_runs_one_more_instant_from_the_state_in_force_with_the_last_instants_ports() {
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
fn step_has_no_ports_before_an_instant_has_stepped_and_says_so() {
    let r = run(EngineKind::Tree);
    let why = r.hook_call(HookName::Step).err().expect("refused");
    assert!(why.contains("no instant has stepped"), "{why}");
    // the other hooks need no ports
    assert!(r.hook_call(HookName::Init).is_ok());
    assert!(r.hook_call(HookName::Clock).is_ok());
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
