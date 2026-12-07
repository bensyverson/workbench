//! The debugger library over small programs: spans inside the function, values equal to the untraced run's, a branch
//! not taken without steps, the cap, depth.

use crate::debugger::{End, MAX_STEPS, StepKind, trace_call, trace_call_from};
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

const RECS: &str = "bench 1\n\
record Pt { x: f64, y: f64 }\n\
union Shape { circle(r: f64, at: Pt), dot }\n\
enum Color { red, green }\n\
fn mk() -> Pt {\n    return Pt(x: 1.5, y: 2.0)\n}\n\
fn sh() -> Shape {\n    return .circle(r: 3.0, at: Pt(x: 3.0, y: 4.0))\n}\n\
fn col() -> Color {\n    return .green\n}\n";

fn rec_trace(func: &str) -> crate::debugger::Trace {
    let c = bench_check::check("r.bench", RECS, &NoFiles);
    assert!(c.ok(), "{:?}", c.codes());
    trace_call(&c, func, Vec::new(), Budget::default(), MAX_STEPS, &|_| {
        Some(RECS.to_string())
    })
    .expect("traces")
}

#[test]
fn a_record_is_shown_with_its_field_names_in_the_result_and_in_a_step() {
    let t = rec_trace("mk");
    assert_eq!(t.end, End::Value("{x: 1.5, y: 2}".to_string()));
    assert!(
        t.steps.iter().any(|s| s.value.as_deref() == Some("{x: 1.5, y: 2}")),
        "{:?}",
        t.steps
    );
}

#[test]
fn a_union_case_and_an_enum_member_are_shown_by_name() {
    assert_eq!(
        rec_trace("sh").end,
        End::Value("circle(r: 3, at: {x: 3, y: 4})".to_string())
    );
    assert_eq!(rec_trace("col").end, End::Value("green".to_string()));
}

#[test]
fn a_call_that_follows_a_deeper_one_with_no_step_of_its_callers_between_is_still_a_call() {
    // `inc(inc(inc(1)))`: each call of `inc` begins right after another one ended, at the same depth
    let src = "bench 1\nfn inc(x: int) -> int {\n    return x + 1\n}\n\
fn nest() -> int {\n    return inc(inc(inc(1)))\n}\n";
    let c = bench_check::check("n.bench", src, &NoFiles);
    assert!(c.ok());
    let t = trace_call(&c, "nest", Vec::new(), Budget::default(), MAX_STEPS, &|_| {
        Some(src.to_string())
    })
    .expect("traces");
    let inc = t.funcs.iter().find(|f| f.name == "inc").expect("inc is entered");
    assert_eq!(inc.count, 3);
    assert_eq!(inc.at.len(), 3);
}

#[test]
fn a_window_keeps_the_steps_from_a_start_and_counts_the_whole_run() {
    let c = checked();
    let all = trace("count", Vec::new(), MAX_STEPS);
    let w = trace_call_from(&c, "count", Vec::new(), Budget::default(), 100, 50, &text).expect("traces");
    assert_eq!(w.first, 100);
    assert_eq!(w.steps.len(), 50);
    assert_eq!(&w.steps[..], &all.steps[100..150]);
    assert_eq!(w.total, all.total, "the count is of the whole run");
    assert_eq!(w.end, all.end);
    let tail = trace_call_from(&c, "count", Vec::new(), Budget::default(), all.total - 3, 50, &text).expect("traces");
    assert_eq!(tail.steps.len(), 3, "a window past the end holds what is left");
    assert_eq!(all.first, 0);
}

#[test]
fn the_trace_lists_each_function_it_enters_with_its_call_count_and_where_each_call_began() {
    let src = "bench 1\nfn double(x: int) -> int {\n    return x * 2\n}\n\
fn many() -> int {\n    var t = 0\n    for i in 0..<5 {\n        t += double(i)\n    }\n    return t\n}\n";
    let c = bench_check::check("m.bench", src, &NoFiles);
    assert!(c.ok());
    let all = |cap| {
        trace_call(&c, "many", Vec::new(), Budget::default(), cap, &|_| {
            Some(src.to_string())
        })
        .expect("traces")
    };
    let t = all(10);
    let names: Vec<(&str, usize)> = t.funcs.iter().map(|f| (f.name.as_str(), f.count)).collect();
    assert_eq!(names, vec![("many", 1), ("double", 5)], "in the order first entered");
    let d = &t.funcs[1];
    assert_eq!(d.at.len(), 5, "kept for every call, though the cap dropped the steps");
    assert!(d.at.windows(2).all(|w| w[0] < w[1]));
    let full = all(MAX_STEPS);
    for &i in &d.at {
        assert_eq!(full.steps[i].func, "double");
        assert_eq!(full.steps[i].depth, 2);
        assert!(full.steps[i - 1].depth < 2, "the step before a call is its caller's");
    }
}
