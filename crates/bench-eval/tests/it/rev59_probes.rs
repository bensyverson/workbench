//! rev59's probes of write-back by the place's type (1c92f2f8): the text written must still check,
//! and nothing may be truncated or rounded past what the place holds.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record State { n: int }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  count: int = 2,
  small: u8 = 1,
  wide: u32 = 1,
  speed: Param<f64>,
  xs: [f64],
  ns: [int],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

const BASE: &str = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2))";

fn write_full(program: &str, address: &str, value: Literal) -> Result<(String, bool), WriteRefusal> {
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
    let ok = check_source(&out).ok();
    Ok((out, ok))
}

fn must_check(program: &str, address: &str, value: Literal) {
    let r = write_full(program, address, value.clone());
    assert!(matches!(&r, Ok((_, true))), "{value:?}: {r:?}");
}

#[test]
fn what_is_written_still_checks() {
    let t = format!("{BASE}.count(3)\n");
    for v in [
        Literal::F64(8.0),
        Literal::F64(-0.0),
        Literal::F64(-5.0),
        Literal::Int(-7),
        Literal::Int(0),
    ] {
        must_check(&t, "a.count", v);
    }
    let neg = format!("{BASE}.count(-3)\n");
    for v in [Literal::F64(8.0), Literal::F64(-9.0), Literal::Int(4)] {
        must_check(&neg, "a.count", v);
    }
    let f = format!("{BASE}.xs(-1.5)\n");
    for v in [Literal::Int(3), Literal::Int(-3), Literal::F64(2.0), Literal::F64(-0.0)] {
        must_check(&f, "a.xs[0]", v);
    }
    let l = format!("{BASE}.xs(1.0).xs(2)\n");
    must_check(&l, "a.xs[1]", Literal::Int(5));
    must_check(&l, "a.xs[0]", Literal::Int(5));
    let n = format!("{BASE}.ns(1).ns(2)\n");
    must_check(&n, "a.ns[1]", Literal::F64(5.0));
}

/// An int place holds what `int` holds; a whole float past that is no int, and writing it leaves text
/// that does not check.
#[test]
fn a_whole_float_past_int_is_not_written_into_an_int_place() {
    let t = format!("{BASE}.count(3)\n");
    for v in [3.0e9, 9.0e18, -9_223_372_036_854_775_808.0, 4_294_967_296.0] {
        let r = write_full(&t, "a.count", Literal::F64(v));
        assert!(
            !matches!(&r, Ok((_, false))),
            "{v}: wrote text that does not check: {r:?}"
        );
        assert_eq!(r.unwrap_err().code(), "H012");
    }
    // the same for an Int, and for what a range or a narrower int type holds
    let r = write_full(&t, "a.count", Literal::Int(3_000_000_000));
    assert!(matches!(r, Err(WriteRefusal::OutOfRange)), "{r:?}");
    must_check(&t, "a.count", Literal::Int(2_147_483_647));
    must_check(&t, "a.count", Literal::Int(-2_147_483_648));
    let r = write_full(&t, "a.count", Literal::Int(2_147_483_648));
    assert!(matches!(r, Err(WriteRefusal::OutOfRange)), "{r:?}");
}

#[test]
fn a_value_outside_a_declared_range_or_a_narrower_int_is_refused_and_one_inside_is_written() {
    let g = format!("{BASE}.gap(1.5)\n");
    must_check(&g, "a.gap", Literal::F64(5.0));
    must_check(&g, "a.gap", Literal::Int(0));
    for v in [Literal::F64(5.5), Literal::F64(-0.5), Literal::Int(6)] {
        let r = write_full(&g, "a.gap", v.clone());
        assert!(matches!(r, Err(WriteRefusal::OutOfRange)), "{v:?}: {r:?}");
    }
    let c = format!("{BASE}.small(3)\n");
    must_check(&c, "a.small", Literal::Int(255));
    let r = write_full(&c, "a.small", Literal::Int(256));
    assert!(matches!(r, Err(WriteRefusal::OutOfRange)), "u8 holds 255: {r:?}");
    let big = format!("{BASE}.wide(3)\n");
    must_check(&big, "a.wide", Literal::Int(4_000_000_000));
    let r = write_full(&big, "a.wide", Literal::Int(4_294_967_296));
    assert!(
        matches!(r, Err(WriteRefusal::OutOfRange)),
        "u32 holds up to 4294967295: {r:?}"
    );
    let p = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2))\n";
    must_check(p, "a.speed.value", Literal::F64(2.0));
    let r = write_full(p, "a.speed.value", Literal::F64(2.5));
    assert!(matches!(r, Err(WriteRefusal::OutOfRange)), "a param's in: range: {r:?}");
}

#[test]
fn an_int_past_two_to_the_53_into_a_float_place_does_not_change_value_silently() {
    let t = format!("{BASE}.xs(1.5)\n");
    let r = write_full(&t, "a.xs[0]", Literal::Int(9_007_199_254_740_993));
    assert!(matches!(&r, Err(WriteRefusal::OutOfRange)), "{r:?}");
    assert_eq!(r.unwrap_err().code(), "H012");
    // 2^53 itself is exact
    must_check(&t, "a.xs[0]", Literal::Int(9_007_199_254_740_992));
}
