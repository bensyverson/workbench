//! `W014` (`[rec.prefer-match-expression]`): a statement `match` whose every arm only assigns
//! one place, or only returns, is a `match` expression. Each positive case checks the fix-it's
//! text, that it re-parses and re-checks with no finding at all, and that a second pass finds
//! nothing to do; each negative case is quiet.

use crate::common;

use bench_check::*;
use common::*;
use wb_base::Applicability;

const S: &str = "union S { a(n: int), b, c(n: int) }\n";

/// The source after applying the one `W014` fix-it of `body`; asserts it is clean and stable.
fn fixed(body: &str) -> String {
    let source = src(body);
    let c = check_source(&source);
    assert!(c.ok(), "{}", describe(&c));
    let hits: Vec<_> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::MATCH_AS_EXPRESSION)
        .collect();
    assert_eq!(hits.len(), 1, "{}\n--- source ---\n{body}", describe(&c));
    let d = &hits[0].diagnostic;
    assert_eq!(d.applicability, Applicability::Safe);
    assert!(!d.tip.is_empty());
    let out = apply_edits(&source, &d.edits);
    let again = check_source(&out);
    assert!(
        again.diagnostics.is_empty(),
        "{}\n--- fixed ---\n{out}",
        describe(&again)
    );
    out
}

fn warns_w014(body: &str) {
    warns(body, codes::MATCH_AS_EXPRESSION, "");
}

/// A warning of this code is absent (the program may warn otherwise).
fn silent(body: &str) {
    let c = accepts(body);
    assert!(
        !c.codes().contains(&codes::MATCH_AS_EXPRESSION),
        "expected no W014:\n{}\n--- source ---\n{body}",
        describe(&c)
    );
}

// ---- positive: assigns ----

#[test]
fn every_arm_assigning_one_var_warns_and_the_fix_writes_the_assignment_of_a_match() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => {{ x = n }}\n.b => {{ x = 2 }}\n.c(n) => x = n + 1\n}}\nreturn x\n}}"
    );
    warns_w014(&body);
    let out = fixed(&body);
    assert!(
        out.contains("x = match s {\n.a(n) => n\n.b => 2\n.c(n) => n + 1\n}"),
        "{out}"
    );
}

#[test]
fn a_let_with_no_value_just_before_becomes_let_x_equals_match() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nlet x: int\nmatch s {{\n.a(n) => {{ x = n }}\n.b => {{ x = 2 }}\n.c(n) => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    warns_w014(&body);
    let out = fixed(&body);
    assert!(out.contains("let x: int = match s {\n.a(n) => n\n"), "{out}");
    assert!(!out.contains("x = n }"), "{out}");
}

#[test]
fn a_var_with_no_value_just_before_becomes_var_x_equals_match() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nvar x: int\nmatch s {{\n.a(n) => {{ x = n }}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    let out = fixed(&body);
    assert!(out.contains("var x: int = match s {"), "{out}");
}

#[test]
fn a_comment_between_the_let_and_the_match_keeps_the_assignment_form() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nlet x: int\n// pick one\nmatch s {{\n.a(n) => {{ x = n }}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    let out = fixed(&body);
    assert!(out.contains("let x: int\n// pick one\nx = match s {"), "{out}");
}

#[test]
fn a_let_with_a_value_is_kept_and_the_match_assigns_it() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a => {{ x = 1 }}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    let out = fixed(&body);
    assert!(out.contains("var x = 0\nx = match s {"), "{out}");
}

#[test]
fn a_compound_operator_every_arm_shares_is_kept() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nvar t = 0\nmatch s {{\n.a(n) => t += n\n.b => {{ t += 2 }}\n.c => t += 3\n}}\nreturn t\n}}"
    );
    warns_w014(&body);
    let out = fixed(&body);
    assert!(out.contains("t += match s {\n.a(n) => n\n.b => 2\n.c => 3\n}"), "{out}");
}

#[test]
fn a_place_through_a_field_or_an_index_warns() {
    let body = format!(
        "record R {{ v: int }}\n{S}fn f(s: S) -> int {{\nvar r = R(v: 0)\nvar xs = [0, 0]\nmatch s {{\n.a(n) => r.v = n\n.b => r.v = 2\n.c => r.v = 3\n}}\nmatch s {{\n.a(n) => xs[1] = n\n.b => xs[1] = 2\n.c => xs[1] = 3\n}}\nreturn r.v + xs[1]\n}}"
    );
    let c = run(&body);
    assert!(c.ok(), "{}", describe(&c));
    let hits = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::MATCH_AS_EXPRESSION)
        .count();
    assert_eq!(hits, 2, "{}", describe(&c));
}

#[test]
fn an_optional_place_with_none_in_an_arm_still_checks_after_the_fix() {
    let body = format!(
        "{S}fn f(s: S) -> int? {{\nvar x: int? = none\nmatch s {{\n.a(n) => {{ x = n }}\n.b => {{ x = none }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    let out = fixed(&body);
    assert!(
        out.contains("x = match s {\n.a(n) => n\n.b => none\n.c => 3\n}"),
        "{out}"
    );
}

#[test]
fn a_float_place_with_integer_literal_arms_still_checks_after_the_fix() {
    let body = format!(
        "{S}fn f(s: S) -> f64 {{\nvar x = 0.5\nmatch s {{\n.a => {{ x = 1 }}\n.b => {{ x = 2 }}\n.c => {{ x = 2.5 }}\n}}\nreturn x\n}}"
    );
    fixed(&body);
}

#[test]
fn a_match_on_a_failing_call_with_binders_warns() {
    let body = "pub fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn f(n: int) -> int {\nvar r = 0\nmatch risky(n) {\n.ok(v) => { r = v }\n.failed(_) => { r = -1 }\n}\nreturn r\n}";
    let out = fixed(body);
    assert!(
        out.contains("r = match risky(n) {\n.ok(v) => v\n.failed(_) => -1\n}"),
        "{out}"
    );
}

#[test]
fn a_comment_outside_the_replaced_text_survives_the_fix() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\n// choose\nmatch s {{\n// the first\n.a(n) => {{ x = n }}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    let out = fixed(&body);
    assert!(
        out.contains("// choose\nx = match s {\n// the first\n.a(n) => n"),
        "{out}"
    );
}

// ---- positive: returns ----

#[test]
fn every_arm_returning_warns_and_the_fix_writes_return_match() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nmatch s {{\n.a(n) => {{ return n }}\n.b => {{ return 2 }}\n.c(n) => {{ return n + 1 }}\n}}\n}}"
    );
    warns_w014(&body);
    let out = fixed(&body);
    assert!(
        out.contains("return match s {\n.a(n) => n\n.b => 2\n.c(n) => n + 1\n}"),
        "{out}"
    );
}

#[test]
fn a_float_return_with_integer_literal_arms_still_checks_after_the_fix() {
    let body = format!(
        "{S}fn f(s: S) -> f64 {{\nmatch s {{\n.a => {{ return 1 }}\n.b => {{ return 2 }}\n.c => {{ return 2.5 }}\n}}\n}}"
    );
    fixed(&body);
}

#[test]
fn the_fix_is_idempotent_through_the_fixer() {
    let body = format!(
        "{S}fn f(s: S) -> int {{\nlet x: int\nmatch s {{\n.a(n) => {{ x = n }}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    );
    let once = fixed(&body);
    assert!(check_source(&once).diagnostics.is_empty());
    assert!(!once.contains("W014"));
}

// ---- negative ----

#[test]
fn an_arm_of_more_than_one_statement_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nvar y = 0\nmatch s {{\n.a(n) => {{ x = n\ny = 1 }}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x + y\n}}"
    ));
}

#[test]
fn arms_that_assign_different_places_are_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nvar y = 0\nmatch s {{\n.a(n) => x = n\n.b => y = 2\n.c => x = 3\n}}\nreturn x + y\n}}"
    ));
}

#[test]
fn arms_with_different_operators_are_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => x = n\n.b => x += 2\n.c => x = 3\n}}\nreturn x\n}}"
    ));
}

#[test]
fn an_arm_that_assigns_nothing_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => x = n\n.b => {{ }}\n.c => x = 3\n}}\nreturn x\n}}"
    ));
}

#[test]
fn a_wildcard_arm_that_does_nothing_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => x = n\n_ => {{ }}\n}}\nreturn x\n}}"
    ));
}

#[test]
fn a_place_that_names_an_arms_own_binding_is_quiet() {
    // `xs[k]` is a different `k` in each arm: no one expression names the place.
    silent(
        "union T { one(k: int), two(k: int) }\nfn f(t: T) -> [int] {\nvar xs = [0, 0, 0]\nmatch t {\n.one(k) => xs[k] = 1\n.two(k) => xs[k] = 2\n}\nreturn xs\n}",
    );
}

#[test]
fn a_comment_inside_an_arm_block_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => {{\n// n itself\nx = n\n}}\n.b => {{ x = 2 }}\n.c => {{ x = 3 }}\n}}\nreturn x\n}}"
    ));
}

#[test]
fn a_place_that_calls_something_is_quiet() {
    silent(&format!(
        "{S}fn pick(n: int) -> int {{ return n }}\nfn f(s: S) -> int {{\nvar xs = [0, 0]\nmatch s {{\n.a => xs[pick(1)] = 1\n.b => xs[pick(1)] = 2\n.c => xs[pick(1)] = 3\n}}\nreturn xs[1]\n}}"
    ));
}

#[test]
fn a_mix_of_returns_and_assignments_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => {{ return n }}\n.b => x = 2\n.c => x = 3\n}}\nreturn x\n}}"
    ));
}

#[test]
fn a_bare_return_arm_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) {{\nmatch s {{\n.a => {{ return }}\n.b => {{ return }}\n.c => {{ return }}\n}}\n}}"
    ));
}

#[test]
fn a_return_arm_of_more_than_one_statement_is_quiet() {
    silent(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nmatch s {{\n.a(n) => {{ x += 1\nreturn n }}\n.b => {{ return 2 }}\n.c => {{ return 3 }}\n}}\nreturn x\n}}"
    ));
}

#[test]
fn a_match_expression_is_quiet() {
    quiet(&format!(
        "{S}fn f(s: S) -> int {{\nvar x = 0\nx = match s {{\n.a(n) => n\n.b => 2\n.c => 3\n}}\nreturn x\n}}"
    ));
}

#[test]
fn a_match_with_expression_arms_is_quiet() {
    silent(&format!(
        "{S}fn g(n: int) {{ }}\nfn f(s: S) {{\nmatch s {{\n.a(n) => g(n)\n.b => g(2)\n.c => g(3)\n}}\n}}"
    ));
}

#[test]
fn the_fixer_applies_it_safely_including_a_nested_match_and_a_second_run_changes_nothing() {
    let nested = format!(
        "{S}fn f(s: S, t: S) -> int {{\nmatch s {{\n.a(n) => {{\nmatch t {{\n.a(m) => {{ return n + m }}\n_ => {{ return n }}\n}}\n}}\n.b => {{ return 2 }}\n.c => {{ return 3 }}\n}}\n}}"
    );
    let opts = FixOptions::default();
    let once = fix("main.bench", &src(&nested), &MemorySources::new(), &opts);
    assert_eq!(once.stop, Stop::NothingLeft);
    assert!(once.remaining.diagnostics.is_empty(), "{}", describe(&once.remaining));
    assert!(once.applied.iter().all(|a| a.applicability == Applicability::Safe));
    assert_eq!(once.applied.len(), 2);
    let text = &once.files[0].after;
    assert!(!text.contains("{ return"), "{text}");
    let twice = fix("main.bench", text, &MemorySources::new(), &opts);
    assert!(
        twice.files.is_empty() && twice.applied.is_empty(),
        "{:?}",
        twice.applied
    );
}

// The rule's one passing and one warning case for the rule-coverage test.
warns!(
    a_statement_match_that_only_returns_warns,
    "rec.prefer-match-expression",
    codes::MATCH_AS_EXPRESSION,
    "union S { a(n: int), b }\nfn f(s: S) -> int {\nmatch s {\n.a(n) => { return n }\n.b => { return 2 }\n}\n}",
    "returns"
);
quiet!(
    a_match_expression_return_is_quiet,
    "rec.prefer-match-expression",
    "union S { a(n: int), b }\nfn f(s: S) -> int {\nreturn match s {\n.a(n) => n\n.b => 2\n}\n}"
);
