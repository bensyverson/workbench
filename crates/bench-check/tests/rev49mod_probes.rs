//! Red probes from the independent review of commit 8a18b9ad (rev49-mod). Each fails today and
//! is ignored until its finding is fixed; the fix removes the `ignore`.

mod common;

use bench_check::*;
use common::*;

fn manifest(entry: &str, packages: &[(&str, &[(&str, &str)])]) -> Checked {
    let mut m = MemorySources::new();
    for (name, list) in packages {
        let list: Vec<(&str, String)> = list.iter().map(|(p, t)| (*p, format!("bench 1\n{t}\n"))).collect();
        let refs: Vec<(&str, &str)> = list.iter().map(|(p, t)| (*p, t.as_str())).collect();
        m = m.with_package_files(name, &refs);
    }
    check("main.bench", &format!("bench 1\n{entry}\n"), &m)
}

// ---- [range.into]: a `var` typed with a range, a field and a list item are ranged places, so a
// plain or out-of-range number written by `=` or `+=` needs `.clamped()` or a conversion. Today
// assignment never reaches the range check at all, and `.clamped()` is refused there (A057).

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_assign_out_of_range_literal_to_ranged_var() {
    refuses("fn f() { var x: f64 in 0...1 = 0.5\nx = 2.0 }", codes::LITERAL_RANGE);
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_assign_plain_f64_to_ranged_var() {
    refuses("fn f(x: f64) { var y: f64 in 0...1 = 0.5\ny = x }", codes::RANGE_PLACE);
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_compound_assign_to_ranged_var() {
    refuses("fn f() { var y: f64 in 0...1 = 0.5\ny += 1.0 }", codes::RANGE_PLACE);
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_assign_int_out_of_range_to_ranged_var() {
    refuses("fn f() { var y: int in 0...9 = 1\ny = 99 }", codes::LITERAL_RANGE);
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_assign_out_of_range_to_ranged_field() {
    refuses(
        "record R { a: f64 in 0...1 }\nfn f(r: R) -> R { var q = r\nq.a = 7.0\nreturn q }",
        codes::LITERAL_RANGE,
    );
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_assign_out_of_range_to_ranged_list_item() {
    refuses(
        "fn f() { var y: [f64 in 0...1] = [0.5]\ny[0] = 2.0 }",
        codes::LITERAL_RANGE,
    );
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_clamped_is_accepted_in_an_assignment() {
    // The only legal way to store a computed number is refused with A057 ("no place with a range").
    accepts("fn f(x: f64) { var y: f64 in 0...1 = 0.5\ny = x.clamped() }");
}

// ---- [builder.new]: `new <Name>` declares a name of a name kind; `int`, `f64` and a builder are
// not name kinds, and the field is accepted (an unknown name is refused, A002).

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_new_of_a_builtin_type_is_refused() {
    let c = run("builder B { b: [new int] }");
    assert!(!c.ok(), "`[new int]` was accepted");
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_new_of_a_builder_is_refused() {
    let c = run("builder A { x: int }\nbuilder B { b: [new A] }");
    assert!(!c.ok(), "`[new A]` with A a builder was accepted");
}

// ---- [settle.builder-names]: step names must all differ, refused at the declaration. The
// coverage test counts the rule as tested with only the `name` field case.

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_step_function_named_like_a_field_is_refused() {
    let c = run("builder B { a: int }\nfn a(b: B) -> B { return b }");
    assert!(!c.ok(), "a step function `a` beside the field `a` was accepted");
}

// ---- [decide.package-exports]: a manifest that lists no file is a package with nothing in it;
// `use "geo" { nothing }` is silent today (load_manifest returns None without a diagnostic).

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_empty_manifest_is_refused() {
    let c = manifest("use \"geo\" { nothing }\nfn f() {}", &[("geo", &[])]);
    assert!(
        !c.ok(),
        "a use of a package with an empty manifest was accepted silently"
    );
}

// ---- [pkg.export]: the tip for a name `use`d from a package says `pub` shares it, which is the
// opposite of the rule (`pub` stays inside the package).

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_qualified_package_name_tip_says_export() {
    let c = manifest(
        "use \"geo\"\nfn f() -> f64 { return geo.half(1.0) }",
        &[(
            "geo",
            &[
                ("geo.bench", "export fn dist() -> f64 { return 1.0 }"),
                ("util.bench", "pub fn half(x: f64) -> f64 { return x / 2.0 }"),
            ],
        )],
    );
    assert!(!c.ok());
    let tip = &c.diagnostics[0].diagnostic.tip;
    assert!(
        tip.contains("export") && !tip.contains("exported with `pub`"),
        "tip: {tip}"
    );
}

// ---- [settle.range-bounds]: bounds of an `int` range are `int` values (`int` is 32 bits); a
// bound past that is accepted, as is one no `int` literal could be written for.

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_int_range_bound_beyond_int_is_refused() {
    refuses("type T = int in 0...99999999999999999999", codes::RANGE_BOUNDS);
}
