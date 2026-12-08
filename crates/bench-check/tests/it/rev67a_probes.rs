//! Review probes for 460fb195 (typed Control `to:`/`label:`, leaf B7gMem): what must refuse and what
//! must still work.
use crate::common::*;
use bench_check::*;

const HEAD: &str = "use \"view\" { Node, Box, View, Value, Gesture, ControlKind, el, text, send, play }
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record Choose { row: int in 0...15 }
record Level { value: f64 in 0...1 = 0.5 }
record Pick { value: Mode }
enum Mode { fast, slow }
enum Shade { light, dark }
record Curve { pts: [vec2 max 4] }
record State { chosen: int, level: f64 }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  count: int = 2,
  mode: Mode = .fast,
  pos: vec2,
  hue: vec3,
  on: bool = false,
  surface: [Surface],
  curve: Curve,
  trace: [vec2 max 4],
  loose: [vec2],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(chosen: 0, level: 0.5) }
  fn step(st: inout State, p: Lens, choose: [Choose max 4], level: [Level max 4], pick: [Pick max 4]) {
    for c in choose { st.chosen = c.row }
  }
  fn text(st: State, p: Lens) -> String { return p.title }
}
fn modeName(m: Mode) -> String { return \"m\" }
fn shadeName(s: Shade) -> String { return \"s\" }
";

fn ui(body: &str) -> String {
    format!("{HEAD}pub ui Lens {{\n{body}\n}}\n")
}

fn row(expr: &str, ctl: &str) -> String {
    format!("{ctl}\n  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.button, .(on: {expr}), []) }}\n")
}

const GAP: &str = "  control gapc = .number(to: (p) => p.gap)\n";

/// An int expression is never an `f64` by itself: the refusal names the fix, `f64(<value>)`.
#[test]
fn int_expression_into_f64_target_names_f64() {
    refuses_with(
        &ui(&row("send(gapc, .(value: p.count))", GAP)),
        codes::MISMATCH,
        "f64(<value>)",
    );
    refuses_with(
        &ui(&row("send(gapc, .(value: st.chosen))", GAP)),
        codes::MISMATCH,
        "f64(<value>)",
    );
}

/// The fix it names works (a ranged target also wants `.clamped()`, A056's tip), and a literal needs none.
#[test]
fn int_into_f64_target_works() {
    accepts(&ui(&row("send(gapc, .(value: f64(st.chosen).clamped()))", GAP)));
    accepts(&ui(&row("send(gapc, .(value: 2))", GAP)));
    let free = "  control t = .number(to: (p) => p.surface[0].thickness)\n";
    accepts(&ui(&row("send(t, .(value: f64(st.chosen)))", free)));
    accepts(&ui(&row("send(t, .(value: 3))", free)));
}

/// A float into an int target is refused, naming `int(<value>)`.
#[test]
fn f64_into_int_target_names_int() {
    let n = "  control cnt = .number(to: (p) => p.count)\n";
    refuses_with(
        &ui(&row("send(cnt, .(value: st.level))", n)),
        codes::MISMATCH,
        "int(<value>)",
    );
}

/// `to: none` is the declared default, so it says what leaving `to:` out says: the Control plays the
/// Event input of its name.
#[test]
fn to_none_plays_the_input() {
    let c = "  control level = .number(to: none)\n";
    accepts(&ui(&format!(
        "{c}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.input, .(kind: .range, on: play(level, 0.5)), []) }}\n"
    )));
}

#[test]
fn to_none_on_a_name_that_is_no_input_is_refused() {
    refuses(&ui("  control zzz = .number(to: none)\n"), codes::CONTROL_NAME);
}

/// A choice's label function takes the target's enum, and an optional function field exists only in
/// the view package.
#[test]
fn label_of_another_enum_refused_typed_lambda_ok() {
    refuses(
        &ui("  control c = .choice(to: (p) => p.mode, label: shadeName)\n"),
        codes::MISMATCH,
    );
    accepts(&ui(
        "  control c = .choice(to: (p) => p.mode, label: (m: Mode) -> String => \"x\")\n",
    ));
    refuses(&ui("  control pick = .choice(label: shadeName)\n"), codes::MISMATCH);
    accepts(&ui("  control pick = .choice(label: modeName)\n"));
}

/// A wrong `label:` or `to:` function is refused with a tip that names the fix.
#[test]
fn function_type_mismatch_tip_names_the_fix() {
    let c = refuses(
        &ui("  control c = .choice(to: (p) => p.mode, label: shadeName)\n"),
        codes::MISMATCH,
    );
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::MISMATCH)
        .unwrap();
    assert!(
        d.diagnostic.tip.contains("function of Mode") && d.diagnostic.tip.contains("String"),
        "{}",
        describe(&c)
    );
}

/// A fn outside the `ui` block that names a to-Control is refused (A007), not given a Control that accepts any record.
#[test]
fn to_control_named_outside_its_ui_block_is_refused() {
    let src = format!(
        "{HEAD}fn outside() -> Node {{ return el(.button, .(on: send(gapc, .(value: 1.0))), []) }}\npub ui Lens {{\n{GAP}}}\n"
    );
    refuses(&src, codes::MISMATCH);
}

/// A Control's value that is not a direct `.<kind>(...)` call (an `if`, parentheses) is refused whole, so the place its
/// kind is made in (`case_place`) never reaches a case made by another part of the value (probed 2026-12-07: not
/// reachable as an accepted program).
#[test]
fn non_direct_control_value_is_refused() {
    let branches = ui("  control c = if true { .number(to: (p) => p.gap) } else { .number(to: (p) => p.count) }\n");
    assert!(!run(&branches).ok());
    let parens = ui("  control c = (.number(to: (p) => p.gap))\n");
    assert!(!run(&parens).ok());
    accepts(&ui(GAP));
}

#[test]
fn optional_function_fields_outside_the_view_package_are_a032() {
    refuses("record R { f: ((int) -> int)? = none }\n", codes::FN_VALUE);
    refuses("union U { a(f: ((int) -> int)? = none), b }\n", codes::FN_VALUE);
}

/// A kind refuses a target it does not play, naming the kind that fits, and the kind that fits is accepted.
#[test]
fn kind_target_fit() {
    refuses_with(
        &ui("  control t = .number(to: (p) => p.title)\n"),
        codes::CONTROL,
        ".text",
    );
    refuses_with(
        &ui("  control t = .number(to: (p) => p.on)\n"),
        codes::CONTROL,
        ".toggle",
    );
    refuses_with(
        &ui("  control t = .color(to: (p) => p.pos)\n"),
        codes::CONTROL,
        ".vector",
    );
    accepts(&ui(
        "  control a = .text(to: (p) => p.title)\n  control b = .toggle(to: (p) => p.on)\n  control c = .vector(to: (p) => p.pos)\n  control d = .vector(to: (p) => p.hue)\n  control e = .color(to: (p) => p.hue)\n  control f = .points(to: (p) => p.curve.pts)\n  control g = .number(to: (p) => p.surface[0].radius)\n",
    ));
}

/// A builder's own `[vec2 max n]` field keeps its `max` when read as a path's target, so `.points` plays it as it does a
/// record's; a list with no `max` is still refused.
#[test]
fn builder_list_keeps_its_max_for_points() {
    accepts(&ui("  control t = .points(to: (p) => p.trace)\n"));
    refuses_with(
        &ui("  control t = .points(to: (p) => p.loose)\n"),
        codes::CONTROL,
        "max",
    );
}

/// A to-Control of a ranged target is not an unranged one: a helper that sends any `f64` to it is refused.
#[test]
fn ranged_target_is_not_an_unranged_control() {
    let pre = "fn bump(c: Control<Value<f64>>) -> Gesture { return send(c, .(value: 9.0)) }\n";
    let src = format!(
        "{HEAD}{pre}\npub ui Lens {{\n{GAP}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.button, .(on: bump(gapc)), []) }}\n}}\n"
    );
    assert!(!run(&src).ok());
}
