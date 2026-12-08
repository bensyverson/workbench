//! Words of checker findings the guide trial's model legs tripped on
//! (project/2026-12-08-guide-trial-arm-a-findings.md, "Checker and CLI findings"; leaves dz3PRr,
//! fVLRCw, tgRyi4, BgHUyb). Codes stay; each test pins what the message now says and what must still work.

use crate::common::*;
use bench_check::*;

fn findings<'a>(c: &'a Checked, code: &str) -> Vec<&'a wb_base::Diagnostic> {
    c.diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .filter(|d| d.code == code)
        .collect()
}

const KIT: &str = "use view { Node, View, el, text, send, play }
record State { n: int }
record Tap { on: bool }
union Cmd { go(n: int), stop }
pub builder Lens { title: String, }
";

fn lens(step_inputs: &str, ui_body: &str) -> String {
    format!(
        "{KIT}pub language Lens {{
  fn init(p: Lens) -> State {{ return State(n: 0) }}
  fn step(st: inout State, p: Lens{step_inputs}) {{ }}
  fn text(st: State, p: Lens) -> String {{ return p.title }}
}}
pub ui Lens {{
{ui_body}
  fn rows(st: State, p: Lens, v: View) -> Node {{ return text(\"x\") }}
}}
"
    )
}

// ---- dz3PRr: a union Event input blames its type, not its name ----

#[test]
fn a_record_control_over_a_union_input_blames_the_type() {
    let c = refuses(
        &lens(", cmd: [Cmd max 4]", "  control cmd = .record()"),
        codes::CONTROL_NAME,
    );
    let d = findings(&c, codes::CONTROL_NAME)[0];
    assert!(d.message.contains("`Cmd`"), "{}", d.message);
    assert!(d.message.contains("record"), "{}", d.message);
    assert!(!d.tip.contains("No name of this kind"), "{}", d.tip);
    assert!(d.tip.contains("record"), "{}", d.tip);
}

#[test]
fn a_control_over_a_record_input_and_a_wrong_name_behave_as_before() {
    accepts(&lens(", tap: [Tap max 4]", "  control tap = .record()"));
    let c = refuses(
        &lens(", tap: [Tap max 4]", "  control zzz = .record()"),
        codes::CONTROL_NAME,
    );
    let d = findings(&c, codes::CONTROL_NAME)[0];
    assert!(d.message.contains("plays no Event input"), "{}", d.message);
}

// ---- BgHUyb: a package file that failed to parse leaves no builder-step findings behind it ----

const PKG: &str = "pub builder Pendulum { arm: f64, bob: f64 }
pub language Pendulum {}
";

const PROGRAM: &str = "bench 1
use \"pend.bench\" { Pendulum }
pub let p = Pendulum()
  .arm(1.0)
  .bob(2.0)
";

fn codes_of(c: &Checked) -> Vec<&str> {
    c.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect()
}

#[test]
fn a_package_that_did_not_parse_does_not_make_its_steps_undeclared() {
    // The builder is declared; a later line of the package is the one that fails to parse.
    let broken = format!("bench 1\n{PKG}fn f() -> int {{ return }}\nlet = = 3\n");
    let c = check(
        "main.bench",
        PROGRAM,
        &MemorySources::new().with_file("pend.bench", &broken),
    );
    assert!(
        c.diagnostics.iter().any(|d| d.diagnostic.code.starts_with('E')),
        "{}",
        describe(&c)
    );
    assert!(
        !codes_of(&c).contains(&codes::BUILDER_STEP),
        "a step of a package that did not parse is not called undeclared:\n{}",
        describe(&c)
    );
}

#[test]
fn a_package_that_parsed_still_has_its_steps_checked() {
    let good = format!("bench 1\n{PKG}");
    let files = MemorySources::new().with_file("pend.bench", &good);
    let c = check("main.bench", PROGRAM, &files);
    assert!(c.ok(), "{}", describe(&c));
    let bad = PROGRAM.replace(".bob(2.0)", ".bobb(2.0)");
    let c = check("main.bench", &bad, &files);
    assert!(codes_of(&c).contains(&codes::BUILDER_STEP), "{}", describe(&c));
}

// ---- tgRyi4: A002 for a type a used package exports ----

#[test]
fn a_type_the_used_package_exports_says_to_add_it_to_that_use() {
    let source = "use view { Node, el }\nfn f(c: Color) -> int { return 1 }";
    let c = refuses(source, codes::UNKNOWN_TYPE);
    let d = findings(&c, codes::UNKNOWN_TYPE)[0];
    assert!(d.tip.contains("`Color` is exported by `view`"), "{}", d.tip);
    assert!(d.tip.contains("use view { ... }"), "{}", d.tip);
    // The offered edit puts it in that use's braces, and the fixed file checks.
    assert_eq!(d.edits.len(), 1, "{}", describe(&c));
    let fixed = apply_edits(&format!("bench 1\n{source}"), &d.edits);
    assert!(fixed.contains("use view { Node, el, Color }"), "{fixed}");
    accepts(&fixed.replacen("bench 1\n", "", 1));
}

#[test]
fn an_unbraced_use_tip_names_the_path_written_in_the_use() {
    let files = MemorySources::new().with_file("lib/pend.bench", "bench 1\npub record Color { r: int }\n");
    let c = check(
        "main.bench",
        "bench 1\nuse \"lib/pend.bench\"\nfn f(c: Color) -> int { return 1 }\n",
        &files,
    );
    let d = findings(&c, codes::UNKNOWN_TYPE)[0];
    assert!(d.tip.contains("use \"lib/pend.bench\" { Color }"), "{}", d.tip);
}

#[test]
fn a_type_no_used_package_exports_keeps_the_plain_tip() {
    let c = refuses(
        "use view { Node, el }\nfn f(c: Bogus) -> int { return 1 }",
        codes::UNKNOWN_TYPE,
    );
    let d = findings(&c, codes::UNKNOWN_TYPE)[0];
    assert!(!d.tip.contains("exported by"), "{}", d.tip);
    assert!(d.edits.is_empty());
    accepts("use view { Node, Color, el }\nfn f(c: Color) -> int { return 1 }");
}

// ---- fVLRCw: one A034 at the untyped local, not one per leading-dot case ----

const INK: &str = "enum Shade { accent, ink }
union Ink { of(s: Shade), plain }
";

#[test]
fn an_if_of_leading_dot_cases_in_an_untyped_let_is_one_finding_at_the_let() {
    let c = refuses(
        &format!(
            "{INK}fn f(flag: bool) -> int {{\n  let ink = if flag {{ .of(s: .accent) }} else {{ .of(s: .ink) }}\n  return 1\n}}"
        ),
        codes::NEEDS_TYPE,
    );
    let hits = findings(&c, codes::NEEDS_TYPE);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert!(hits[0].message.contains("`ink`"), "{}", hits[0].message);
    assert!(hits[0].tip.contains("let ink: <Type>"), "{}", hits[0].tip);
}

#[test]
fn a_typed_let_of_leading_dot_cases_and_a_single_dot_keep_their_findings() {
    accepts(&format!(
        "{INK}fn f(flag: bool) -> int {{\n  let ink: Ink = if flag {{ .of(s: .accent) }} else {{ .of(s: .ink) }}\n  return 1\n}}"
    ));
    let c = refuses(
        &format!("{INK}fn f() -> int {{\n  let a = .plain\n  return 1\n}}"),
        codes::NEEDS_TYPE,
    );
    assert_eq!(findings(&c, codes::NEEDS_TYPE).len(), 1, "{}", describe(&c));
}

#[test]
fn a_call_holding_a_leading_dot_case_is_not_called_one() {
    let c = refuses(
        &format!("{INK}fn f() -> int {{\n  let a = nope(.plain)\n  return 1\n}}"),
        codes::NEEDS_TYPE,
    );
    let hits = findings(&c, codes::NEEDS_TYPE);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert!(
        hits[0].message.contains("its value holds 1 leading-dot case"),
        "{}",
        hits[0].message
    );
    assert!(
        !hits[0].message.contains("is a leading-dot case"),
        "{}",
        hits[0].message
    );
}

#[test]
fn a_tuple_pattern_gets_a_tip_that_fits_it() {
    let c = refuses(
        &format!("{INK}fn f() -> int {{\n  let (a, b) = (.plain, .plain)\n  return 1\n}}"),
        codes::NEEDS_TYPE,
    );
    let hits = findings(&c, codes::NEEDS_TYPE);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert!(
        hits[0].message.contains("its value holds 2 leading-dot cases"),
        "{}",
        hits[0].message
    );
    assert!(!hits[0].tip.contains("<name>"), "{}", hits[0].tip);
    assert!(!hits[0].message.contains("<name>"), "{}", hits[0].message);
}

// ---- A056 and A057 on a computed value (project/2026-12-08-guide-trial-ab-findings.md, gap 10; leaf Fe0yqy) ----
// A leg computes a value and passes it to a ranged place (A056), moves `.clamped()` onto its `let` (A057), and neither
// tip named the fix: a `let` typed with the range, its value clamped.

const PUT: &str = "fn put(r: f64 in 0...1) {}\n";

#[test]
fn a_plain_number_into_a_ranged_place_names_the_typed_let() {
    let c = refuses(
        &format!("{PUT}fn f(i: int) {{\n  let a = 1.0 - f64(i) / 8.0\n  put(a)\n}}"),
        codes::RANGE_PLACE,
    );
    let hits = findings(&c, codes::RANGE_PLACE);
    assert_eq!(hits.len(), 1, "{}", describe(&c));
    assert!(
        hits[0].tip.contains("let <x>: f64 in 0...1 = (<value>).clamped()"),
        "{}",
        hits[0].tip
    );
}

#[test]
fn clamped_where_there_is_no_range_names_the_typed_let() {
    let c = refuses(
        &format!("{PUT}fn f(i: int) {{\n  let a = (1.0 - f64(i) / 8.0).clamped()\n  put(a)\n}}"),
        codes::CLAMPED_PLACE,
    );
    let hits = findings(&c, codes::CLAMPED_PLACE);
    assert!(!hits.is_empty(), "{}", describe(&c));
    assert!(
        hits[0]
            .tip
            .contains("let <x>: f64 in <lo>...<hi> = (<value>).clamped()"),
        "{}",
        hits[0].tip
    );
}

#[test]
fn the_typed_let_the_tips_name_checks() {
    accepts(&format!(
        "{PUT}fn f(i: int) {{\n  let a: f64 in 0...1 = (1.0 - f64(i) / 8.0).clamped()\n  put(a)\n}}"
    ));
}

// ---- tGdPim: a one-field case made outside a builder step says why it keeps its label ----

#[test]
fn an_unlabeled_one_field_case_outside_a_step_cites_the_construct_rule() {
    let c = refuses(
        "union Len { px(n: int), auto }\nfn f() -> Len { return .px(36) }",
        codes::LABEL,
    );
    let d = findings(&c, codes::LABEL)[0];
    assert_eq!(
        d.message, "The case `px` takes the field `n` with its label.",
        "{}",
        d.message
    );
    assert_eq!(
        d.tip,
        "Outside a builder step a one-field case keeps its label ([settle.construct]; [arg.one-field] is for steps): write `.px(n: <value>)`.",
        "{}",
        d.tip
    );
}

#[test]
fn an_unlabeled_one_field_record_outside_a_step_cites_the_construct_rule() {
    let c = refuses("record P { x: int }\nfn f() -> P { return P(1) }", codes::LABEL);
    let d = findings(&c, codes::LABEL)[0];
    assert!(d.tip.contains("[settle.construct]"), "{}", d.tip);
    assert!(d.tip.contains("`P(x: <value>)`"), "{}", d.tip);
}

#[test]
fn a_labeled_one_field_case_and_a_two_field_tip_still_behave() {
    accepts("union Len { px(n: int), auto }\nfn f() -> Len { return .px(n: 36) }");
    let c = refuses(
        "record P { x: int, y: int }\nfn f() -> P { return P(1, 2) }",
        codes::LABEL,
    );
    assert_eq!(findings(&c, codes::LABEL)[0].tip, "Write `x: <value>`.");
}

// ---- 9paduC: a list field of cases called as a step spells the case step ----

const CASES: &str = "name Col
union Step { add(by: Col), sortBy(by: Col, descending: bool = false), drop }
pub builder T { step: [Step], title: String }
pub language T {}
";

fn step_tip(call: &str) -> String {
    let c = refuses(
        &format!("{CASES}pub let p = T().title(\"t\"){call}"),
        codes::BUILDER_STEP,
    );
    findings(&c, codes::BUILDER_STEP)[0].tip.clone()
}

#[test]
fn a_case_list_field_called_with_a_fieldless_case_spells_the_step() {
    assert_eq!(
        step_tip(".step(.drop)"),
        "Call the case as the step: `T().drop()`. The cases: add, sortBy, drop."
    );
}

#[test]
fn a_case_list_field_called_with_a_one_field_case_spells_the_step_bare() {
    assert_eq!(
        step_tip(".step(.add)"),
        "Call the case as the step: `T().add(<value>)`. The cases: add, sortBy, drop."
    );
}

#[test]
fn a_case_list_field_called_with_a_many_field_case_spells_its_keys() {
    assert_eq!(
        step_tip(".step(.sortBy)"),
        "Call the case as the step: `T().sortBy(by: <value>, descending: <value>)`. The cases: add, sortBy, drop."
    );
}

#[test]
fn a_case_list_field_called_without_a_case_keeps_the_plain_tip() {
    assert_eq!(step_tip(".step(a)"), "Call one of its cases: add, sortBy, drop.");
}
