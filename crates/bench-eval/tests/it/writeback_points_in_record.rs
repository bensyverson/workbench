//! Write-back of a list of points that is a record's field (`p.<rec>.<pts>`, `[vec2 max n]`): the list literal inside the
//! record argument of the builder's step is rewritten in place. What is written must still check.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record State { n: int }
record Curve { name: String = \"\", pts: [vec2 max 4] = [] }
pub builder Lens {
  title: String,
  curve: Curve,
  bank: [Curve],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

fn write(program: &str, address: &str, value: Literal) -> Result<String, WriteRefusal> {
    let text = format!("bench 1\n{HEAD}{program}");
    let c: Checked = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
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

#[test]
fn a_points_field_of_a_record_is_written_as_the_list_inside_the_call() {
    let one = "pub let a = Lens().title(\"a\").curve(name: \"c\", pts: [vec2(0.0, 0.1), vec2(0.5, 0.5)])\n";
    has(
        &write(one, "a.curve.pts", Literal::Points(vec![[0.25, 0.1], [0.5, 0.5]])).unwrap(),
        ".curve(name: \"c\", pts: [vec2(0.25, 0.1), vec2(0.5, 0.5)])",
    );
    has(
        &write(one, "a.curve.pts", Literal::Points(vec![[0.5, 0.5]])).unwrap(),
        "pts: [vec2(0.5, 0.5)])",
    );
    let many = "pub let a = Lens().title(\"a\").curve(name: \"z\", pts: [vec2(0.0, 0.0)]).bank(name: \"x\", pts: [vec2(0.0, 0.0)]).bank(name: \"y\", pts: [vec2(1.0, 1.0)])\n";
    has(
        &write(many, "a.bank[1].pts", Literal::Points(vec![[0.5, 0.5], [0.6, 0.6]])).unwrap(),
        "name: \"y\", pts: [vec2(0.5, 0.5), vec2(0.6, 0.6)])",
    );
}

#[test]
fn a_points_list_that_is_computed_or_over_the_max_is_refused() {
    let computed = "pub let a = Lens().title(\"a\").curve(name: \"c\", pts: [vec2(0.0, 1.0 + 2.0)])\n";
    assert_eq!(
        write(computed, "a.curve.pts", Literal::Points(vec![[0.5, 0.5]])).unwrap_err(),
        WriteRefusal::Computed
    );
    let one = "pub let a = Lens().title(\"a\").curve(name: \"c\", pts: [vec2(0.0, 0.1)])\n";
    let five = Literal::Points(vec![[0.0, 0.0]; 5]);
    assert_eq!(write(one, "a.curve.pts", five).unwrap_err(), WriteRefusal::OutOfRange);
}
