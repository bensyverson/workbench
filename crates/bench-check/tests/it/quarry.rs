//! Cases carried over from the quarry (the unreviewed JS checker's tests), each checked against
//! LANGUAGE.md first: `inout` places, functions that are passed and kept but not stored, literals
//! choosing a core overload, mechanical fixes, and the diagnostics' tips.

use crate::common;

use bench_check::*;
use common::*;

const INOUT: &str = "record S { n: int }\nfn bump(s: inout S, k: int) { s.n += k }\n";

fn with(extra: &str) -> String {
    format!("{INOUT}{extra}")
}

// ---- [inout.syntax], [inout.call-on-value], [decide.inout-places] ----
ok!(
    inout_var_place_ok,
    "inout.syntax",
    &with("fn f() -> int {\nvar s = S(n: 0)\nbump(&s, 1)\nreturn s.n\n}")
);
bad!(
    inout_let_place_bad,
    "inout.syntax",
    codes::NOT_ASSIGNABLE,
    &with("fn f() {\nlet s = S(n: 0)\nbump(&s, 1)\n}"),
    "var"
);
bad!(
    inout_param_place_bad,
    "inout.syntax",
    codes::NOT_ASSIGNABLE,
    &with("fn f(s: S) {\nbump(&s, 1)\n}"),
    "inout"
);
bad!(
    inout_type_bad,
    "inout.syntax",
    codes::MISMATCH,
    &with("fn f() {\nvar s = 1\nbump(&s, 1)\n}")
);
bad!(
    inout_on_value_bad,
    "inout.call-on-value",
    codes::INOUT_MARK,
    &with("fn f() {\nvar s = S(n: 0)\ns.bump(1)\n}"),
    "bump(&"
);
ok!(
    inout_map_default_place_ok,
    "decide.inout-places",
    "fn inc(n: inout int) { n += 1 }\nfn f(m: inout [String: int]) { inc(&m[\"a\", default: 0]) }"
);
bad!(
    inout_map_read_place_bad,
    "decide.inout-places",
    codes::INOUT_MARK,
    "fn inc(n: inout int) { n += 1 }\nfn f(m: inout [String: int]) { inc(&m[\"a\"]) }",
    "default:"
);

fn edits_of(body: &str, code: &str) -> Vec<wb_base::Edit> {
    let c = refuses(body, code);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == code)
        .expect("a finding");
    d.diagnostic.edits.clone()
}

#[test]
fn a_missing_ampersand_is_refused_with_an_edit_that_inserts_it() {
    let text = src(&with("fn f() {\nvar s = S(n: 0)\nbump(s, 1)\n}"));
    let c = check_source(&text);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::INOUT_MARK)
        .expect("INOUT_MARK");
    assert_eq!(d.diagnostic.edits.len(), 1);
    let e = &d.diagnostic.edits[0];
    assert_eq!(e.text, "&");
    assert!(e.range.is_empty());
    assert_eq!(
        &text[e.range.start..e.range.start + 1],
        "s",
        "the `&` goes right before the argument"
    );
}

#[test]
fn a_stray_ampersand_is_refused_with_an_edit_that_deletes_it() {
    let body = "fn g(a: int) -> int { return a }\nfn f() -> int {\nvar x = 1\nreturn g(&x)\n}";
    let text = src(body);
    let edits = edits_of(body, codes::INOUT_MARK);
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].text, "");
    assert_eq!(&text[edits[0].range.start..edits[0].range.end], "&");
}

#[test]
fn a_property_called_with_parentheses_has_an_edit_that_removes_them() {
    let body = "fn f(xs: [int]) -> int { return xs.count() }";
    let text = src(body);
    let edits = edits_of(body, codes::PROPERTY_CALLED);
    assert_eq!(edits.len(), 1);
    assert_eq!(&text[edits[0].range.start..edits[0].range.end], "()");
}

// ---- [fn.lambda]: a function can be passed and kept in a local, never stored or returned ----
ok!(
    function_in_local_ok,
    "fn.lambda",
    "fn f(xs: [int]) -> [int] {\nlet g = (a: int) -> int => a + 1\nlet h: (int) -> int = g\nreturn xs.map(g).map(h)\n}"
);
bad!(
    function_in_record_bad,
    "fn.lambda",
    codes::FN_VALUE,
    "record R { f: (int) -> int }"
);
bad!(
    function_returned_bad,
    "fn.lambda",
    codes::FN_VALUE,
    "fn f() -> (int) -> int { return (a) => a }"
);
bad!(
    function_in_list_type_bad,
    "fn.lambda",
    codes::FN_VALUE,
    "fn f() {\nlet xs: [(int) -> int] = []\n}"
);
bad!(
    function_in_list_literal_bad,
    "fn.lambda",
    codes::FN_VALUE,
    "fn g(a: int) -> int { return a }\nfn f() {\nlet xs = [g, g]\n}"
);
bad!(
    function_in_tuple_bad,
    "fn.lambda",
    codes::FN_VALUE,
    "fn g(a: int) -> int { return a }\nfn f() {\nlet t = (g, 1)\n}"
);
bad!(
    function_returned_by_lambda_bad,
    "fn.lambda",
    codes::FN_VALUE,
    "fn f() {\nlet g = (a: int) -> (int) -> int => (b: int) -> int => b\n}"
);
ok!(
    function_param_of_function_ok,
    "fn.function-param",
    "fn twice(g: (int) -> int, x: int) -> int { return g(g(x)) }\nfn f() -> int { return twice((v) => v + 1, 1) }"
);

// ---- [decide.function-type-unit] ----
ok!(
    unit_function_type_ok,
    "decide.function-type-unit",
    "fn each(xs: [int], g: (int) -> ()) {\nfor x in xs { g(x) }\n}\nfn show(x: int) {}\nfn f() {\neach([1], show)\neach([1], (x) => show(x))\n}"
);

// ---- literals choose a core overload ([num.literal-place], [decide.inference]) ----
ok!(
    literals_choose_float_overload_ok,
    "num.literal-place",
    "fn f() -> f64 {\nlet a: f64 = sqrt(2)\nlet b = min(1, 2.5)\nlet c = max(1, 2)\nlet d: int = abs(-3)\nreturn a + b\n}"
);
ok!(
    literals_settle_a_shared_parameter_ok,
    "decide.inference",
    "fn same<T>(a: T, b: T) -> T { return a }\nfn f(x: f64) -> f64 { return same(1, x) + same(x, 2) + same(1, 2.5) }"
);
bad!(
    literals_two_types_bad,
    "decide.inference",
    codes::MISMATCH,
    "fn same<T>(a: T, b: T) -> T { return a }\nfn f() { let a = same(1, \"a\") }"
);
// Was a refusal (the `0` defaulted to `int` before the lambda was seen); `[decide.reduce-literal]`
// (main thread, 2026-12-04) lets the lambda settle it.
ok!(
    reduce_zero_settles_from_the_lambda_ok,
    "decide.inference",
    "fn f(xs: [f64]) -> f64 { return xs.reduce(0, (acc, v) => acc + v) }"
);
ok!(
    reduce_float_initial_ok,
    "decide.inference",
    "fn f(xs: [int]) -> f64 { return xs.reduce(0.0, (acc, v) => acc + f64(v)) }"
);

// ---- names ----
bad!(
    constant_assign_bad,
    "var.let-var",
    codes::NOT_ASSIGNABLE,
    "let K: int = 1\nfn f() {\nK = 2\n}"
);
bad!(
    unqualified_name_after_bare_use_bad,
    "lines.imports",
    codes::UNKNOWN_NAME,
    "fn f() -> int { return double(2) }"
);
#[test]
fn an_unqualified_use_of_a_qualified_import_tips_the_qualified_form() {
    let c = program(
        "use \"lib.bench\"\nfn f() -> int { return double(2) }",
        &[("lib.bench", "pub fn double(x: int) -> int { return x * 2 }")],
    );
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::UNKNOWN_NAME)
        .expect("UNKNOWN_NAME");
    assert!(d.diagnostic.tip.contains("lib.double"), "{}", d.diagnostic.tip);
}
#[test]
fn a_private_name_says_pub() {
    let c = program(
        "use \"lib.bench\" { nothing }\nfn f() {}",
        &[("lib.bench", "pub fn a() {}")],
    );
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::USE_UNRESOLVED)
        .expect("USE_UNRESOLVED");
    assert!(d.diagnostic.tip.contains("pub"), "{}", d.diagnostic.tip);
}

// ---- diagnostics: every one has a registered code, a message and a position ----
#[test]
fn every_diagnostic_code_this_crate_reports_is_registered() {
    let reg = codes::registry();
    assert!(reg.iter().count() >= 40);
    for src in [
        "fn f() -> int { return missing }",
        "fn f(a: Nothing) {}",
        "fn f() -> int { return \"a\" }",
        "fn f() { let a = 1 + 2.5 }",
    ] {
        let c = run(src);
        for d in &c.diagnostics {
            let code = reg.get(&d.diagnostic.code).expect("registered");
            assert_eq!(code.severity, d.diagnostic.severity);
            assert!(!d.diagnostic.message.is_empty());
        }
    }
}

#[test]
fn syntax_errors_come_through_with_their_file_and_stop_checking_that_file() {
    let c = run("fn f() -> int { if let x = y { return 1 } return 2 }");
    assert!(
        c.diagnostics
            .iter()
            .any(|d| d.diagnostic.code == "E007" && d.file == FileId(0))
    );
    assert!(!c.ok());
}

#[test]
fn an_empty_program_checks() {
    let c = check_source("bench 1\n");
    assert!(c.ok(), "{}", describe(&c));
}
