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
    let r = write_full(program, address, value);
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
#[ignore = "CH9uEh: rev59 NotWhole bounds the whole float by i64, but `int` is 32 bits (the place's width is not in Val::Int)"]
fn a_whole_float_past_int_is_not_written_into_an_int_place() {
    let t = format!("{BASE}.count(3)\n");
    for v in [3.0e9, 9.0e18, -9_223_372_036_854_775_808.0, 4_294_967_296.0] {
        let r = write_full(&t, "a.count", Literal::F64(v));
        assert!(
            !matches!(&r, Ok((_, false))),
            "{v}: wrote text that does not check: {r:?}"
        );
    }
}

#[test]
#[ignore = "mBUyxP: rev59 an Int past 2^53 written into a float place rounds silently to the nearest f64"]
fn an_int_past_two_to_the_53_into_a_float_place_does_not_change_value_silently() {
    let t = format!("{BASE}.xs(1.5)\n");
    let r = write_full(&t, "a.xs[0]", Literal::Int(9_007_199_254_740_993));
    eprintln!("{r:?}");
    assert!(matches!(&r, Ok((s, _)) if !s.contains("9007199254740992.0")), "{r:?}");
}
