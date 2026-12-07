//! Probes from the independent review of 65db2bcb and 8f8535be (rev58a): write-back.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record State { n: int }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  count: int = 2,
  speed: Param<f64>,
  xs: [f64],
  surface: [Surface],
  op: [Op: f64],
  by: [Op: Surface],
  ps: [Param<f64>],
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
    Ok(out.strip_prefix(&format!("bench 1\n{HEAD}")).unwrap().to_string())
}

const BASE: &str = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2))";

#[test]
fn list_of_floats_element_is_written() {
    let r = write(&format!("{BASE}.xs(1.0).xs(2.0)\n"), "a.xs[1]", Literal::F64(5.0));
    assert!(matches!(&r, Ok(s) if s.contains(".xs(1.0).xs(5.0)")), "{r:?}");
}

#[test]
fn map_of_records_field_is_written() {
    let r = write(
        &format!("{BASE}.by(carrier, radius: 4.0)\n"),
        "a.by[carrier].radius",
        Literal::F64(5.0),
    );
    assert!(matches!(&r, Ok(s) if s.contains("radius: 5.0")), "{r:?}");
}

#[test]
fn list_of_params_is_written() {
    let r = write(
        &format!("{BASE}.ps(param(1.0, in: 0...2))\n"),
        "a.ps[0].value",
        Literal::F64(1.5),
    );
    assert!(matches!(&r, Ok(s) if s.contains("param(1.5")), "{r:?}");
}

#[test]
fn non_ascii_before_the_literal() {
    let prog =
        "// \u{1F600} h\u{e9}llo\npub let a = Lens().title(\"\u{e9}\u{4e2d}\").gap(1.5).speed(param(1.0, in: 0...2))\n";
    let r = write(prog, "a.gap", Literal::F64(2.5));
    assert!(
        matches!(&r, Ok(s) if s.contains(".gap(2.5)") && s.contains("\u{4e2d}")),
        "{r:?}"
    );
}

#[test]
fn comment_between_minus_and_number_survives() {
    let r = write(
        "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).surface(radius: -\n// keep me\n 5.0)\n",
        "a.surface[0].radius",
        Literal::F64(2.5),
    );
    assert!(matches!(&r, Ok(s) if s.contains("keep me")), "{r:?}");
}

#[test]
fn negative_with_a_comment_keeps_the_comment_and_the_sign_follows_the_value() {
    let prog = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).surface(radius: -\n// keep me\n 5.0)\n";
    let r = write(prog, "a.surface[0].radius", Literal::F64(-2.5));
    assert!(matches!(&r, Ok(s) if s.contains("-\n// keep me\n 2.5")), "{r:?}");
    let r = write(prog, "a.surface[0].radius", Literal::F64(2.5));
    assert!(matches!(&r, Ok(s) if s.contains("radius: \n// keep me\n 2.5")), "{r:?}");
    let plain = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).surface(radius: - 5.0)\n";
    let r = write(plain, "a.surface[0].radius", Literal::F64(2.5));
    assert!(matches!(&r, Ok(s) if s.contains("radius: 2.5)")), "{r:?}");
}

/// The place's own type rules, not the caller's `Literal` variant.
#[test]
fn float_into_an_int_place_is_not_written_as_a_float() {
    let r = write(&format!("{BASE}.count(3)\n"), "a.count", Literal::F64(8.0));
    assert!(
        matches!(&r, Ok(s) if s.contains("count(8)") && !s.contains("count(8.0)")),
        "{r:?}"
    );
}

#[test]
fn int_into_a_float_place_is_written_as_a_float() {
    let r = write(&format!("{BASE}.gap(1.5)\n"), "a.gap", Literal::Int(3));
    assert!(matches!(&r, Ok(s) if s.contains(".gap(3.0)")), "{r:?}");
}

#[test]
fn non_whole_float_into_an_int_place_is_refused() {
    let t = format!("{BASE}.count(3)\n");
    for v in [8.5, 1e30, -1e30] {
        let r = write(&t, "a.count", Literal::F64(v));
        assert_eq!(r, Err(WriteRefusal::NotWhole), "{v}");
        assert_eq!(WriteRefusal::NotWhole.code(), "H012");
    }
}

/// `[num.literal-place]`: `.gap(2)` on an `f64` field holds an int token, and the place is a float.
#[test]
fn int_token_in_a_float_place_takes_a_fraction_and_a_whole_as_floats() {
    let t = format!("{BASE}.gap(2)\n");
    let r = write(&t, "a.gap", Literal::F64(2.5));
    assert!(matches!(&r, Ok(s) if s.contains(".gap(2.5)")), "{r:?}");
    let r = write(&t, "a.gap", Literal::Int(3));
    assert!(matches!(&r, Ok(s) if s.contains(".gap(3.0)")), "{r:?}");
    let r = write(&t, "a.gap", Literal::F64(4.0));
    assert!(matches!(&r, Ok(s) if s.contains(".gap(4.0)")), "{r:?}");
    let p = "pub let a = Lens().title(\"a\").speed(param(1, in: 0...2))\n";
    let r = write(p, "a.speed.value", Literal::F64(0.5));
    assert!(matches!(&r, Ok(s) if s.contains("param(0.5,")), "{r:?}");
}

#[test]
fn string_with_literal_text_inside() {
    let prog = "pub let a = Lens().title(\"x .gap(1.5) y\").speed(param(1.0, in: 0...2)).gap(2.5)\n";
    let r = write(prog, "a.gap", Literal::F64(3.5));
    assert!(
        matches!(&r, Ok(s) if s.contains(".gap(3.5)") && s.contains(".gap(1.5) y")),
        "{r:?}"
    );
}
