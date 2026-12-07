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

/// A runaway function picked in the pane runs the interpreter's whole default budget (10M steps) on the run worker: 8.9 s in
/// a debug build, 1.0 s native release, and again on every settle while it stays picked.
#[test]
#[ignore = "red probe for the unbounded-feeling pick of a runaway function"]
fn red_probe_a_runaway_function_pick_holds_the_worker() {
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
    assert!(took.as_secs_f64() < 5.0, "{took:?}");
}
