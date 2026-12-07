//! Write-back of the values a Control with `to:` plays other than a number (`[control.to]`): a
//! bool, a text, an enum member, a vector, a color and a list of points are written as the literal of
//! their own type, over a lens that is no founding example. What is written must still check.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record State { n: int }
enum Shape { disc, ring, bar }
pub builder Lens {
  title: String,
  on: bool,
  shape: Shape,
  pos: vec2,
  tint: vec3,
  pts: [vec2 max 4],
  n: f64,
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

const BASE: &str = "pub let a = Lens().title(\"a\").on(false).shape(.disc).pos(vec2(1.0, 2.0)).tint(vec3(0.5, 0.25, 1.0)).pts(vec2(0.0, 0.0)).pts(vec2(1.0, 1.0)).n(2.0)\n";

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
fn a_bool_is_written_as_true_or_false() {
    has(&write(BASE, "a.on", Literal::Bool(true)).unwrap(), ".on(true)");
    let t = BASE.replace(".on(false)", ".on(true)");
    has(&write(&t, "a.on", Literal::Bool(false)).unwrap(), ".on(false)");
}

#[test]
fn a_text_is_written_quoted_and_escaped() {
    has(
        &write(BASE, "a.title", Literal::Str("new".into())).unwrap(),
        ".title(\"new\")",
    );
    has(
        &write(BASE, "a.title", Literal::Str("a \"q\" \\ {x}\n".into())).unwrap(),
        ".title(\"a \\\"q\\\" \\\\ \\{x\\}\\n\")",
    );
}

#[test]
fn a_member_is_written_as_a_dot_name_and_a_stranger_is_refused() {
    has(
        &write(BASE, "a.shape", Literal::Member("ring".into())).unwrap(),
        ".shape(.ring)",
    );
    assert_eq!(
        write(BASE, "a.shape", Literal::Member("cube".into())).unwrap_err(),
        WriteRefusal::OutOfRange
    );
}

#[test]
fn a_vector_and_a_color_are_written_as_their_constructor() {
    has(
        &write(BASE, "a.pos", Literal::Vec(vec![3.0, -0.5])).unwrap(),
        ".pos(vec2(3.0, -0.5))",
    );
    has(
        &write(BASE, "a.tint", Literal::Vec(vec![0.0, 1.0, 0.125])).unwrap(),
        ".tint(vec3(0.0, 1.0, 0.125))",
    );
    assert_eq!(
        write(BASE, "a.pos", Literal::Vec(vec![1.0, 2.0, 3.0])).unwrap_err(),
        WriteRefusal::WrongType,
        "a vec3 is no vec2's value"
    );
    assert_eq!(
        write(BASE, "a.pos", Literal::Vec(vec![f64::NAN, 2.0])).unwrap_err(),
        WriteRefusal::NotFinite
    );
}

#[test]
fn points_are_written_as_a_list_of_vec2() {
    has(
        &write(BASE, "a.pts", Literal::Points(vec![[0.5, 0.5], [2.0, 3.0], [4.0, 5.0]])).unwrap(),
        ".pts(vec2(0.5, 0.5)).pts(vec2(2.0, 3.0)).pts(vec2(4.0, 5.0)).n(2.0)",
    );
    has(
        &write(BASE, "a.pts", Literal::Points(vec![[7.0, 8.0]])).unwrap(),
        ".pts(vec2(7.0, 8.0)).n(2.0)",
    );
    let apart = BASE.replace(
        ".pts(vec2(0.0, 0.0)).pts(vec2(1.0, 1.0)).n(2.0)",
        ".pts(vec2(0.0, 0.0)).n(2.0).pts(vec2(1.0, 1.0))",
    );
    assert_eq!(
        write(&apart, "a.pts", Literal::Points(vec![[1.0, 1.0]])).unwrap_err(),
        WriteRefusal::Computed,
        "calls with another step between them are not one run of text"
    );
}

#[test]
fn a_value_of_another_type_is_refused_and_a_number_still_writes() {
    for (addr, v) in [
        ("a.on", Literal::F64(1.0)),
        ("a.title", Literal::Bool(true)),
        ("a.n", Literal::Str("x".into())),
        ("a.shape", Literal::Str("ring".into())),
    ] {
        assert_eq!(
            write(BASE, addr, v.clone()).unwrap_err(),
            WriteRefusal::WrongType,
            "{addr} {v:?}"
        );
    }
    has(&write(BASE, "a.n", Literal::F64(3.5)).unwrap(), ".n(3.5)");
}

#[test]
fn a_target_that_is_no_literal_is_refused_as_a_number_is() {
    let t = BASE.replace(".on(false)", ".on(1 > 2)");
    assert_eq!(
        write(&t, "a.on", Literal::Bool(true)).unwrap_err(),
        WriteRefusal::Computed
    );
}
