//! Review probes for the hook re-run (rev64-debug).

use crate::common::{checked, s};
use crate::seeded;
use bench_ir::interp::Interp;
use bench_rt::Budget;
use wb_run::{EngineKind, HookName, Run, RunOptions};

fn run() -> Run<'static> {
    let ck = checked(seeded::SOURCE.strip_prefix("bench 1\n").expect("a header"));
    Run::start(
        ck,
        "walker",
        RunOptions {
            engine: EngineKind::Ir,
            ..RunOptions::default()
        },
    )
    .expect("a run")
}

/// The Debugger's `step` is "one instant more", but with the last instant's `t` and `rng`, so it
/// is not the state the run reaches at the next instant.
#[test]
#[ignore = "red probe for the stepped hook's stale t and rng ports"]
fn red_probe_the_stepped_step_hook_is_not_the_next_instant() {
    let mut r = run();
    r.run_until(s(1, 1)).expect("played");
    let c = r.hook_call(HookName::Step).expect("call");
    let mut it = Interp::new(&c.ir).expect("interp");
    it.execute(c.entry, c.args, Budget::default()).result.expect("ran");
    let stepped = it.take_inouts().into_iter().next().expect("state").1.show();
    r.run_until(s(1, 1).plus(s(1, 8)).expect("sum")).expect("played");
    assert_eq!(stepped, r.state().show(), "the debugger's step is the run's next step");
}
