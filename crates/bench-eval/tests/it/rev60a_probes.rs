//! rev60a's probes of write-back's refusals (cc3a2984): what is written still checks, and a value the place
//! holds is never refused.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record State { n: int }
record Item { r: f64 in 0...5 = 1.0, k: u8 = 1 }
pub builder Lens {
  title: String,
  small: f32 = 1.0,
  big: int = 1,
  pct: Param<f64>,
  pi: Param<int>,
  tag: [String: int in 0...3],
  item: [Item],
  rng: int in 0...2000000000 = 1,
  xs: [int in 0...3],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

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

const BASE: &str = "pub let a = Lens().title(\"a\").pct(param(0.5, in: 0...1)).pi(param(3, in: 0...10))";

#[test]
fn probe_param_int_edges() {
    let t = format!("{BASE}\n");
    for v in [
        Literal::Int(0),
        Literal::Int(10),
        Literal::F64(10.0),
        Literal::F64(-0.0),
    ] {
        let r = write_full(&t, "a.pi.value", v.clone());
        assert!(matches!(&r, Ok((_, true))), "{v:?}: {r:?}");
    }
    for v in [Literal::Int(11), Literal::Int(-1), Literal::F64(10.5)] {
        let r = write_full(&t, "a.pi.value", v.clone());
        assert!(r.is_err(), "{v:?}: {r:?}");
    }
}

#[test]
fn probe_param_float_edges() {
    let t = format!("{BASE}\n");
    for v in [
        Literal::F64(0.0),
        Literal::F64(1.0),
        Literal::Int(1),
        Literal::F64(-0.0),
    ] {
        let r = write_full(&t, "a.pct.value", v.clone());
        assert!(matches!(&r, Ok((_, true))), "{v:?}: {r:?}");
    }
    for v in [Literal::F64(1.0000001), Literal::Int(2), Literal::F64(-0.1)] {
        let r = write_full(&t, "a.pct.value", v.clone());
        assert!(r.is_err(), "{v:?}: {r:?}");
    }
}

#[test]
fn probe_f32_and_i64() {
    let t = format!("{BASE}.small(2.0).big(5)\n");
    let r = write_full(&t, "a.small", Literal::F64(1e39));
    assert!(
        !matches!(&r, Ok((_, false))),
        "f32 past its range wrote text that does not check: {r:?}"
    );
    let r = write_full(&t, "a.big", Literal::Int(2_147_483_647));
    assert!(matches!(&r, Ok((_, true))), "{r:?}");
    let r = write_full(&t, "a.big", Literal::Int(-2_147_483_648));
    assert!(matches!(&r, Ok((_, true))), "{r:?}");
}

#[test]
fn probe_map_value_and_record_field() {
    let t = format!("{BASE}.tag(x, 2).item(r: 2.0, k: 3)\n");
    let r = write_full(&t, "a.tag[\"x\"]", Literal::Int(3));
    assert!(matches!(&r, Ok((_, true))), "{r:?}");
    let r = write_full(&t, "a.tag[\"x\"]", Literal::Int(4));
    assert!(
        !matches!(&r, Ok((_, false))),
        "a map value past its range wrote text that does not check: {r:?}"
    );
    let r = write_full(&t, "a.item[0].r", Literal::F64(5.5));
    assert!(!matches!(&r, Ok((_, false))), "{r:?}");
    let r = write_full(&t, "a.item[0].k", Literal::Int(300));
    assert!(!matches!(&r, Ok((_, false))), "{r:?}");
}

#[test]
fn probe_list_element_range() {
    let t = format!("{BASE}.xs(1)\n");
    let r = write_full(&t, "a.xs[0]", Literal::Int(7));
    assert!(
        !matches!(&r, Ok((_, false))),
        "a list element past its range wrote text that does not check: {r:?}"
    );
}

#[test]
fn probe_big_int_range() {
    let t = format!("{BASE}.rng(5)\n");
    let r = write_full(&t, "a.rng", Literal::Int(2_000_000_000));
    assert!(matches!(&r, Ok((_, true))), "{r:?}");
    let r = write_full(&t, "a.rng", Literal::Int(2_000_000_001));
    assert!(r.is_err(), "{r:?}");
}

/// A param whose bound is a negated constant has no range the reading takes: the write-back then accepts any value
/// past the `in:` the text declares.
#[test]
fn probe_param_with_a_negated_constant_bound_still_refuses_past_its_range() {
    let t = "let TOP: f64 = 2.0\npub let a = Lens().title(\"a\").pct(param(0.5, in: -TOP...TOP)).pi(param(3, in: 0...10))\n";
    let r = write_full(t, "a.pct.value", Literal::F64(1.0e6));
    assert!(matches!(&r, Err(WriteRefusal::OutOfRange)), "{r:?}");
}
