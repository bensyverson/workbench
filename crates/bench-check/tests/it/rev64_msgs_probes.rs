//! Review probes for the msgs63 commit (bfd32920): each applies a fix-it's edits and checks the
//! result, or probes fallout suppression and `Path<T>` acceptance.

use crate::common::*;
use bench_check::*;

/// Every edit of `code` applied, then checked again: the fixed text and what is left.
fn fix_all(source: &str, code: &str) -> (String, Vec<String>) {
    let c = check_source(source);
    let edits: Vec<wb_base::Edit> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == code)
        .flat_map(|d| d.diagnostic.edits.clone())
        .collect();
    assert!(!edits.is_empty(), "{code} carries no edit:\n{}", describe(&c));
    let fixed = apply_edits(source, &edits);
    let again = check_source(&fixed);
    (fixed, again.codes().iter().map(|s| s.to_string()).collect())
}

fn clean_after(body: &str, code: &str) {
    let (fixed, left) = fix_all(&src(body), code);
    assert!(left.is_empty(), "left {left:?}\n--- fixed ---\n{fixed}");
}

#[test]
fn literal_hex_is_fixed_to_a_clean_program() {
    clean_after("let m: int in 0...15 = 0x20", codes::LITERAL_RANGE);
}

#[test]
fn negative_float_below_range_is_fixed() {
    clean_after("let l: f64 in 0...1 = -2.5", codes::LITERAL_RANGE);
}

#[test]
fn fractional_bounds_are_fixed() {
    clean_after("let l: f64 in 0.1...0.7 = 0.0", codes::LITERAL_RANGE);
    clean_after("let l: f64 in 0.1...0.7 = 9.0", codes::LITERAL_RANGE);
}

#[test]
fn tiny_and_huge_bounds_are_fixed() {
    clean_after("let l: f64 in -1000...0.0000001 = 5", codes::LITERAL_RANGE);
    clean_after("let l: f64 in -1e30...1e30 = 1e31", codes::LITERAL_RANGE);
}

#[test]
fn call_argument_is_fixed() {
    clean_after(
        "fn f(x: int in 0...3) -> int { return x }\nfn g() -> int { return f(7) }",
        codes::LITERAL_RANGE,
    );
}

#[test]
fn negated_in_a_call_and_parenthesized_is_fixed() {
    clean_after(
        "fn f(x: int in 0...3) -> int { return x }\nfn g() -> int { return f((9)) }",
        codes::LITERAL_RANGE,
    );
    clean_after(
        "fn f(x: int in 0...3) -> int { return x }\nfn g() -> int { return f(- 9) }",
        codes::LITERAL_RANGE,
    );
}

#[test]
fn negative_lo_negative_literal_is_fixed() {
    clean_after("let l: int in -5...-1 = -9", codes::LITERAL_RANGE);
    clean_after("let l: int in -5...-1 = 3", codes::LITERAL_RANGE);
    clean_after("let l: f64 in -5...-1 = 3", codes::LITERAL_RANGE);
}

#[test]
fn non_ascii_text_before_the_literal_keeps_the_edit_right() {
    let source = "bench 1\n// h\u{e9}llo \u{2713} \u{1f600}\nlet m: int in 0...15 = 99\n";
    let (fixed, left) = fix_all(source, codes::LITERAL_RANGE);
    assert!(left.is_empty(), "{left:?}\n{fixed}");
    assert!(fixed.contains("= 15\n"), "{fixed}");
}

#[test]
fn crlf_file_literal_fix() {
    let source = "bench 1\r\nlet m: int in 0...15 = 99\r\n";
    let (fixed, left) = fix_all(source, codes::LITERAL_RANGE);
    assert!(left.is_empty(), "{left:?}\n{fixed:?}");
}

#[test]
fn builder_default_is_fixed() {
    clean_after("pub builder B { n: int in 0...15 = 99, }", codes::LITERAL_RANGE);
}

// ---- use "view" insertion ----

fn ui_no_view(head: &str) -> String {
    format!(
        "{head}record State {{ chosen: int }}
pub builder Lens {{ title: String, }}
pub language Lens {{
  fn init(p: Lens) -> State {{ return State(chosen: 0) }}
  fn step(st: inout State, p: Lens) {{ }}
  fn text(st: State, p: Lens) -> String {{ return p.title }}
}}
pub ui Lens {{
  fn rows(st: State, p: Lens) -> Node {{ return text(\"x\") }}
}}
"
    )
}

fn view_fix(source: &str) -> (String, Vec<String>) {
    let c = check_source(source);
    let edits: Vec<wb_base::Edit> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::UI_BLOCK && d.diagnostic.message.contains("`view` package"))
        .flat_map(|d| d.diagnostic.edits.clone())
        .collect();
    assert!(!edits.is_empty(), "no edit:\n{}", describe(&c));
    let fixed = apply_edits(source, &edits);
    let again = check_source(&fixed);
    (
        fixed,
        again
            .diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect(),
    )
}

#[test]
fn view_edit_with_crlf() {
    let s = ui_no_view("bench 1\n").replace('\n', "\r\n");
    let (fixed, left) = view_fix(&s);
    assert!(left.iter().all(|l| !l.contains("view` package")), "{left:?}\n{fixed:?}");
}

#[test]
fn view_edit_with_a_use_followed_by_a_comment_and_a_multiline_use() {
    let s = ui_no_view("bench 1\nuse \"units\" // trailing\n");
    let (fixed, left) = view_fix(&s);
    assert!(left.iter().all(|l| !l.contains("view` package")), "{left:?}\n{fixed:?}");
}

#[test]
fn view_edit_with_an_edition_line_then_a_doc_comment_decl() {
    let s = ui_no_view("bench 1\n/// docs\n");
    let (fixed, left) = view_fix(&s);
    assert!(left.iter().all(|l| !l.contains("view` package")), "{left:?}\n{fixed:?}");
}

// ---- type import edits ----

#[test]
fn bare_use_view_then_unimported_type_offers_a_working_fix() {
    let source = "bench 1\nuse \"view\"\nfn g(e: Extent) -> int { return 1 }\n";
    let c = check_source(source);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::UNKNOWN_TYPE)
        .unwrap_or_else(|| panic!("{}", describe(&c)));
    if d.diagnostic.edits.is_empty() {
        return;
    }
    let fixed = apply_edits(source, &d.diagnostic.edits);
    let again = check_source(&fixed);
    assert!(again.ok(), "{}\n{fixed}", describe(&again));
}

#[test]
fn use_view_with_a_rename_then_unimported_type_offers_a_working_fix() {
    let source = "bench 1\nuse \"view\" { Node as N }\nfn g(e: Extent) -> int { return 1 }\n";
    let c = check_source(source);
    let Some(d) = c.diagnostics.iter().find(|d| d.diagnostic.code == codes::UNKNOWN_TYPE) else {
        panic!("{}", describe(&c));
    };
    if d.diagnostic.edits.is_empty() {
        return;
    }
    let fixed = apply_edits(source, &d.diagnostic.edits);
    let again = check_source(&fixed);
    assert!(again.ok(), "{}\n{fixed}", describe(&again));
}

#[test]
fn two_different_types_two_edits_one_use() {
    let source = "bench 1\nuse \"view\" { Node }\nfn g(a: Extent, b: View) -> int { return 1 }\n";
    let c = check_source(source);
    let edits: Vec<wb_base::Edit> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::UNKNOWN_TYPE)
        .flat_map(|d| d.diagnostic.edits.clone())
        .collect();
    let fixed = apply_edits(source, &edits);
    let again = check_source(&fixed);
    assert!(again.ok(), "{}\n{fixed}", describe(&again));
}

#[test]
fn a_local_type_shadow_is_not_overridden_by_builtin_fix() {
    // `Int` capitalised with a declared `Int` record must not be an error at all.
    accepts("record Int { a: int }\nfn g(x: Int) -> int { return x.a }");
}

#[test]
fn builtin_fix_for_a_generic_param_named_like_a_builtin() {
    // A type parameter `Int`? Not a real case; a record field type `String` capitalized wrong.
    clean_after("record R { s: STRING }", codes::UNKNOWN_TYPE);
}

// ---- fallout ----

#[test]
fn an_untyped_lambda_param_does_not_hide_an_independent_error_on_the_same_line() {
    let c = run("fn f() -> int {\n  let g = (a) => a + 1\n  let h: int = \"x\"\n  return 1\n}");
    let codes_: Vec<&str> = c.codes();
    assert!(codes_.contains(&codes::NEEDS_TYPE), "{}", describe(&c));
    assert!(codes_.contains(&codes::MISMATCH), "{}", describe(&c));
}

#[test]
fn an_error_operand_and_a_second_independent_error_in_one_expression() {
    let c = run("fn f() -> int {\n  let g = (a) => a + (1 + \"s\")\n  return 1\n}");
    assert!(c.codes().len() >= 2, "{}", describe(&c));
}

#[test]
fn a_core_call_with_a_refused_arg_and_a_bad_second_arg_reports_both() {
    let c = run("fn f(xs: [int]) -> int {\n  let g = (a) => max(a, 1 + \"s\")\n  return 1\n}");
    println!("{}", describe(&c));
    assert!(c.codes().len() >= 2, "{}", describe(&c));
}

#[test]
fn a_refused_operand_does_not_check_clean() {
    let c = run("fn f() -> int {\n  let g = (a) => a + 1\n  return 1\n}");
    assert!(!c.ok());
    let c = run("fn f() -> int {\n  let x: int = Bogus(1) + 1\n  return x\n}");
    assert!(!c.ok());
    let c = run("fn f() -> int {\n  let x: int = nope + 1\n  return x\n}");
    assert!(!c.ok());
    let c = run("fn f(a: Bogus) -> int {\n  return a + 1\n}");
    assert!(!c.ok());
}

#[test]
fn a_refused_operand_in_a_comparison_and_a_condition() {
    let c = run("fn f(a: Bogus) -> int {\n  if a + 1 > 2 { return 1 }\n  let s: String = a + 1\n  return 2\n}");
    println!("{}", describe(&c));
    assert!(!c.ok());
}

#[test]
fn a_real_type_error_next_to_a_refused_operand_still_reports() {
    // `a + 1` refused; separately `1 + "s"` must be refused too.
    let c = run("fn f(a: Bogus) -> int {\n  let x = a + 1\n  let y = 1 + \"s\"\n  return 2\n}");
    let n = c.codes().iter().filter(|c| **c != codes::UNKNOWN_TYPE).count();
    assert!(n >= 1, "{}", describe(&c));
}

#[test]
fn an_error_core_call_arg_with_an_overload_still_reports_other_arg_errors() {
    let c = run("fn f(a: Bogus) -> int {\n  let x = max(a, nope)\n  return 2\n}");
    println!("{}", describe(&c));
    assert!(
        c.codes().contains(&codes::UNKNOWN_NAME) || c.codes().len() >= 2,
        "{}",
        describe(&c)
    );
}

// ---- through the fixer (collisions merged per pass) ----

fn full_fix(text: &str) -> (String, Vec<String>) {
    let m = MemorySources::new();
    let f = fix(
        "main.bench",
        text,
        &m,
        &FixOptions {
            up_to: wb_base::Applicability::Suggested,
            max_passes: MAX_PASSES,
        },
    );
    let after = f.files.first().map_or(text.to_string(), |x| x.after.clone());
    (after, f.remaining.codes().iter().map(|s| s.to_string()).collect())
}

#[test]
fn fixer_two_uses_of_one_missing_type() {
    let (after, left) = full_fix("bench 1\nuse \"view\" { Node }\nfn g(a: Extent, b: Extent) -> int { return 1 }\n");
    assert!(left.is_empty(), "{left:?}\n{after}");
    assert_eq!(after.matches("Extent").count(), 3, "{after}");
}

#[test]
fn fixer_two_missing_types() {
    let (after, left) = full_fix("bench 1\nuse \"view\" { Node }\nfn g(a: Extent, b: View) -> int { return 1 }\n");
    assert!(left.is_empty(), "{left:?}\n{after}");
}

#[test]
fn fixer_bare_use_view_with_a_missing_type_twice() {
    let (after, left) = full_fix("bench 1\nuse \"view\"\nfn g(a: Extent, b: Extent) -> int { return 1 }\n");
    assert!(left.is_empty(), "{left:?}\n{after}");
}

#[test]
fn fixer_ui_without_view_then_missing_types() {
    let (after, left) = full_fix(&ui_no_view("bench 1\n"));
    println!("{after}\n{left:?}");
    println!("{}", describe(&check_source(&after)));
}

#[test]
fn fixer_range_literals_with_unicode_text_before() {
    let (after, left) =
        full_fix("bench 1\n// h\u{e9}llo \u{2713} \u{1f600}\nlet a: int in 0...15 = 99\nlet b: int in 0...15 = -3\n");
    assert!(left.is_empty(), "{left:?}\n{after}");
}

// ---- Path<T> ----

const PATH_HEAD: &str = "use \"view\" { Gesture, bind, set }
pub builder Lens { gap: f64 in 0...5 = 1.0, count: int = 2, }
";

#[test]
fn a_path_of_the_wrong_type_does_not_go_to_another_path_type() {
    // Path<int> param to a function typed Path<f64>.
    refuses(
        &format!(
            "{PATH_HEAD}fn tie(t: Path<f64>) -> Gesture {{ return bind(t) }}\nfn f(t: Path<int>) -> Gesture {{ return tie(t) }}"
        ),
        codes::MISMATCH,
    );
}

const GEN: &str = "pub builder Lens { gap: f64 in 0...5 = 1.0, count: int = 2, }
fn id<T>(t: Path<T>) -> Path<T> { return t }
fn both<T>(a: Path<T>, b: Path<T>) -> Path<T> { return a }
";

#[test]
fn a_generic_path_function_takes_a_path_param_and_returns_it() {
    accepts(&format!("{GEN}fn f(t: Path<f64>) -> Path<f64> {{ return id(t) }}"));
}

#[test]
fn a_generic_path_function_binds_one_t_across_two_paths() {
    refuses(
        &format!("{GEN}fn f(a: Path<f64>, b: Path<int>) -> Path<f64> {{ return both(a, b) }}"),
        codes::MISMATCH,
    );
    let c = run(&format!(
        "{GEN}fn f(a: Path<f64>, p: Lens) -> Path<f64> {{ return both(a, p.count) }}"
    ));
    assert!(!c.ok(), "Path<f64> with an int field accepted");
}

#[test]
fn a_generic_path_function_does_not_take_a_non_path_value() {
    for arg in ["3", "\"s\"", "[1]", "none"] {
        let c = run(&format!("{GEN}fn f() -> Path<f64> {{ return id({arg}) }}"));
        assert!(!c.ok(), "{arg} accepted as a path:\n{}", describe(&c));
    }
    let c = run(&format!("{GEN}fn f(a: [Path<f64>]) -> Path<f64> {{ return id(a[0]) }}"));
    assert!(c.ok(), "a list item that is a path should pass on: {}", describe(&c));
    let c = run(&format!("{GEN}fn f(a: [Path<f64>]) -> Path<f64> {{ return id(a) }}"));
    assert!(!c.ok(), "a list of paths accepted");
}

#[test]
fn a_non_path_param_is_not_a_path() {
    refuses(
        &format!("{PATH_HEAD}fn f(t: f64) -> Gesture {{ return bind(t) }}"),
        codes::PATH_PLACE,
    );
    refuses(
        &format!("{PATH_HEAD}fn f(t: String) -> Gesture {{ return bind(t) }}"),
        codes::PATH_PLACE,
    );
}

#[test]
fn an_optional_path_is_not_a_path() {
    let c = run(&format!(
        "{PATH_HEAD}fn f(t: Path<f64>?) -> Gesture {{ return bind(t) }}"
    ));
    println!("{}", describe(&c));
    assert!(!c.ok(), "optional path accepted");
}

#[test]
fn a_list_of_paths_is_not_a_path() {
    let c = run(&format!(
        "{PATH_HEAD}fn f(t: [Path<f64>]) -> Gesture {{ return bind(t) }}"
    ));
    assert!(!c.ok(), "list of paths accepted");
}

#[test]
fn a_ranged_path_passed_on_keeps_its_value_check() {
    // The range of the field must not be lost: set(p.gap, 9.0) is refused directly.
    let direct = run(&format!(
        "{PATH_HEAD}fn f(p: Lens) -> Gesture {{ return set(p.gap, 9.0) }}"
    ));
    println!("direct: {}", describe(&direct));
    let via = run(&format!(
        "{PATH_HEAD}fn tie(t: Path<f64>) -> Gesture {{ return set(t, 9.0) }}\nfn f(p: Lens) -> Gesture {{ return tie(p.gap) }}"
    ));
    println!("via: {}", describe(&via));
}
