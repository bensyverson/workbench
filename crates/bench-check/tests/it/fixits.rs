//! Fix-its (`[decide.fix-its]`): a refusal with an obvious fix carries a machine-applicable
//! edit, and each test here applies the edits to the source, checks it again, and asserts the
//! code is gone and the program checks (or exactly the codes named are left).

use crate::common;

use bench_check::*;
use common::*;

#[test]
fn a_missing_amp_is_added() {
    let fixed = fixes(
        "fn inc(n: inout int) { n += 1 }\nfn f() { var a = 1\ninc(a)\n}",
        codes::INOUT_MARK,
        &[],
    );
    assert!(fixed.contains("inc(&a)"), "{fixed}");
}

#[test]
fn a_stray_amp_is_removed() {
    let fixed = fixes(
        "fn show(n: int) -> int { return n }\nfn f() -> int { var a = 1\nreturn show(&a)\n}",
        codes::INOUT_MARK,
        &[],
    );
    assert!(fixed.contains("show(a)"), "{fixed}");
}

#[test]
fn count_called_loses_its_parentheses() {
    let fixed = fixes(
        "fn f(xs: [int]) -> int { return xs.count() }",
        codes::PROPERTY_CALLED,
        &[],
    );
    assert!(fixed.contains("xs.count }"), "{fixed}");
}

#[test]
fn a_property_called_in_a_chain_loses_its_parentheses() {
    let fixed = fixes(
        "fn f(s: String) -> int { return s.chars.count().abs() }",
        codes::PROPERTY_CALLED,
        &[],
    );
    assert!(fixed.contains("s.chars.count.abs()"), "{fixed}");
}

#[test]
fn a_function_used_as_a_property_gets_parentheses() {
    let fixed = fixes("fn f(xs: [int]) -> [int] { return xs.reversed }", codes::NO_MEMBER, &[]);
    assert!(fixed.contains("xs.reversed() }"), "{fixed}");
}

#[test]
fn a_string_function_used_as_a_property_gets_parentheses() {
    let fixed = fixes("fn f(s: String) -> String { return s.trim }", codes::NO_MEMBER, &[]);
    assert!(fixed.contains("s.trim() }"), "{fixed}");
}

#[test]
fn a_function_that_needs_arguments_gets_no_parentheses_edit() {
    // `contains` takes an argument: an empty `()` would only trade one refusal for another.
    let c = run("fn f(xs: [int]) -> bool { return xs.contains }");
    assert!(c.codes().contains(&codes::NO_MEMBER), "{}", describe(&c));
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
}

#[test]
fn try_on_a_call_that_cannot_fail_is_removed() {
    let fixed = fixes(
        "fn g(x: int) -> int { return x }\nfn f(x: int) -> int fails {\nreturn try g(x)\n}",
        codes::FAIL_CONTEXT,
        &[],
    );
    assert!(fixed.contains("return g(x)"), "{fixed}");
}

#[test]
fn a_try_that_the_function_cannot_pass_up_has_no_edit() {
    // The fix here is a choice (make `f` fail, or `match` the call), not an edit.
    let c = run("fn g(x: int) -> int fails { return x }\nfn f(x: int) -> int {\nreturn try g(x)\n}");
    assert!(c.codes().contains(&codes::FAIL_CONTEXT), "{}", describe(&c));
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
}

#[test]
fn an_expression_statement_is_removed_with_its_line() {
    let fixed = fixes("fn f(x: int) -> int {\n  x + 1\n  return x\n}", codes::NOT_A_CALL, &[]);
    assert!(fixed.contains("{\n  return x\n}"), "{fixed}");
}

#[test]
fn an_expression_statement_on_a_shared_line_is_removed_alone() {
    let fixed = fixes("fn f(x: int) { x + 1 }", codes::NOT_A_CALL, &[]);
    assert!(!fixed.contains("x + 1"), "{fixed}");
}

#[test]
fn an_inout_default_is_removed() {
    let fixed = fixes("fn f(x: inout int = 1) { x += 1 }", codes::INOUT_DEFAULT, &[]);
    assert!(fixed.contains("x: inout int)"), "{fixed}");
}

// The rule's own pair: the refusal carries the edit (above), and what the edit gives checks.
ok!(
    fix_its_fixed_program_ok,
    "decide.fix-its",
    "fn f(xs: [int]) -> int { return xs.count }"
);
bad!(
    fix_its_refusal_bad,
    "decide.fix-its",
    codes::PROPERTY_CALLED,
    "fn f(xs: [int]) -> int { return xs.count() }"
);

const FAILS: &str = "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn risky_list(n: int) -> [int] fails { return [n] }\n";

#[test]
fn an_unmarked_failing_call_gets_try() {
    let fixed = fixes(
        &format!("{FAILS}fn f(n: int) -> int fails {{\nlet v = risky(n)\nreturn v\n}}"),
        codes::UNMARKED_FAILURE,
        &[],
    );
    assert!(fixed.contains("let v = try risky(n)"), "{fixed}");
}

#[test]
fn an_unmarked_failing_call_in_a_chain_gets_parenthesized_try() {
    let fixed = fixes(
        &format!("{FAILS}fn f(n: int) -> int fails {{\nreturn risky_list(n).count\n}}"),
        codes::UNMARKED_FAILURE,
        &[],
    );
    assert!(fixed.contains("(try risky_list(n)).count"), "{fixed}");
}

#[test]
fn an_unmarked_failing_call_gets_no_edit_where_try_would_not_fit() {
    let c = run(&format!("{FAILS}fn f(n: int) -> int {{\nreturn risky(n)\n}}"));
    assert!(c.codes().contains(&codes::UNMARKED_FAILURE), "{}", describe(&c));
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "a function that cannot fail gets no `try` edit"
    );
}

// ---- applicability: each fix-it says how far it can be trusted ----

use wb_base::Applicability::{self, Safe, Suggested};

/// The applicability of every diagnostic with `code` that carries edits (at least one).
fn applicability(source: &str, code: &str) -> Vec<Applicability> {
    let c = check_source(source);
    let found: Vec<Applicability> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == code && !d.diagnostic.edits.is_empty())
        .map(|d| d.diagnostic.applicability)
        .collect();
    assert!(!found.is_empty(), "{code} carries no edit:\n{}", describe(&c));
    found
}

fn applicability_of(body: &str, code: &str) -> Vec<Applicability> {
    applicability(&src(body), code)
}

#[test]
fn a_missing_amp_is_safe() {
    let a = applicability_of(
        "fn inc(n: inout int) { n += 1 }\nfn f() { var a = 1\ninc(a)\n}",
        codes::INOUT_MARK,
    );
    assert_eq!(a, [Safe]);
}

#[test]
fn a_stray_amp_is_safe() {
    let a = applicability_of(
        "fn show(n: int) -> int { return n }\nfn f() -> int { var a = 1\nreturn show(&a)\n}",
        codes::INOUT_MARK,
    );
    assert_eq!(a, [Safe]);
}

#[test]
fn a_property_called_is_safe() {
    let a = applicability_of("fn f(xs: [int]) -> int { return xs.count() }", codes::PROPERTY_CALLED);
    assert_eq!(a, [Safe]);
}

#[test]
fn a_function_used_as_a_property_is_suggested() {
    let a = applicability_of("fn f(xs: [int]) -> [int] { return xs.reversed }", codes::NO_MEMBER);
    assert_eq!(a, [Suggested]);
}

#[test]
fn a_try_that_cannot_fail_is_safe() {
    let a = applicability_of(
        "fn g(x: int) -> int { return x }\nfn f(x: int) -> int fails {\nreturn try g(x)\n}",
        codes::FAIL_CONTEXT,
    );
    assert_eq!(a, [Safe]);
}

#[test]
fn an_inout_default_removed_is_suggested() {
    let a = applicability_of("fn f(x: inout int = 1) { x += 1 }", codes::INOUT_DEFAULT);
    assert_eq!(a, [Suggested]);
}

#[test]
fn an_expression_statement_removed_is_suggested() {
    let a = applicability_of("fn f(x: int) -> int {\n  x + 1\n  return x\n}", codes::NOT_A_CALL);
    assert_eq!(a, [Suggested]);
}

#[test]
fn a_missing_try_is_safe() {
    let a = applicability_of(
        &format!("{FAILS}fn f(n: int) -> int fails {{\nlet v = risky(n)\nreturn v\n}}"),
        codes::UNMARKED_FAILURE,
    );
    assert_eq!(a, [Safe]);
}

#[test]
fn the_parsers_semicolon_and_edition_edits_are_safe() {
    let semi = check_source("bench 1\nfn f() -> int { return 1; }\n");
    let d = semi
        .diagnostics
        .iter()
        .find(|d| !d.diagnostic.edits.is_empty())
        .unwrap();
    assert_eq!(d.diagnostic.applicability, Safe);
    let edition = check_source("fn f() -> int { return 1 }\n");
    let d = edition
        .diagnostics
        .iter()
        .find(|d| !d.diagnostic.edits.is_empty())
        .unwrap();
    assert_eq!(d.diagnostic.applicability, Safe);
}

// ---- Found by the stage 4 dogfood (session 54) ----

const PARAM_F64: &str = "pub builder B { gain: Param<f64> }\npub language B {}\n";

#[test]
fn a_param_let_of_int_literals_where_a_f64_param_goes_is_named_and_given_float_literals() {
    // [settle.param-call]: a top-level `param(...)` of integer literals is a `Param<int>`; the
    // finding is at the call that reads it, so it names the `let` and rewrites its literals.
    let body = format!("{PARAM_F64}let g = param(50, in: 0...500)\npub let p = B().gain(g)");
    refuses_with(&body, codes::MISMATCH, "`g`");
    let fixed = fixes(&body, codes::MISMATCH, &[]);
    assert!(fixed.contains("let g = param(50.0, in: 0.0...500.0)"), "{fixed}");
}

#[test]
fn a_param_let_with_negative_int_literals_gets_negative_float_literals() {
    let body = format!("{PARAM_F64}let g = param(-5, in: -10...10)\npub let p = B().gain(g)");
    let fixed = fixes(&body, codes::MISMATCH, &[]);
    assert!(fixed.contains("let g = param(-5.0, in: -10.0...10.0)"), "{fixed}");
}

#[test]
fn a_param_let_to_float_literals_is_suggested() {
    let body = format!("{PARAM_F64}let g = param(50, in: 0...500)\npub let p = B().gain(g)");
    assert_eq!(applicability_of(&body, codes::MISMATCH), [Suggested]);
}

#[test]
fn a_param_let_with_a_written_type_gets_no_literal_edit() {
    // The `let` says `Param<int>` itself: rewriting its literals would trade one refusal for another.
    let body = format!("{PARAM_F64}let g: Param<int> = param(50, in: 0...500)\npub let p = B().gain(g)");
    let c = refuses(&body, codes::MISMATCH);
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
}

const NAMED: &str = "name Col\npub builder Tab { col: [Col: (f64) -> f64] }\npub language Tab {}\n";

#[test]
fn a_part_let_that_declares_names_is_offered_pub() {
    // [settle.program-def]: only a `pub let` of a root builder declares names, so A065 offers `pub`.
    let fixed = fixes(
        &format!("{NAMED}let p = Tab().col(x, (v) => v)"),
        codes::NAME_DECLARED,
        &[],
    );
    assert!(fixed.contains("pub let p = Tab().col(x, (v) => v)"), "{fixed}");
}

#[test]
fn a_part_let_offered_pub_is_suggested() {
    let a = applicability_of(&format!("{NAMED}let p = Tab().col(x, (v) => v)"), codes::NAME_DECLARED);
    assert_eq!(a, [Suggested]);
}

#[test]
fn a_chain_in_a_function_that_declares_names_is_offered_nothing() {
    // `pub` cannot help a chain in a function: no edit.
    let c = refuses(
        &format!("{NAMED}fn f() -> Tab {{ return Tab().col(x, (v) => v) }}"),
        codes::NAME_DECLARED,
    );
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
}

#[test]
fn a_string_constant_is_given_its_type() {
    // [lines.constants]: a top-level constant writes its type; a literal's is obvious, so it is offered.
    let fixed = fixes(
        "let sample = \"a b c\"\nfn f() -> String { return sample }",
        codes::NEEDS_TYPE,
        &[],
    );
    assert!(fixed.contains("let sample: String = \"a b c\""), "{fixed}");
}

#[test]
fn number_and_bool_constants_are_given_their_types() {
    let fixed = fixes(
        "let n = 5\nlet x = 2.5\nlet b = true\nfn f() -> int { return n }\nfn g() -> f64 { return x }\nfn h() -> bool { return b }",
        codes::NEEDS_TYPE,
        &[],
    );
    assert!(fixed.contains("let n: int = 5"), "{fixed}");
    assert!(fixed.contains("let x: f64 = 2.5"), "{fixed}");
    assert!(fixed.contains("let b: bool = true"), "{fixed}");
}

#[test]
fn a_constant_of_another_value_gets_no_type_edit() {
    let body = "let xs = [1, 2]\nfn f() -> [int] { return xs }";
    let c = refuses(body, codes::NEEDS_TYPE);
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
    // The tip says why a top-level constant needs its type written when a local `let` does not.
    refuses_with(body, codes::NEEDS_TYPE, "local");
}

// ---- [num.compare-types]: a comparison across number types converts one side ----

#[test]
fn a_comparison_across_types_widens_the_int_side_exactly() {
    let body = "fn f(a: int, b: f64) -> bool { return a < b }";
    let fixed = fixes(body, codes::NUM_MIX, &[]);
    assert!(fixed.contains("return f64(a) < b"), "{fixed}");
    assert_eq!(applicability_of(body, codes::NUM_MIX), [Safe]);
}

#[test]
fn a_comparison_widens_whichever_side_converts_exactly() {
    let fixed = fixes("fn f(a: f64, b: int) -> bool { return a == b }", codes::NUM_MIX, &[]);
    assert!(fixed.contains("return a == f64(b)"), "{fixed}");
    let fixed = fixes("fn f(a: u8, b: int) -> bool { return a >= b }", codes::NUM_MIX, &[]);
    assert!(fixed.contains("return int(a) >= b"), "{fixed}");
    let fixed = fixes("fn f(a: f64, b: f32) -> bool { return a != b }", codes::NUM_MIX, &[]);
    assert!(fixed.contains("return a != f64(b)"), "{fixed}");
    let body = "fn f(a: u16, b: f32) -> bool { return a <= b }";
    assert!(fixes(body, codes::NUM_MIX, &[]).contains("return f32(a) <= b"));
    assert_eq!(applicability_of(body, codes::NUM_MIX), [Safe]);
}

#[test]
fn a_comparison_with_no_exact_conversion_is_suggested() {
    // Neither `int` nor `u32` holds every value of the other: the edit may trap, so it is a suggestion.
    let body = "fn f(a: int, b: u32) -> bool { return a < b }";
    let fixed = fixes(body, codes::NUM_MIX, &[]);
    assert!(fixed.contains("return a < int(b)"), "{fixed}");
    assert_eq!(applicability_of(body, codes::NUM_MIX), [Suggested]);
    // An `int` into an `f32` rounds past 2^24; the integer side converts to the float.
    let body = "fn f(a: f32, b: int) -> bool { return a > b }";
    assert!(fixes(body, codes::NUM_MIX, &[]).contains("return a > f32(b)"));
    assert_eq!(applicability_of(body, codes::NUM_MIX), [Suggested]);
}

#[test]
fn a_literal_that_does_not_fit_converts_the_other_side() {
    // `-1` cannot be a `u32`, so it stays an `int`; wrapping it in `u32(...)` would always trap.
    let body = "fn f(u: u32) -> bool { return -1 < u }";
    let fixed = fixes(body, codes::NUM_MIX, &[]);
    assert!(fixed.contains("return -1 < int(u)"), "{fixed}");
    assert_eq!(applicability_of(body, codes::NUM_MIX), [Suggested]);
}

#[test]
fn a_comparison_with_an_optional_converts_the_plain_side() {
    let fixed = fixes("fn f(a: f64?, b: int) -> bool { return a == b }", codes::NUM_MIX, &[]);
    assert!(fixed.contains("return a == f64(b)"), "{fixed}");
    // The optional side is never wrapped (`f64(<int?>)` takes no optional); the plain side
    // converts, here inexactly.
    let body = "fn f(a: int?, b: f64) -> bool { return a == b }";
    assert!(fixes(body, codes::NUM_MIX, &[]).contains("return a == int(b)"));
    assert_eq!(applicability_of(body, codes::NUM_MIX), [Suggested]);
}
