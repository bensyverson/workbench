//! MODULES.md "Params": `param(<value>, in: <lo>...<hi>)` at build time, `Param<f64>` and
//! `Param<int>` as types and builder fields, a param read by `.value`.

use crate::common;
use bench_check::*;

// ---- [builder.param] `<f>: Param<T>` once, with a param ----
ok!(
    builder_param_ok,
    "builder.param",
    "builder B { t: String, g: Param<f64>, n: Param<int>? }\npub let p = B().t(\"a\").g(param(0.5, in: 0...1))\npub let q = B().t(\"a\").g(param(0.5, in: 0...1)).n(param(3, in: 1...8))"
);
bad!(
    builder_param_plain_number_bad,
    "builder.param",
    codes::MISMATCH,
    "builder B { g: Param<f64> }\npub let p = B().g(0.5)"
);
bad!(
    builder_param_missing_bad,
    "builder.param",
    codes::BUILDER_COUNT,
    "builder B { t: String, g: Param<f64> }\npub let p = B().t(\"a\")"
);

// ---- [param.make] a param is made at build time, with a value and an `in:` range ----
ok!(
    param_make_ok,
    "param.make",
    "let vol = param(0.5, in: 0...1)\nlet steps = param(4, in: 1...16)"
);
bad!(
    param_make_in_fn_bad,
    "param.make",
    codes::BAD_OPERAND,
    "fn f() { let v = param(0.5, in: 0...1) }"
);
bad!(
    param_make_no_range_bad,
    "param.make",
    codes::ARITY,
    "let vol = param(0.5)"
);
bad!(
    param_make_not_number_bad,
    "param.make",
    codes::MISMATCH,
    "let vol = param(\"loud\", in: 0...1)"
);

// ---- [param.slider] a top-level param is a slider by itself, and a lambda uses it by name ----
ok!(
    param_slider_ok,
    "param.slider",
    "let vol = param(0.5, in: 0...1)\nbuilder B { f: (f64) -> f64 }\npub let p = B().f((x) => x * vol.value)"
);
bad!(
    param_slider_plain_number_bad,
    "param.slider",
    codes::MISMATCH,
    "let vol: Param<f64> = 0.5"
);

// ---- [param.type] the type is `Param<f64>` or `Param<int>`; `.value` is its value ----
ok!(
    param_type_ok,
    "param.type",
    "let vol: Param<f64> = param(0.5, in: 0...1)\nlet n: Param<int> = param(3, in: 1...8)\nfn f() -> f64 { return vol.value }\nfn g() -> int { return n.value }"
);
bad!(
    param_type_other_bad,
    "param.type",
    codes::UNKNOWN_TYPE,
    "let s: Param<String> = param(0.5, in: 0...1)"
);
bad!(
    param_type_value_bad,
    "param.type",
    codes::MISMATCH,
    "let n = param(3, in: 1...8)\nfn g() -> f64 { return n.value }"
);

// ---- [param.id] a param is read through `.value`, never changed by code ----
ok!(
    param_id_ok,
    "param.id",
    "let vol = param(0.5, in: 0...1)\nfn loud() -> bool { return vol.value > 0.8 }"
);
bad!(
    param_id_write_bad,
    "param.id",
    codes::PARAM_WRITE,
    "let vol = param(0.5, in: 0...1)\nfn f() { vol.value = 1.0 }"
);

// ---- [settle.param-call] only as a top-level let's whole value or a Param field's argument ----
ok!(
    param_call_ok,
    "settle.param-call",
    "let a = param(50, in: 0...500)\nlet b: Param<f64> = param(50, in: 0...500.5)\nfn f() -> int { return a.value }\nfn g() -> f64 { return b.value }"
);
bad!(
    param_call_expression_bad,
    "settle.param-call",
    codes::BAD_OPERAND,
    "let a = param(1.0, in: 0...2) + 1.0"
);
bad!(
    param_call_default_bad,
    "settle.param-call",
    codes::BAD_OPERAND,
    "builder B { g: Param<f64> = param(0.5, in: 0...1) }"
);
bad!(
    param_call_out_of_range_bad,
    "settle.param-call",
    codes::LITERAL_RANGE,
    "let a = param(5.0, in: 0...1)"
);
bad!(
    param_call_inference_bad,
    "settle.param-call",
    codes::MISMATCH,
    "let a: Param<int> = param(50, in: 0...500.5)"
);

// As the argument of a `Param<f64>` field the field is the place: an int literal makes a `Param<f64>`.
ok!(
    param_call_field_place_ok,
    "settle.param-call",
    "pub builder B { gain: Param<f64>, steps: Param<int> }\npub language B {}\npub let p = B().gain(param(1, in: 0...2)).steps(param(4, in: 0...9))"
);
bad!(
    param_call_field_place_bad,
    "settle.param-call",
    codes::MISMATCH,
    "pub builder B { steps: Param<int> }\npub language B {}\npub let p = B().steps(param(1, in: 0...2.5))"
);

// ---- [settle.param-names] a top-level param belongs to its file; every Program in the file may read it ----
ok!(
    param_names_ok,
    "settle.param-names",
    "pub builder B { gain: Param<f64>, n: int }\npub language B {}\nlet depth = param(0.5, in: 0...1)\npub let a = B().n(1).gain(param(1, in: 0...2))\npub let b = B().n(2).gain(param(0.5, in: 0...1))\nfn f() -> f64 { return depth.value }"
);
bad_files!(
    param_names_other_file_bad,
    "settle.param-names",
    codes::UNKNOWN_NAME,
    "use \"lib.bench\" { B }\nfn f() -> f64 { return depth.value }",
    &[(
        "lib.bench",
        "pub builder B { n: int }\npub language B {}\nlet depth = param(0.5, in: 0...1)"
    )]
);

// ---- [param.id] a write through a param held in a variable or a builder is refused too ----
bad!(
    param_id_write_through_builder_bad,
    "param.id",
    codes::PARAM_WRITE,
    "builder B { g: Param<f64> }\nfn f(c: inout B) { c.g.value = 5.0 }",
    "Read it into a local"
);
bad!(
    param_id_write_through_var_bad,
    "param.id",
    codes::PARAM_WRITE,
    "let vol = param(0.5, in: 0...1)\nfn f() { var v = vol\n v.value = 1.0 }",
    "Read it into a local"
);
bad!(
    param_id_compound_write_bad,
    "param.id",
    codes::PARAM_WRITE,
    "builder B { n: Param<int> }\nfn f(c: inout B) { c.n.value += 1 }",
    "Read it into a local"
);
ok!(
    param_id_copy_of_value_ok,
    "param.id",
    "builder B { g: Param<f64> }\nfn f(c: inout B) -> f64 { var x = c.g.value\n x = 5.0\n return x }"
);

// ---- [settle.param-call] a param's `in:` bounds take the param's own type, constants included ----
ok!(
    param_int_constants_in_int_place_ok,
    "settle.param-call",
    "let FLOOR: int = 1\nlet TOP: int = 8\nlet n: Param<int> = param(3, in: FLOOR...TOP)\nfn g() -> int { return n.value }"
);
ok!(
    param_f64_constants_ok,
    "settle.param-call",
    "let LO: f64 = 0.0\nlet HI: f64 = 1.0\nlet v = param(0.5, in: LO...HI)\nfn g() -> f64 { return v.value }"
);
bad!(
    param_int_constants_without_place_bad,
    "settle.param-call",
    codes::MISMATCH,
    "let FLOOR: int = 1\nlet TOP: int = 8\nlet n = param(3, in: FLOOR...TOP)",
    "match the param's type"
);
bad!(
    param_f64_param_int_constants_bad,
    "settle.param-call",
    codes::MISMATCH,
    "let LO: int = 0\nlet HI: int = 1\nlet v = param(0.5, in: LO...HI)",
    "match the param's type"
);
bad!(
    param_int_param_f64_constants_bad,
    "settle.param-call",
    codes::MISMATCH,
    "let LO: f64 = 0.0\nlet HI: f64 = 8.0\nlet n: Param<int> = param(3, in: LO...HI)",
    "match the param's type"
);

// ---- [param.unit] an optional `unit: "<text>"` names what the number measures, for a person's form ----
ok!(
    param_unit_ok,
    "param.unit",
    "let len = param(43.27, in: 5.0...120.0, unit: \"mm\")\nlet steps = param(4, in: 1...16, unit: \"steps\")"
);
bad!(
    param_unit_not_text_bad,
    "param.unit",
    codes::MISMATCH,
    "let len = param(1.0, in: 0.0...2.0, unit: 3)"
);
bad!(
    param_unit_interpolated_bad,
    "param.unit",
    codes::BAD_OPERAND,
    "let u = \"mm\"\nlet len = param(1.0, in: 0.0...2.0, unit: \"{u}\")"
);
bad!(
    param_unit_wrong_label_bad,
    "param.unit",
    codes::ARITY,
    "let len = param(1.0, in: 0.0...2.0, units: \"mm\")"
);

// ---- [param.curve] an optional `curve: .log` or `.linear` is how the slider maps its travel to the range ----
ok!(
    param_curve_ok,
    "param.curve",
    "let d = param(1000.0, in: 150.0...1000000.0, curve: .log, unit: \"mm\")\nlet e = param(2.0, in: 1.0...8.0, unit: \"mm\", curve: .linear)\nlet n = param(4, in: 1...16, curve: .log)"
);
bad!(
    param_curve_unknown_member_bad,
    "param.curve",
    codes::ARITY,
    "let d = param(1.0, in: 1.0...2.0, curve: .sqrt)"
);
bad!(
    param_curve_not_member_bad,
    "param.curve",
    codes::ARITY,
    "let d = param(1.0, in: 1.0...2.0, curve: 3)"
);
bad!(
    param_curve_twice_bad,
    "param.curve",
    codes::ARITY,
    "let d = param(1.0, in: 1.0...2.0, curve: .log, curve: .linear)"
);
bad!(
    param_log_range_through_zero_bad,
    "param.curve",
    codes::BAD_OPERAND,
    "let d = param(1.0, in: 0.0...2.0, curve: .log)"
);

// ---- [param.id] two params in reach of one name are refused (leaf SStwjC, Ben 2026-12-09) ----

/// The session-77 reproduction: a package module's private `let gain = param(...)` and the entry's
/// own `let gain` both check with the refusal, one error naming both files and both lines.
#[test]
fn param_name_reach_clash_names_both_places() {
    let c = common::program(
        "use \"lib.bench\" { B }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[(
            "lib.bench",
            "pub builder B { n: int }\npub language B {}\nlet gain = param(0.25, in: 0...1)",
        )],
    );
    let hits: Vec<_> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::PARAM_NAME_CLASH)
        .collect();
    assert_eq!(hits.len(), 1, "one error naming both places:\n{}", common::describe(&c));
    let d = &hits[0].diagnostic;
    for needle in ["gain", "main.bench", "lib.bench", "line 3", "line 4"] {
        assert!(d.message.contains(needle), "the message lacks `{needle}`:\n{d:?}");
    }
    assert!(
        d.tip.to_lowercase().contains("rename"),
        "the tip says to rename one:\n{d:?}"
    );
}

/// Two params of different names in the same setup still check clean.
#[test]
fn param_name_reach_other_names_ok() {
    let c = common::program(
        "use \"lib.bench\" { B }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[(
            "lib.bench",
            "pub builder B { n: int }\npub language B {}\nlet vol = param(0.25, in: 0...1)",
        )],
    );
    assert!(
        c.diagnostics.is_empty(),
        "different names check clean:\n{}",
        common::describe(&c)
    );
}

/// A same-named plain `let` that is not a param does not trigger the refusal.
#[test]
fn param_name_reach_plain_let_ok() {
    let c = common::program(
        "use \"lib.bench\" { B }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[(
            "lib.bench",
            "pub builder B { n: int }\npub language B {}\nlet gain: f64 = 5.0",
        )],
    );
    assert!(
        c.diagnostics.is_empty(),
        "a plain let is no param:\n{}",
        common::describe(&c)
    );
}

/// A same-named param in a package module the Program does not reach does not trigger the refusal.
#[test]
fn param_name_reach_file_not_reached_ok() {
    let c = common::program(
        "use \"lib.bench\" { B }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[
            (
                "lib.bench",
                "pub builder B { n: int }\npub language B {}\nlet vol = param(0.25, in: 0...1)",
            ),
            (
                "far.bench",
                "pub builder B { n: int }\npub language B {}\nlet gain = param(0.25, in: 0...1)",
            ),
        ],
    );
    assert!(
        c.diagnostics.is_empty(),
        "an unreached module is out of reach:\n{}",
        common::describe(&c)
    );
}

/// Two same-named params in one file are a duplicate declaration (A003) alone: the name clash is not listed twice.
#[test]
fn param_name_reach_one_file_is_a_duplicate_decl_only() {
    let c = common::program(
        "use \"lib.bench\" { B }\nlet gain = param(0.5, in: 0...1)\nlet gain = param(0.2, in: 0...1)\npub let p = B().n(1)",
        &[("lib.bench", "pub builder B { n: int }\npub language B {}")],
    );
    let codes: Vec<&str> = c.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect();
    assert!(
        codes.contains(&"A003"),
        "a duplicate declaration:\n{}",
        common::describe(&c)
    );
    assert!(
        !codes.contains(&"A091"),
        "no second error for the same clash:\n{}",
        common::describe(&c)
    );
}

/// Probe (rev78c): a param two packages down, reached through another package, clashes with the entry's.
#[test]
fn probe_param_name_clash_through_a_package_chain() {
    let c = common::program(
        "use \"a.bench\" { B }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[
            ("a.bench", "use \"b.bench\" { B }\npub language B {}"),
            ("b.bench", "pub builder B { n: int }\nlet gain = param(0.25, in: 0...1)"),
        ],
    );
    let hits = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::PARAM_NAME_CLASH)
        .count();
    assert_eq!(hits, 1, "{}", common::describe(&c));
}

/// Probe (rev78c): three places for one name are one error listing all three.
#[test]
fn probe_param_name_clash_three_places_one_error() {
    let c = common::program(
        "use \"a.bench\" { B }\nuse \"b.bench\" { C }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[
            (
                "a.bench",
                "pub builder B { n: int }\npub language B {}\nlet gain = param(0.25, in: 0...1)",
            ),
            (
                "b.bench",
                "pub builder C { n: int }\npub language C {}\nlet gain = param(0.75, in: 0...1)",
            ),
        ],
    );
    let hits: Vec<_> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == codes::PARAM_NAME_CLASH)
        .collect();
    assert_eq!(hits.len(), 1, "{}", common::describe(&c));
    let m = &hits[0].diagnostic.message;
    assert!(
        m.contains("a.bench") && m.contains("b.bench") && m.contains("main.bench"),
        "{m}"
    );
}

/// Probe (rev78c): a param shadowed by a local of the same name is no second param.
#[test]
fn probe_param_name_shadowed_by_local_ok() {
    let c = common::program(
        "use \"a.bench\" { B }\nlet gain = param(0.5, in: 0...1)\npub let p = B().n(1)",
        &[(
            "a.bench",
            "pub builder B { n: int }\npub language B {}\nfn f() -> f64 { let gain = 1.0\n return gain }",
        )],
    );
    assert!(c.diagnostics.is_empty(), "{}", common::describe(&c));
}
