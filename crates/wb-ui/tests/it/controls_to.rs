//! `[control.to]`: a Control with `to:` is read with its target (the address of its path in the
//! Program) and its record from the target's type, over a lens that is not a founding example.

use bench_check::{Checked, check_source};
use bench_eval::{Budget, Program};
use wb_ui::controls::{Control, Field, FieldTy, Kind, Record};
use wb_ui::render_check::program_controls;

const SOURCE: &str = "bench 1
use view { Node, View, el, text }
record Level { value: f64 in 0...1 = 0.5 }
record St { n: int }
enum Shape { disc, ring }
pub builder Lens { title: String, gap: f64 in 0...5 = 1.0, count: int in 0...16 = 3, shape: Shape = .disc }
pub language Lens {
  fn init(p: Lens) -> St { return St(n: 0) }
  fn step(st: inout St, p: Lens, level: [Level max 4]) {}
  fn text(st: St, p: Lens) -> String { return p.title }
}
pub ui Lens {
  /// Level
  control level = .number()
  /// Gap
  control gapc = .number(to: (p) => p.gap, step: 0.25)
  /// Count
  control cnt = .number(to: (p) => p.count)
  /// Shape
  control shape = .choice(to: (p) => p.shape)
  fn rows(st: St, p: Lens, v: View) -> Node { return text(p.title) }
}
pub let a = Lens().title(\"s\").gap(1.5).count(3)
";

fn checked() -> Checked {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn controls(c: &Checked) -> Vec<Control> {
    let mut p = Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let root = p.ui_items()[0].root;
    program_controls(c, &mut p, root).expect("every Control reads")
}

fn get<'a>(cs: &'a [Control], n: &str) -> &'a Control {
    cs.iter().find(|c| c.name == n).unwrap_or_else(|| panic!("no {n}"))
}

fn value(v: f64) -> Record {
    let mut r = Record::new();
    r.set("value", Field::Num(v));
    r
}

/// A `label:` function that traps never drops its Control: it is read, each option falls back to its member as words,
/// and the traps ride on the Control for a host to report.
#[test]
fn a_trapping_label_function_keeps_the_control_with_readable_options() {
    let src = SOURCE
        .replace(
            "control shape = .choice(to: (p) => p.shape)",
            "control shape = .choice(to: (p) => p.shape, label: shapeName)",
        )
        .replace(
            "pub builder Lens",
            "fn shapeName(s: Shape) -> String {\n  let xs: [int] = []\n  return \"{xs[0]}\"\n}\npub builder Lens",
        );
    let c = check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let cs = controls(&c);
    let shape = get(&cs, "shape");
    assert_eq!(shape.label_traps.len(), 2, "{:?}", shape.label_traps);
    assert_eq!(shape.option_text("disc"), "Disc");
    assert_eq!(shape.option_text("ring"), "Ring");
}

#[test]
fn a_control_with_to_reads_its_target_as_the_programs_address() {
    let c = checked();
    let cs = controls(&c);
    assert_eq!(get(&cs, "gapc").to.as_deref(), Some("a.gap"));
    assert_eq!(get(&cs, "cnt").to.as_deref(), Some("a.count"));
    assert_eq!(get(&cs, "shape").to.as_deref(), Some("a.shape"));
    assert_eq!(
        get(&cs, "level").to,
        None,
        "a Control with an Event input has no target"
    );
}

#[test]
fn a_control_with_to_plays_no_input_and_takes_its_kind_and_label() {
    let c = checked();
    let cs = controls(&c);
    let gap = get(&cs, "gapc");
    assert!(!gap.input, "a Control with only a `to` plays a target");
    assert!(get(&cs, "level").input);
    assert_eq!(gap.label, "Gap");
    assert!(
        matches!(gap.kind, Kind::Number { step: Some(s), .. } if s == 0.25),
        "{:?}",
        gap.kind
    );
    assert!(matches!(get(&cs, "shape").kind, Kind::Choice { .. }));
}

#[test]
fn a_control_with_to_takes_its_record_and_range_from_the_targets_type() {
    let c = checked();
    let cs = controls(&c);
    let gap = get(&cs, "gapc");
    let field = gap.schema.field("value").expect("a `value`");
    assert_eq!(gap.schema.fields.len(), 1);
    assert!(
        matches!(field.ty, FieldTy::F64 { lo, hi } if lo == 0.0 && hi == 5.0),
        "{:?}",
        field.ty
    );
    assert!(gap.judge(&value(2.5)).is_ok());
    assert_eq!(gap.judge(&value(9.0)).unwrap_err().code, "N012", "never clamped");
    let cnt = get(&cs, "cnt");
    assert!(matches!(cnt.schema.field("value").unwrap().ty, FieldTy::Int { lo, hi } if lo == 0.0 && hi == 16.0));
    assert!(
        matches!(&get(&cs, "shape").schema.field("value").unwrap().ty, FieldTy::Member(m) if m == &["disc", "ring"]),
    );
}

#[test]
fn a_control_with_to_writes_the_record_value_to_its_target() {
    let c = checked();
    let cs = controls(&c);
    let gap = get(&cs, "gapc");
    assert_eq!(gap.target_of(&value(2.0)), Some("a.gap"));
}
