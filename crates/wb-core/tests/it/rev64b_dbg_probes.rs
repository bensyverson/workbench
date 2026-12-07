//! Review probes for the Debugger's windows and call jumps (rev64b-dbg).

use bench_check::SourceProvider;
use bench_rt::Val;
use wb_commands::debugger::{MAX_STEPS, trace_call_from};
use wb_core::debugger::{Call, Debugger, FileText};

struct NoFiles;
impl SourceProvider for NoFiles {
    fn file(&self, _: &str) -> Option<String> {
        None
    }
    fn package(&self, _: &str) -> Option<String> {
        None
    }
}

fn big(n: usize) -> String {
    format!(
        "bench 1\nfn big() -> int {{\n    var t = 0\n    for i in 0..<{n} {{\n        t += i\n    }}\n    return t\n}}\n"
    )
}

fn files(src: &str) -> Vec<FileText> {
    vec![FileText {
        index: 0,
        path: "t.bench".into(),
        text: src.into(),
    }]
}

/// A window set for step `at` whose call turned out different (a hook whose instant moved on) is shown "from its first
/// step", but the window may begin well after step 0: the pane then stands on a step it does not hold.
#[test]
fn a_window_that_is_not_the_held_call_lands_on_a_held_step() {
    let (a, b) = (big(12_000), big(13_000));
    let ca = bench_check::check("t.bench", &a, &NoFiles);
    let cb = bench_check::check("t.bench", &b, &NoFiles);
    let mut d = Debugger::new();
    d.set_calls(vec![Call::Function("big".into())]);
    d.pick(0);
    d.trace_function(&ca, "big", files(&a));
    let at = 12_000;
    let from = Debugger::window_start(at);
    let other = trace_call_from(
        &cb,
        "big",
        Vec::<Val>::new(),
        bench_rt::Budget::default(),
        from,
        MAX_STEPS,
        &|_| None,
    )
    .expect("traced");
    assert!(other.first > 0);
    d.set_window(other, files(&b), at);
    assert!(
        d.current().is_some(),
        "the step in force is one the window holds (at {})",
        d.position()
    );
}
