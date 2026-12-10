//! Review probes for the Debugger pane (rev64-debug).

use std::time::Instant;
use wb_abi::RunJob;
use wb_core::session_run::SessionRun;

fn job(name: &str, text: &str) -> RunJob {
    RunJob {
        job: 1,
        name: name.into(),
        text: text.into(),
        ..RunJob::default()
    }
}

/// Picks a runaway function in the pane and returns how long the pick held the worker, after the trace checks.
fn a_runaway_pick_took() -> std::time::Duration {
    let text =
        "bench 1\n\nfn spin() -> int {\n    var i = 0\n    while true {\n        i += 1\n    }\n    return i\n}\n";
    let mut r = SessionRun::new();
    r.take(&job("spin.bench", text), None);
    r.show(0);
    let t = Instant::now();
    r.debug_pick(0);
    let took = t.elapsed();
    eprintln!("runaway pick took {took:?}; failure {:?}", r.debugger().failure());
    let trace = r.debugger().trace().expect("a trace of the trap");
    assert!(trace.truncated());
    took
}

/// A runaway function picked in the pane runs the interpreter's whole default budget (10M steps) on the run worker: 8.9 s in
/// a debug build, 1.0 s native release, and again on every settle while it stays picked. The fast suite holds that the
/// pick traps with a truncated trace (the budget cut it); the wall-clock bound is a prerelease test, as a bound in
/// seconds flakes under parallel builds.
#[test]
fn a_runaway_function_pick_traps_with_a_truncated_trace() {
    a_runaway_pick_took();
}

#[test]
#[ignore = "prerelease"]
fn timed_a_runaway_function_pick_does_not_hold_the_worker() {
    let took = a_runaway_pick_took();
    assert!(took.as_secs_f64() < 5.0, "{took:?}");
}
