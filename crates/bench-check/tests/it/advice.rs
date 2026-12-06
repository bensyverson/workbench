//! Warnings: LANGUAGE.md's advice entries, reported beside the errors. A warning never makes a
//! program refused (`Checked::ok` still holds), is skipped while there are errors (advice on a
//! program that does not check is noise), and carries a tip. `quiet!` is the passing case (no
//! finding of any severity), `warns!` the warning case.

use crate::common;

use bench_check::*;
use common::*;
use wb_base::{Applicability, Severity};

const FAILS: &str = "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\n";

// ---- [inout.read-vs-change] ----

quiet!(
    inout_assigned_is_quiet,
    "inout.read-vs-change",
    "fn bump(n: inout int) { n += 1 }"
);
warns!(
    inout_only_read_warns,
    "inout.read-vs-change",
    codes::INOUT_NOT_CHANGED,
    "fn total(xs: inout [int]) -> int { return xs.count }",
    "xs"
);

quiet!(
    inout_field_assigned_is_quiet,
    "inout.read-vs-change",
    "record P { x: int }\nfn f(p: inout P) { p.x = 1 }"
);
quiet!(
    inout_element_assigned_is_quiet,
    "inout.read-vs-change",
    "fn f(xs: inout [int]) { xs[0] = 1 }"
);
quiet!(
    inout_changed_by_a_core_call_is_quiet,
    "inout.read-vs-change",
    "fn f(xs: inout [int]) { xs.push(1) }"
);
quiet!(
    inout_passed_on_is_quiet,
    "inout.read-vs-change",
    "fn bump(n: inout int) { n += 1 }\nfn f(n: inout int) { bump(&n) }"
);
quiet!(
    inout_changed_in_a_nested_block_is_quiet,
    "inout.read-vs-change",
    "fn f(n: inout int, c: bool) { if c { while n < 3 { n += 1 } } }"
);
quiet!(
    a_plain_parameter_is_quiet,
    "inout.read-vs-change",
    "fn f(xs: [int]) -> int { return xs.count }"
);

#[test]
fn only_the_unchanged_inout_parameter_warns() {
    let c = run("fn f(a: inout int, b: inout int) { a += b }");
    assert!(c.ok(), "{}", describe(&c));
    let w = warnings(&c);
    assert_eq!(w.len(), 1, "{}", describe(&c));
    assert!(w[0].message.contains('b'), "{}", w[0].message);
}

#[test]
fn a_shadowing_lambda_parameter_does_not_count_as_a_change() {
    // `n` inside the lambda is the lambda's own: the outer `n` is never changed.
    let c = run("fn f(n: inout int) -> int { let g = (n: int) => n + 1\nreturn g(2) }");
    assert!(c.codes().contains(&codes::INOUT_NOT_CHANGED), "{}", describe(&c));
}

#[test]
fn the_unchanged_inout_warning_offers_a_suggested_fix() {
    let c = run("fn total(xs: inout [int]) -> int { return xs.count }");
    let d = &warnings(&c)[0];
    assert!(!d.tip.is_empty());
    assert_eq!(d.applicability, Applicability::Suggested);
    let fixed = apply_edits(&src("fn total(xs: inout [int]) -> int { return xs.count }"), &d.edits);
    assert!(fixed.contains("fn total(xs: [int])"), "{fixed}");
    assert!(check_source(&fixed).diagnostics.is_empty());
}

#[test]
fn removing_inout_leaves_the_calls_to_fix_with_a_safe_edit() {
    // The fix is Suggested because callers (here and elsewhere) must lose their `&`: the
    // checker then says so with a Safe edit of its own.
    let fixed = fixes(
        "fn total(xs: inout [int]) -> int { return xs.count }\nfn f() -> int { var a = [1]\nreturn total(&a) }",
        codes::INOUT_NOT_CHANGED,
        &[codes::INOUT_MARK],
    );
    let again = check_source(&fixed);
    let d = again
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::INOUT_MARK)
        .unwrap();
    assert_eq!(d.diagnostic.applicability, Applicability::Safe);
}

// ---- [fail.prefer-optional] ----

#[test]
fn a_failing_function_whose_callers_all_ignore_the_reason_warns() {
    let c = run(&format!(
        "{FAILS}fn f(n: int) -> int {{\nreturn match risky(n) {{\n.ok(v) => v\n.failed(_) => 0\n}}\n}}"
    ));
    assert!(c.ok(), "{}", describe(&c));
    let w = warnings(&c);
    assert_eq!(w.len(), 1, "{}", describe(&c));
    assert_eq!(w[0].code, codes::FAILS_IGNORED);
    assert!(w[0].message.contains("risky"), "{}", w[0].message);
    assert!(w[0].tip.contains('?'), "the tip names the optional: {}", w[0].tip);
    assert!(w[0].edits.is_empty(), "rewriting the body is not mechanical");
}

warns!(
    failing_with_unused_binder_warns,
    "fail.prefer-optional",
    codes::FAILS_IGNORED,
    "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn f(n: int) -> int {\nreturn match risky(n) {\n.ok(v) => v\n.failed(e) => 0\n}\n}",
    "risky"
);

quiet!(
    failing_whose_reason_is_used_is_quiet,
    "fail.prefer-optional",
    "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn f(n: int) -> String {\nreturn match risky(n) {\n.ok(v) => \"{v}\"\n.failed(e) => e\n}\n}"
);
quiet!(
    failing_passed_up_with_try_is_quiet,
    "fail.prefer-optional",
    "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn f(n: int) -> int fails {\nreturn try risky(n)\n}"
);
quiet!(
    a_public_failing_function_is_quiet,
    "fail.prefer-optional",
    "pub fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn f(n: int) -> int {\nreturn match risky(n) {\n.ok(v) => v\n.failed(_) => 0\n}\n}"
);
quiet!(
    a_failing_function_nobody_calls_is_quiet,
    "fail.prefer-optional",
    "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }"
);
quiet!(
    a_failing_function_with_no_value_is_quiet,
    "fail.prefer-optional",
    "fn ensure(n: int) fails { if n < 0 { fail(\"neg\") } }\nfn f(n: int) -> int {\nreturn match ensure(n) {\n.ok => 1\n.failed(_) => 0\n}\n}"
);

#[test]
fn one_caller_that_uses_the_reason_keeps_the_function_quiet() {
    let c = run(&format!(
        "{FAILS}fn a(n: int) -> int {{\nreturn match risky(n) {{\n.ok(v) => v\n.failed(_) => 0\n}}\n}}\nfn b(n: int) -> String {{\nreturn match risky(n) {{\n.ok(v) => \"{{v}}\"\n.failed(e) => e\n}}\n}}"
    ));
    assert!(c.diagnostics.is_empty(), "{}", describe(&c));
}

#[test]
fn a_failing_function_used_as_a_value_is_quiet() {
    // Where the function goes is not known here, so neither is whether the reason matters.
    let c = run(&format!(
        "{FAILS}fn f(xs: [int]) -> [int] fails {{\nreturn try xs.map(risky)\n}}\nfn g(n: int) -> int {{\nreturn match risky(n) {{\n.ok(v) => v\n.failed(_) => 0\n}}\n}}"
    ));
    assert!(c.diagnostics.is_empty(), "{}", describe(&c));
}

#[test]
fn a_statement_match_on_a_failing_call_counts_too() {
    let c = run(&format!(
        "{FAILS}fn f(n: int) -> int {{\nvar r = 0\nmatch risky(n) {{\n.ok(v) => {{ r = v }}\n.failed(_) => {{ r = -1 }}\n}}\nreturn r\n}}"
    ));
    assert!(c.codes().contains(&codes::FAILS_IGNORED), "{}", describe(&c));
}

// ---- how warnings sit with errors ----

#[test]
fn a_warning_does_not_make_the_program_refused() {
    let c = run("fn total(xs: inout [int]) -> int { return xs.count }");
    assert!(c.ok());
    assert!(!c.diagnostics.is_empty());
    assert!(c.diagnostics.iter().all(|d| d.diagnostic.severity == Severity::Warning));
}

#[test]
fn warnings_wait_while_there_are_errors() {
    let c = run("fn total(xs: inout [int]) -> int { return xs.count }\nfn g() -> int { return missing }");
    assert!(!c.ok());
    assert!(c.codes().contains(&codes::UNKNOWN_NAME));
    assert!(
        !c.codes().contains(&codes::INOUT_NOT_CHANGED),
        "advice waits for a program that checks: {}",
        describe(&c)
    );
}

#[test]
fn warning_codes_are_registered_as_warnings() {
    for code in [codes::INOUT_NOT_CHANGED, codes::FAILS_IGNORED] {
        let c = codes::registry().get(code).copied().unwrap();
        assert_eq!(c.severity, Severity::Warning, "{code}");
        assert!(code.starts_with('W'));
    }
}

#[test]
fn shadowing_a_core_name_does_not_warn() {
    // `[call.local-shadows]` allows it; A007 tips about it when it causes a mismatch.
    let c = run("fn f(xs: [int]) -> int {\nlet count = 3\nreturn count + xs.count\n}");
    assert!(c.diagnostics.is_empty(), "{}", describe(&c));
}
