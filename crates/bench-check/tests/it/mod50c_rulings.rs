//! The main thread's session-50 rulings on mod50b's questions, and the cheap messages left from
//! the first modules pass. Each test is red on fdaf77af.

use crate::common;

use bench_check::*;
use common::*;

// ---- ParamF64 and ParamInt are no names a user writes: a param is `Param<T>` ----

#[test]
fn param_record_names_are_refused() {
    refuses("fn f(p: ParamF64) -> f64 { return p.value }", codes::KIT_OPAQUE);
    refuses("fn f(p: ParamInt) -> int { return p.value }", codes::KIT_OPAQUE);
}

#[test]
fn param_shows_as_param_of_t() {
    let c = refuses("let v = param(0.5, in: 0...1)\nlet w: String = v", codes::MISMATCH);
    let text = describe(&c);
    assert!(text.contains("Param<f64>"), "{text}");
    assert!(!text.contains("ParamF64"), "{text}");
}

#[test]
fn param_of_t_still_works() {
    accepts("let v: Param<f64> = param(0.5, in: 0...1)\nfn f() -> f64 { return v.value }");
}

// ---- A Site is opaque: it cannot be printed ----

const SITE: &str = "name Col\nunion Problem { dup(n: int, at: Site), empty }\npub builder B { t: [int], c: [Col: (f64) -> f64] }\npub language B {\n";

#[test]
fn a_site_in_interpolation_is_refused() {
    let body =
        format!("{SITE}fn check(p: B) -> [Problem] {{ let s = site(p.t[0])\n let m = \"at {{s}}\"\n return [] }}\n}}");
    refuses_with(&body, codes::KIT_OPAQUE, "Site");
}

#[test]
fn a_site_kept_and_passed_still_works() {
    let body = format!("{SITE}fn check(p: B) -> [Problem] {{ return [.dup(n: 1, at: site(p.t[0]))] }}\n}}");
    accepts(&body);
}

// ---- member.rs: the tip prints the type, not a literal `{shown}` ----

#[test]
fn record_type_member_tip_names_the_type() {
    let c = refuses("record R { a: int }\nfn f() -> int { return R.a }", codes::NO_MEMBER);
    let text = describe(&c);
    assert!(!text.contains("{shown}"), "{text}");
    assert!(text.contains("R(<field>"), "{text}");
}

// ---- no tip prints a literal `{name}` ----

#[test]
fn tips_print_the_name_not_a_placeholder() {
    let c = run("record R { a: int }\nfn f() { let x = .red }");
    let text = describe(&c);
    // fVLRCw (2026-12-08): a leading dot with no place is one finding at the `let`, whose tip types the local.
    assert!(!text.contains("{name}") && text.contains("let x: <Type>"), "{text}");
    let m =
        MemorySources::new().with_package_files("geo", &[("geo.bench", "bench 1\npub fn d() -> int { return 1 }\n")]);
    let c = check("main.bench", "bench 1\nuse geo\nfn f() -> int { return geo }\n", &m);
    let text = describe(&c);
    assert!(!text.contains("{name}") && text.contains("geo.<name>"), "{text}");
}

// ---- [range.literal]: a literal out of range is one diagnostic, not A009 and then A056 ----

#[test]
fn a_literal_out_of_range_gives_one_diagnostic() {
    for body in [
        "let x: int in 0...10 = 20",
        "fn f() { let a: int in 0...10 = 2.5 }",
        "fn f() { var a: f64 in 0...1 = 0.5\na = 5.0 }",
        "fn f() -> f64 in 0...1 { return 5.0 }",
        "fn g(x: f64 in 0...1) {}\nfn f() { g(5.0) }",
        "record R { a: f64 in 0...1 }\nfn f() { let r = R(a: 5.0) }",
        "fn f() { var a: f64 in 0...1 = 0.5\na = 5 }",
    ] {
        assert_eq!(run(body).codes(), vec![codes::LITERAL_RANGE], "{body}");
    }
}

#[test]
fn a_computed_value_out_of_range_is_still_a_range_place_error() {
    refuses("fn f(x: f64) { let y: f64 in 0...1 = x }", codes::RANGE_PLACE);
}

// ---- [pkg.export]: the tip for a private import names the word that fits the importer ----

fn tip_for(entry: &str, pkg_files: &[(&str, &str)]) -> String {
    let m = MemorySources::new().with_package_files("geo", pkg_files);
    let c = check("main.bench", entry, &m);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::USE_UNRESOLVED)
        .unwrap_or_else(|| panic!("no A-use code: {}", describe(&c)));
    d.diagnostic.tip.clone()
}

#[test]
fn an_in_package_private_import_says_pub() {
    let tip = tip_for(
        "bench 1\nuse geo\n",
        &[
            (
                "geo.bench",
                "bench 1\nuse \"pt.bench\" { Pt }\nexport fn d(p: Pt) -> f64 { return p.x }\n",
            ),
            ("pt.bench", "bench 1\nrecord Pt { x: f64 }\n"),
        ],
    );
    assert!(tip.contains("`pub`") && !tip.contains("`export`"), "{tip}");
}

#[test]
fn an_outside_private_import_says_export() {
    let tip = tip_for(
        "bench 1\nuse geo { Pt }\n",
        &[("geo.bench", "bench 1\npub record Pt { x: f64 }\n")],
    );
    assert!(tip.contains("`export`"), "{tip}");
}

// A qualified name another file does not share: inside one package the fix is `pub`, from outside it is `export`.
fn qualified_tip(entry: &str, pkg_files: &[(&str, &str)]) -> String {
    let m = MemorySources::new().with_package_files("geo", pkg_files);
    let c = check("main.bench", entry, &m);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::UNKNOWN_NAME)
        .unwrap_or_else(|| panic!("no A001: {}", describe(&c)));
    d.diagnostic.tip.clone()
}

#[test]
fn a_qualified_private_name_in_the_same_package_says_pub() {
    let tip = qualified_tip(
        "bench 1\nuse geo\n",
        &[
            (
                "geo.bench",
                "bench 1\nuse \"pt.bench\"\nexport fn d(x: f64) -> f64 { return pt.secret(x) }\n",
            ),
            ("pt.bench", "bench 1\nfn secret(x: f64) -> f64 { return x }\n"),
        ],
    );
    assert!(tip.contains("`pub`") && !tip.contains("`export`"), "{tip}");
}

// ---- [settle.name-union-shape]: a bare name for a union that is not a name union says why ----

const SHAPES: &str = "name Col\nname Src\nunion Same { a(x: Col), b(y: Col) }\nunion Two { a(x: Col, n: int), b(y: Src) }\npub builder T { s: [new Col], same: Same?, two: Two? }\npub language T {}\n";

#[test]
fn a_union_with_two_cases_of_one_kind_is_no_name_union() {
    let c = refuses(&format!("{SHAPES}pub let p = T().s(q).same(q)"), codes::NAME_CASE);
    assert!(describe(&c).contains("settle.name-union-shape"), "{}", describe(&c));
}

#[test]
fn a_union_with_a_two_field_case_is_no_name_union() {
    let c = refuses(&format!("{SHAPES}pub let p = T().s(q).two(q)"), codes::NAME_CASE);
    assert!(describe(&c).contains("settle.name-union-shape"), "{}", describe(&c));
}

#[test]
fn a_name_union_still_takes_a_bare_name() {
    accepts(
        "name Col\nname Src\nunion R { a(x: Col), b(y: Src) }\npub builder T { s: [new Col], r: R? }\npub language T {}\npub let p = T().s(q).r(q)",
    );
}

// ---- 1j3grZ: `.(...)` is an anonymous record's constructor too, so like `record_call` it must
// refuse the kit-opaque types: a hand-made `Rng`, `Site` or param record is A073 either way ----

#[test]
fn anon_record_rng_is_refused() {
    refuses("fn f() -> Rng { return .(state: 3) }", codes::KIT_OPAQUE);
}

#[test]
fn anon_record_site_is_refused() {
    refuses("fn f() -> Site { return .(id: 3) }", codes::KIT_OPAQUE);
}

#[test]
fn anon_record_param_is_refused() {
    // The name `ParamF64` is already refused where it is written ([param.type]); the reachable
    // place is `Param<f64>`, which resolves to the same core record.
    refuses("fn f() -> Param<f64> { return .(value: 3.0) }", codes::KIT_OPAQUE);
}

#[test]
fn anon_record_ordinary_record_still_works() {
    accepts("record P { x: int, y: int }\nfn f() -> P { return .(x: 1, y: 2) }");
}

#[test]
fn the_kit_opaque_types_given_by_the_kit_still_work() {
    // The core still hands out its own values: `next` takes an `inout Rng`, and a `Param<f64>`'s
    // `.value` reads.
    accepts("fn f(r: inout Rng) -> f64 { return next(&r) }");
    accepts("fn f(p: Param<f64>) -> f64 { return p.value }");
}
