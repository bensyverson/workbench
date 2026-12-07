//! The debugger library over small programs: spans inside the function, values equal to the untraced run's, a branch
//! not taken without steps, the cap, depth.

use crate::debugger::{End, MAX_STEPS, StepKind, trace_call};
use bench_check::SourceProvider;
use bench_rt::{Budget, Val};

struct NoFiles;
impl SourceProvider for NoFiles {
    fn file(&self, _: &str) -> Option<String> {
        None
    }
    fn package(&self, _: &str) -> Option<String> {
        None
    }
}

const SRC: &str = "bench 1\n\
fn double(x: int) -> int {\n    return x * 2\n}\n\
fn pick(n: int) -> int {\n    if n > 0 {\n        return double(n)\n    }\n    return 1000 + 7\n}\n\
fn count() -> int {\n    var t = 0\n    for i in 0..<500 {\n        t += i\n    }\n    return t\n}\n";

fn checked() -> bench_check::Checked {
    let c = bench_check::check("t.bench", SRC, &NoFiles);
    assert!(c.ok(), "fixture does not check");
    c
}

fn text(_: u32) -> Option<String> {
    Some(SRC.to_string())
}

fn trace(func: &str, args: Vec<Val>, cap: usize) -> crate::debugger::Trace {
    trace_call(&checked(), func, args, Budget::default(), cap, &text).expect("traces")
}

#[test]
fn a_steps_span_is_inside_its_function_and_names_its_source() {
    let t = trace("pick", vec![Val::Int(3)], MAX_STEPS);
    let start = SRC.find("fn pick").expect("pick");
    let end = SRC.find("fn count").expect("count");
    assert!(!t.steps.is_empty());
    for s in t.steps.iter().filter(|s| s.func == "pick") {
        assert!(s.start >= start && s.end <= end, "{s:?} is outside `pick`");
        assert_eq!(s.text, &SRC[s.start..s.end]);
        assert!(s.line >= 5 && s.column >= 1, "{s:?}");
    }
    let ret = t
        .steps
        .iter()
        .find(|s| s.func == "pick" && s.text == "return double(n)")
        .expect("the return ran");
    assert_eq!(ret.kind, StepKind::Stmt);
    assert_eq!(ret.line, 7);
    assert_eq!(ret.value.as_deref(), Some("6"));
}

#[test]
fn the_traced_value_is_the_untraced_runs() {
    let c = checked();
    let mut prog = bench_eval::Program::new(&c, Budget::default()).expect("starts");
    let plain = match prog.call("pick", vec![Val::Int(3)]) {
        Ok(bench_eval::Outcome::Value(v)) => v.show(),
        other => panic!("{other:?}"),
    };
    let t = trace("pick", vec![Val::Int(3)], MAX_STEPS);
    assert_eq!(t.end, End::Value(plain));
    assert_eq!(t.end, End::Value("6".to_string()));
}

#[test]
fn a_branch_not_taken_has_no_steps() {
    let taken = trace("pick", vec![Val::Int(3)], MAX_STEPS);
    assert!(taken.steps.iter().any(|s| s.func == "double"));
    assert!(taken.steps.iter().all(|s| !s.text.contains("1000")));
    let other = trace("pick", vec![Val::Int(-3)], MAX_STEPS);
    assert!(other.steps.iter().all(|s| s.func != "double"), "double was not called");
    assert!(other.steps.iter().any(|s| s.text.contains("1000")));
    assert_eq!(other.end, End::Value("1007".to_string()));
}

#[test]
fn a_callee_is_deeper_than_its_caller() {
    let t = trace("pick", vec![Val::Int(3)], MAX_STEPS);
    let outer = t.steps.iter().find(|s| s.func == "pick").expect("pick").depth;
    let inner = t.steps.iter().find(|s| s.func == "double").expect("double").depth;
    assert_eq!(outer, 1);
    assert_eq!(inner, 2);
}

#[test]
fn the_cap_keeps_the_first_steps_and_says_it_cut() {
    let t = trace("count", Vec::new(), 10);
    assert_eq!(t.steps.len(), 10);
    assert_eq!(t.cap, 10);
    assert!(t.truncated());
    assert!(t.total > 10);
    assert_eq!(t.end, End::Value("124750".to_string()), "the run still ends whole");
    let whole = trace("count", Vec::new(), MAX_STEPS);
    assert!(!whole.truncated());
    assert_eq!(whole.steps.len(), whole.total);
    assert_eq!(&whole.steps[..10], &t.steps[..]);
}

#[test]
fn a_text_not_at_hand_leaves_text_and_place_empty() {
    let t = trace_call(
        &checked(),
        "pick",
        vec![Val::Int(1)],
        Budget::default(),
        MAX_STEPS,
        &|_| None,
    )
    .expect("traces");
    assert!(t.steps.iter().all(|s| s.text.is_empty() && s.line == 0));
}
