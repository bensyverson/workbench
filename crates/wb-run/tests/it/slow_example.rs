//! examples/slow is the slow-probe's workload (leaf `Gul247`): its update must outlast the run worker's watchdog, which
//! a compiled hook cannot (it is bounded by the 10M-step budget and runs in about a tenth of a second). So its build
//! must be one the compiler refuses, which keeps it on the interpreter; this holds that, and the probe's own check
//! (a preview past 10 s) holds it in the page.

use bench_check::MemorySources;
use wb_run::{EngineKind, Run, RunOptions};

/// Starting the example runs its slow work (the point of it), about six seconds of a debug build, so this is a
/// prerelease test; the slow-probe's own check holds it in the page.
#[test]
#[ignore = "prerelease"]
fn the_slow_example_falls_back_from_the_compiled_engine() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/slow/slow.bench"))
        .expect("the example");
    let ck: &'static bench_check::Checked =
        Box::leak(Box::new(bench_check::check("slow.bench", &text, &MemorySources::new())));
    let run = Run::start(
        ck,
        "slow",
        RunOptions {
            engine: EngineKind::Lir,
            ..RunOptions::default()
        },
    )
    .expect("starts");
    let engine = run.engine();
    assert_ne!(
        engine.used,
        EngineKind::Lir,
        "the compiler took the slow example: it no longer outlasts the watchdog"
    );
    assert!(
        engine.reason.as_deref().is_some_and(|r| r.contains("== on a Param")),
        "{:?}",
        engine.reason
    );
}
