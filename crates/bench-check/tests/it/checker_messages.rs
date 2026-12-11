//! The words and fix-its of checker messages the actions, audio and GPU dogfood legs hit
//! (project/2026-12-07-actions-audio-gpu-dogfood-findings.md, section 4). Codes stay; each test
//! pins what a message now says, or the edit it offers.

use crate::common::*;
use bench_check::*;

/// A package with a language and an empty `ui` block's head, around `ui_body`.
fn ui_file(use_line: &str, ui_body: &str) -> String {
    format!(
        "{use_line}
record State {{ chosen: int }}
pub builder Lens {{ title: String, }}
pub language Lens {{
  fn init(p: Lens) -> State {{ return State(chosen: 0) }}
  fn step(st: inout State, p: Lens) {{ }}
  fn text(st: State, p: Lens) -> String {{ return p.title }}
}}
pub ui Lens {{
{ui_body}
}}
"
    )
}

fn findings<'a>(c: &'a Checked, code: &str) -> Vec<&'a wb_base::Diagnostic> {
    c.diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .filter(|d| d.code == code)
        .collect()
}

// ---- 1: an unknown `ui` entry word ----

#[test]
fn an_unknown_entry_word_still_gets_the_nearest_word() {
    let c = run(&ui_file(
        "use view { Node, View, el, text }",
        "  grip handle = .length(to: p.title)\n",
    ));
    let d = findings(&c, codes::UI_BLOCK)[0];
    assert!(d.tip.contains("Did you mean"), "{}", d.tip);
}

#[test]
fn a_misspelled_view_name_keeps_the_plain_import_tip() {
    let c = run(&ui_file("use view { Node, Nod }", ""));
    let hits = findings(&c, codes::USE_UNRESOLVED);
    assert!(!hits.is_empty(), "{}", describe(&c));
    assert!(!hits[0].tip.contains("drafted"), "{}", hits[0].tip);
}

// ---- 2: A026 on a field of a value whose type is unknown ----

#[test]
fn a_field_of_an_unknown_type_names_the_type_not_a_computed_property() {
    let c = refuses(
        "fn f(audio: Bogus, i: int) {\n  audio.samples[i] = 1.0\n}",
        codes::UNKNOWN_TYPE,
    );
    let hits = findings(&c, codes::NOT_ASSIGNABLE);
    // Either silent or accurate; the old wording was neither.
    for d in hits {
        assert!(!d.message.contains("computed property"), "{}", d.message);
        assert!(d.message.contains("`Bogus`"), "{}", d.message);
        assert!(d.message.contains("A002"), "{}", d.message);
    }
}

#[test]
fn a_computed_property_still_says_so() {
    refuses_with(
        "fn f(xs: [int]) {\n  xs.count = 1\n}",
        codes::NOT_ASSIGNABLE,
        "computed property",
    );
}

// ---- 3: A084 with no `view` package ----

#[test]
fn a_ui_block_without_view_offers_a_bare_use_and_inserts_it() {
    let source = format!(
        "bench 1\n{}",
        ui_file("", "  fn rows(st: State, p: Lens) -> Node { return text(\"x\") }")
    );
    let c = check_source(&source);
    let d = findings(&c, codes::UI_BLOCK)
        .into_iter()
        .find(|d| d.message.contains("`view` package"))
        .unwrap_or_else(|| panic!("{}", describe(&c)));
    assert!(d.tip.contains("use view"), "{}", d.tip);
    assert!(
        d.tip.starts_with("Write `use view` "),
        "a bare use comes first: {}",
        d.tip
    );
    assert_eq!(d.edits.len(), 1, "{}", describe(&c));
    let fixed = apply_edits(&source, &d.edits);
    assert!(fixed.starts_with("bench 1\nuse view\n"), "{fixed}");
    let again = check_source(&fixed);
    assert!(
        !findings(&again, codes::UI_BLOCK)
            .iter()
            .any(|d| d.message.contains("`view` package")),
        "{}",
        describe(&again)
    );
}

#[test]
fn the_use_goes_after_the_files_other_uses() {
    let source = format!(
        "bench 1\nuse units\n{}",
        ui_file("", "  fn rows(st: State, p: Lens) -> Node { return text(\"x\") }")
    );
    let c = check_source(&source);
    let d = findings(&c, codes::UI_BLOCK)
        .into_iter()
        .find(|d| d.message.contains("`view` package"))
        .unwrap_or_else(|| panic!("{}", describe(&c)));
    let fixed = apply_edits(&source, &d.edits);
    assert!(fixed.starts_with("bench 1\nuse units\nuse view\n"), "{fixed}");
}

// ---- 4: A009 offers the nearest in-range literal ----

#[test]
fn a_literal_above_its_range_is_clamped_to_the_top_by_an_edit() {
    let fixed = fixes("let lvl: f64 in 0...1 = 2.5", codes::LITERAL_RANGE, &[]);
    assert!(fixed.contains("= 1\n") || fixed.contains("= 1.0\n"), "{fixed}");
}

#[test]
fn a_literal_below_its_range_is_raised_to_the_bottom_by_an_edit() {
    let fixed = fixes("let m: int in 3...15 = 1", codes::LITERAL_RANGE, &[]);
    assert!(fixed.contains("= 3\n"), "{fixed}");
}

#[test]
fn a_negative_literal_gets_an_edit_too() {
    let fixed = fixes("let m: int in 0...15 = -4", codes::LITERAL_RANGE, &[]);
    assert!(fixed.contains("= 0\n"), "{fixed}");
}

// ---- 8: A002 `Int` ----

#[test]
fn a_capitalized_builtin_type_offers_the_lowercase_one() {
    let c = refuses("fn g(x: Int) -> int { return 1 }", codes::UNKNOWN_TYPE);
    let d = findings(&c, codes::UNKNOWN_TYPE)[0];
    assert!(d.tip.contains("`int`"), "{}", d.tip);
}

#[test]
fn a_capitalized_builtin_type_is_fixed_by_an_edit() {
    let fixed = fixes("fn g(x: Int) -> int { return 1 }", codes::UNKNOWN_TYPE, &[]);
    assert!(fixed.contains("x: int)"), "{fixed}");
}

#[test]
fn a_lowercase_string_offers_string() {
    let c = refuses("fn g(x: string) -> int { return 1 }", codes::UNKNOWN_TYPE);
    assert!(findings(&c, codes::UNKNOWN_TYPE)[0].tip.contains("`String`"));
}

#[test]
fn a_far_unknown_type_gets_the_plain_tip() {
    let c = refuses("fn g(x: Zzzzzz) -> int { return 1 }", codes::UNKNOWN_TYPE);
    assert!(findings(&c, codes::UNKNOWN_TYPE)[0].tip.contains("Declare it"));
}

// ---- 15: A002 then A001 for a type a used package exports ----

const KIT: &str = "use view { Node }\nfn g(e: Extent) -> int { return 1 }";

#[test]
fn an_unimported_type_a_used_package_exports_says_so_and_offers_the_import() {
    let c = refuses(KIT, codes::UNKNOWN_TYPE);
    let d = findings(&c, codes::UNKNOWN_TYPE)[0];
    // tgRyi4 (2026-12-08): the tip names the type and the use's braces it goes in, not only the qualifier.
    assert!(d.tip.contains("`Extent` is exported by `view`"), "{}", d.tip);
    assert!(d.tip.contains("add it to `use view { ... }`"), "{}", d.tip);
    assert!(!d.edits.is_empty(), "{}", describe(&c));
}

#[test]
fn the_type_import_edit_makes_the_file_check() {
    let fixed = fixes(KIT, codes::UNKNOWN_TYPE, &[]);
    assert!(fixed.contains("use view { Node, Extent }"), "{fixed}");
}

// ---- 13: a `Path<T>` parameter passed on to a function typed `Path<T>` ([path.each]) ----

const PATH_HEAD: &str = "use view { Gesture, bind, set }
pub builder Lens { gap: f64 in 0...5 = 1.0, count: int = 2, }
";

#[test]
fn a_path_parameter_goes_to_bind() {
    accepts(&format!(
        "{PATH_HEAD}fn tie(target: Path<f64>) -> Gesture {{ return bind(target) }}\nfn f(p: Lens) -> Gesture {{ return tie(p.gap) }}"
    ));
}

#[test]
fn a_path_local_goes_to_set_with_its_value_type() {
    accepts(&format!(
        "{PATH_HEAD}fn f(p: Lens) -> Gesture {{\n  let t: Path<f64> = p.gap\n  return set(t, 2.0)\n}}"
    ));
}

#[test]
fn a_path_parameter_still_checks_its_value_type() {
    refuses(
        &format!("{PATH_HEAD}fn tie(target: Path<int>) -> Gesture {{ return set(target, \"x\") }}"),
        codes::MISMATCH,
    );
}

#[test]
fn a_computed_value_is_still_no_path() {
    refuses(
        &format!("{PATH_HEAD}fn f(p: Lens) -> Gesture {{ return bind(p.gap + 1.0) }}"),
        codes::PATH_PLACE,
    );
}

// ---- 10: A034 for a lambda bound to a `let`, and no fallout after it ----

const SURFACE_HEAD: &str = "use view { Node, View, el, surface }\n\
record State { n: int }\n\
pub builder Pic { gain: Param<f64> }\n\
pub language Pic { fn init(p: Pic) -> State { return State(n: 0) } }\n\
pub ui Pic {\n";

fn pic(body: &str) -> String {
    format!(
        "{SURFACE_HEAD}  fn pic(st: State, p: Pic, v: View) -> Node {{\n{body}\n    return el(.svg, .(), [surface(shade, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])\n  }}\n}}\n"
    )
}

#[test]
fn a_let_bound_lambda_where_a_surface_is_in_scope_gets_the_gpu_type_as_a_tip() {
    let c = refuses(
        &pic("    let shade = (pt) => vec4f(pt.x, pt.y, 0.0, 1.0)"),
        codes::NEEDS_TYPE,
    );
    let d = findings(&c, codes::NEEDS_TYPE)[0];
    assert!(d.tip.contains("let <f>: gpu (vec2f) -> vec4f"), "{}", d.tip);
}

#[test]
fn a_lambda_outside_a_view_keeps_the_plain_tip() {
    let c = refuses("fn f() -> int {\n  let g = (a) => a\n  return 1\n}", codes::NEEDS_TYPE);
    assert!(!findings(&c, codes::NEEDS_TYPE)[0].tip.contains("gpu"));
}

#[test]
fn nothing_follows_the_unknown_parameter_of_a_let_bound_lambda() {
    let c = run(&pic(
        "    let g = f32(1.0)\n    let c = vec2f(0.5, 0.5)\n    let shade = (pt) => {\n      let a = vec2f(pt * g)\n      let q = floor(pt * 4.0)\n      let d = length(pt - c)\n      return vec4f(q.x, a.y, d, 1.0)\n    }",
    ));
    let others: Vec<_> = c
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.as_str())
        .filter(|code| *code != codes::NEEDS_TYPE)
        .collect();
    assert!(others.is_empty(), "{others:?}\n{}", describe(&c));
}

// ---- The photo rerun findings (project/2026-12-11-photo-rerun-findings.md): A037 on a case
// pattern names the fields the case declares ----

const DECODED: &str = "union Decoded { done(request: String, picture: String) }\n";

#[test]
fn a_case_pattern_refusal_lists_the_fields_the_case_declares() {
    let c = refuses(
        &format!("{DECODED}fn f(d: Decoded) -> String {{\n  return match d {{\n    .done(req) => \"x\"\n  }}\n}}"),
        codes::BAD_PATTERN,
    );
    let hits = findings(&c, codes::BAD_PATTERN);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert_eq!(hits[0].message, "The case `.done` has no field `req`.");
    assert_eq!(
        hits[0].tip, "A case binds by its declared field names: `.done(request, picture)`.",
        "{}",
        hits[0].tip
    );
}

#[test]
fn a_one_field_case_binds_under_any_name() {
    // [case.one-field-binder]: a one-field case binds its field under any name, so the tip must
    // not tell a one-field case's author that it binds by declared field names.
    accepts(
        "union Shot { meta(tag: String) }\nfn f(s: Shot) -> String {\n  return match s {\n    .meta(t) => t\n  }\n}",
    );
}

#[test]
fn a_one_field_case_refusal_keeps_no_tip() {
    // A037 on a one-field case (two binders where the case takes one) keeps no tip: the case
    // takes one binder, and naming its fields would say the wrong thing there.
    let c = refuses(
        "union Shot { meta(tag: String) }\nfn f(s: Shot) -> String {\n  return match s {\n    .meta(a, b) => \"x\"\n  }\n}",
        codes::BAD_PATTERN,
    );
    let hits = findings(&c, codes::BAD_PATTERN);
    assert_eq!(hits.len(), 2, "{}", describe(&c));
    for d in hits {
        assert!(d.message.contains("has no field"), "{}", d.message);
        assert_eq!(d.tip, "", "{}", d.tip);
    }
}

#[test]
fn another_a037_shape_keeps_no_tip() {
    // A field bound twice and an unknown case keep their empty tips.
    let c = refuses(
        &format!(
            "{DECODED}fn f(d: Decoded) -> String {{\n  return match d {{\n    .done(request, request) => \"x\"\n  }}\n}}"
        ),
        codes::BAD_PATTERN,
    );
    let hits = findings(&c, codes::BAD_PATTERN);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert_eq!(hits[0].message, "The field `request` is bound twice.");
    assert_eq!(hits[0].tip, "", "{}", hits[0].tip);

    let c = refuses(
        &format!(
            "{DECODED}fn f(d: Decoded) -> String {{\n  return match d {{\n    .nope(a) => \"x\"\n    .done(request, picture) => \"y\"\n  }}\n}}"
        ),
        codes::BAD_PATTERN,
    );
    let hits = findings(&c, codes::BAD_PATTERN);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert_eq!(hits[0].message, "`Decoded` has no case `.nope`.");
    assert_eq!(hits[0].tip, "", "{}", hits[0].tip);
}
