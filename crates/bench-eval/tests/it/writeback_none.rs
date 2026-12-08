//! Write-back of an optional place (VIEWS.md `[control.auto]`, leaf vbO7WN): `none` is written over a literal, a value
//! over `none`, and both into a record field its step left out. What must still refuse: `none` into a plain place, and a
//! value outside the inner type's range. What is written must still check.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};
use bench_rt::value::Val;

const HEAD: &str = "name Op
record State { n: int }
enum Shape { disc, ring }
record Osc { ratio: f64 in 0...24 = 1.0, fixed: f64 in 1...12000? = none }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  hz: f64 in 1...12000?,
  count: int in 1...8?,
  shape: Shape?,
  pos: vec2?,
  on: bool?,
  label: String?,
  osc: [Osc],
  ops: [Op: Osc max 4],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

fn build(program: &str) -> (String, Checked) {
    let text = format!("bench 1\n{HEAD}{program}");
    let c: Checked = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
    (text, c)
}

fn write(program: &str, address: &str, value: Literal) -> Result<String, WriteRefusal> {
    let (text, c) = build(program);
    let mut p = Program::build(&c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let t = text.clone();
    let w = p.write_back(address, value, &|f: FileId| (f == FileId(0)).then(|| t.clone()))?;
    let mut out = text.clone();
    out.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
    let again = check_source(&out);
    assert!(
        again.ok(),
        "what was written must still check: {:?}\n{out}",
        again.diagnostics
    );
    Ok(out)
}

fn has(out: &str, text: &str) {
    assert!(out.contains(text), "expected `{text}` in\n{out}");
}

const SET: &str = "pub let a = Lens().title(\"a\").hz(440.0).count(3).shape(.ring).pos(vec2(1.0, 2.0)).on(true).label(\"x\").osc(ratio: 2.0, fixed: 440.0)\n";
const AUTO: &str = "pub let a = Lens().title(\"a\").hz(none).count(none).shape(none).pos(none).on(none).label(none).osc(ratio: 2.0, fixed: none)\n";
const LEFT_OUT: &str = "pub let a = Lens().title(\"a\").hz(none).osc(ratio: 2.0)\n";

#[test]
fn none_is_written_over_a_literal() {
    has(&write(SET, "a.hz", Literal::None).unwrap(), ".hz(none)");
    has(&write(SET, "a.count", Literal::None).unwrap(), ".count(none)");
    has(&write(SET, "a.shape", Literal::None).unwrap(), ".shape(none)");
    has(&write(SET, "a.pos", Literal::None).unwrap(), ".pos(none)");
    has(&write(SET, "a.on", Literal::None).unwrap(), ".on(none)");
    has(&write(SET, "a.label", Literal::None).unwrap(), ".label(none)");
    has(&write(SET, "a.osc[0].fixed", Literal::None).unwrap(), "fixed: none)");
}

#[test]
fn a_value_is_written_over_none_as_the_inner_type_spells_it() {
    has(&write(AUTO, "a.hz", Literal::F64(220.0)).unwrap(), ".hz(220.0)");
    has(&write(AUTO, "a.hz", Literal::Int(220)).unwrap(), ".hz(220.0)");
    has(&write(AUTO, "a.count", Literal::Int(5)).unwrap(), ".count(5)");
    has(
        &write(AUTO, "a.shape", Literal::Member("disc".into())).unwrap(),
        ".shape(.disc)",
    );
    has(
        &write(AUTO, "a.pos", Literal::Vec(vec![3.0, 4.0])).unwrap(),
        ".pos(vec2(3.0, 4.0))",
    );
    has(&write(AUTO, "a.on", Literal::Bool(false)).unwrap(), ".on(false)");
    has(
        &write(AUTO, "a.label", Literal::Str("y".into())).unwrap(),
        ".label(\"y\")",
    );
    has(
        &write(AUTO, "a.osc[0].fixed", Literal::F64(300.0)).unwrap(),
        "fixed: 300.0)",
    );
}

#[test]
fn a_field_left_out_takes_a_value_or_none() {
    has(
        &write(LEFT_OUT, "a.osc[0].fixed", Literal::F64(440.0)).unwrap(),
        ".osc(ratio: 2.0, fixed: 440.0)",
    );
    has(
        &write(LEFT_OUT, "a.osc[0].fixed", Literal::None).unwrap(),
        ".osc(ratio: 2.0, fixed: none)",
    );
}

#[test]
fn none_into_a_plain_place_and_a_value_out_of_range_are_refused() {
    assert_eq!(
        write(
            "pub let a = Lens().title(\"a\").gap(2.0).osc(ratio: 2.0)\n",
            "a.gap",
            Literal::None
        )
        .unwrap_err(),
        WriteRefusal::WrongType
    );
    assert_eq!(
        write(SET, "a.osc[0].ratio", Literal::None).unwrap_err(),
        WriteRefusal::WrongType
    );
    assert_eq!(
        write(AUTO, "a.hz", Literal::F64(20000.0)).unwrap_err(),
        WriteRefusal::OutOfRange
    );
    assert_eq!(
        write(AUTO, "a.count", Literal::F64(2.5)).unwrap_err(),
        WriteRefusal::NotWhole
    );
    assert_eq!(
        write(AUTO, "a.shape", Literal::Member("cube".into())).unwrap_err(),
        WriteRefusal::OutOfRange
    );
    assert_eq!(
        write(AUTO, "a.pos", Literal::Vec(vec![1.0, 2.0, 3.0])).unwrap_err(),
        WriteRefusal::WrongType
    );
    // what already worked still does
    has(&write(SET, "a.hz", Literal::F64(220.0)).unwrap(), ".hz(220.0)");
}

#[test]
fn the_value_at_an_optional_place_is_none_or_the_value() {
    let (_, c) = build(AUTO);
    let mut p = Program::build(&c, Budget::default()).unwrap().program;
    assert!(matches!(p.value_at("a.hz"), Some(Val::None)));
    assert!(matches!(p.value_at("a.osc[0].fixed"), Some(Val::None)));
    let (_, c) = build(SET);
    let mut p = Program::build(&c, Budget::default()).unwrap().program;
    assert!(matches!(p.value_at("a.hz"), Some(Val::F64(v)) if v == 440.0));
}

/// A map step's record leaves a field out the same way: its first argument is the key, the rest are labeled (the FM
/// package's `.op(a, ratio: 1.0)`), and the write goes after the last labeled argument.
#[test]
fn a_map_steps_record_field_left_out_takes_a_value_or_none() {
    let left_out = "pub let a = Lens().title(\"a\").hz(none).ops(x, ratio: 2.0).ops(y, ratio: 1.0, fixed: 300.0)\n";
    has(
        &write(left_out, "a.ops[\"x\"].fixed", Literal::F64(440.0)).unwrap(),
        ".ops(x, ratio: 2.0, fixed: 440.0)",
    );
    has(
        &write(left_out, "a.ops[\"x\"].fixed", Literal::None).unwrap(),
        ".ops(x, ratio: 2.0, fixed: none)",
    );
    // the other entry is untouched, and one that has the field is replaced, as before
    has(
        &write(left_out, "a.ops[\"x\"].fixed", Literal::F64(440.0)).unwrap(),
        ".ops(y, ratio: 1.0, fixed: 300.0)",
    );
    has(
        &write(left_out, "a.ops[\"y\"].fixed", Literal::None).unwrap(),
        ".ops(y, ratio: 1.0, fixed: none)",
    );
}
