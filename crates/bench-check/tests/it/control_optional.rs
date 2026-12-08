//! VIEWS.md `[control.auto]` (leaf vbO7WN, Ben's ruling 2026-12-07): a Control with `to:` may target an optional place,
//! `none` the Program's pick (auto) and a value the person's override. The kind is judged by the inner type; the record
//! is `Value<T?>`, so a plain value and `none` are both sent; `shows:` beside `to:` is allowed on an optional target
//! alone (the value the Program picked, shown while auto). What must still refuse is asserted beside what now works.
use crate::common::*;
use bench_check::*;

const HEAD: &str = "use \"view\" { Node, View, Value, Gesture, ControlKind, el, send, play, set }
enum Mode { fast, slow }
record Op { ratio: f64 in 0...24 = 1.0, fixed: f64 in 1...12000? = none }
record State { level: f64, chosen: int, mode: Mode, flag: bool }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  hz: f64 in 1...12000?,
  free: f64?,
  count: int in 1...8?,
  mode: Mode?,
  on: bool?,
  label: String?,
  pos: vec2?,
  tint: vec3?,
  op: [Op],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(level: 0.5, chosen: 0, mode: .fast, flag: false) }
  fn step(st: inout State, p: Lens) { }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

fn ui(body: &str) -> String {
    format!("{HEAD}pub ui Lens {{\n{body}\n}}\n")
}

fn row(expr: &str, ctl: &str) -> String {
    format!("{ctl}\n  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.button, .(on: {expr}), []) }}\n")
}

/// Each value kind plays the optional of the type it plays.
#[test]
fn each_value_kind_takes_an_optional_target() {
    accepts(&ui("  control hzc = .number(to: (p) => p.hz, step: 1.0)\n"));
    accepts(&ui("  control fc = .number(to: (p) => p.free)\n"));
    accepts(&ui("  control cc = .number(to: (p) => p.count)\n"));
    accepts(&ui("  control mc = .choice(to: (p) => p.mode)\n"));
    accepts(&ui("  control oc = .toggle(to: (p) => p.on)\n"));
    accepts(&ui("  control lc = .text(to: (p) => p.label)\n"));
    accepts(&ui("  control pc = .vector(to: (p) => p.pos)\n"));
    accepts(&ui("  control tc = .color(to: (p) => p.tint)\n"));
    accepts(&ui("  control xc = .number(to: (p) => p.op[0].fixed)\n"));
}

/// The inner type still decides: a kind that does not play it is A086, naming the kind that would.
#[test]
fn an_optional_of_another_type_is_still_refused() {
    refuses_with(
        &ui("  control lc = .number(to: (p) => p.label)\n"),
        codes::CONTROL,
        "`.text`",
    );
    refuses_with(
        &ui("  control mc = .toggle(to: (p) => p.mode)\n"),
        codes::CONTROL,
        "bool",
    );
    refuses_with(&ui("  control pc = .color(to: (p) => p.pos)\n"), codes::CONTROL, "vec3");
}

/// The record is `Value<T?>`: a plain value is sent as before, `none` turns auto on, and the range still holds.
#[test]
fn the_record_takes_a_value_or_none() {
    let hz = "  control hzc = .number(to: (p) => p.hz)\n";
    accepts(&ui(&row("send(hzc, .(value: 440.0))", hz)));
    accepts(&ui(&row("send(hzc, .(value: 440))", hz)));
    accepts(&ui(&row("send(hzc, .(value: none))", hz)));
    refuses(&ui(&row("send(hzc, .(value: 20000.0))", hz)), codes::LITERAL_RANGE);
    refuses(&ui(&row("send(hzc, .(value: \"x\"))", hz)), codes::MISMATCH);
}

/// `shows:` beside `to:` names the value the Program picked: allowed on an optional target, refused on a plain one.
#[test]
fn shows_beside_an_optional_target_is_the_automatic_value() {
    accepts(&ui(
        "  control fc = .number(to: (p) => p.free, shows: (st) => st.level)\n",
    ));
    accepts(&ui(
        "  control mc = .choice(to: (p) => p.mode, shows: (st) => st.mode)\n",
    ));
    refuses_with(
        &ui("  control gapc = .number(to: (p) => p.gap, shows: (st) => st.level)\n"),
        codes::CONTROL,
        "one source",
    );
    // the state's field is held to the target's inner type
    refuses_with(
        &ui("  control fc = .number(to: (p) => p.free, shows: (st) => st.flag)\n"),
        codes::CONTROL,
        "`shows:`",
    );
}

/// MODULES.md `[builder.optional]`: an optional field's step takes `none`, the literal an auto Control writes there; a
/// field that is not optional (a default is no `?`) still refuses it, and a value still goes in as the inner type.
#[test]
fn an_optional_fields_step_takes_none() {
    accepts(&format!(
        "{HEAD}pub let a = Lens().title(\"a\").hz(none).count(none).mode(none).pos(none).op(ratio: 2.0, fixed: none)\n"
    ));
    accepts(&format!(
        "{HEAD}pub let a = Lens().title(\"a\").hz(440.0).count(3).mode(.slow)\n"
    ));
    refuses(
        &format!("{HEAD}pub let a = Lens().title(\"a\").gap(none)\n"),
        codes::MISMATCH,
    );
    refuses(&format!("{HEAD}pub let a = Lens().title(none)\n"), codes::MISMATCH);
    refuses(
        &format!("{HEAD}pub let a = Lens().title(\"a\").hz(\"x\")\n"),
        codes::MISMATCH,
    );
}

/// A ranged optional place is an optional of its base, as a ranged place is its base's: a function that takes an
/// `f64?` or a `Path<f64?>` accepts `hz: f64 in 1...12000?` (the FM package's `fixed`); the other way, a plain `f64?`
/// into a ranged optional place, still refuses, as a plain `f64` into a ranged place does.
#[test]
fn a_ranged_optional_goes_where_its_plain_optional_is_wanted() {
    let head = |tail: &str| {
        format!(
            "{HEAD}fn hzOf(x: f64?) -> f64 {{ return x ?? 0.0 }}\nfn aim(t: Path<f64?>) -> Node {{ return el(.button, .(on: set(t, none)), []) }}\n{tail}"
        )
    };
    accepts(&head("fn a(p: Lens) -> f64 { return hzOf(p.hz) }\n"));
    accepts(&head("fn a(p: Lens) -> Node { return aim(p.hz) }\n"));
    refuses(
        &head("fn a(p: Lens) -> f64 { var r: f64 in 1...12000? = none\n r = p.free\n return 0.0 }\n"),
        codes::MISMATCH,
    );
}
