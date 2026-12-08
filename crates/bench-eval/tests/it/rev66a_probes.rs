//! Review 66a probes on the typed write-back (commit 8e19dc8a).

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record State { n: int }
pub name Ch
pub builder Lens {
  title: String,
  pts: [vec2 max 2],
  ch: [Ch: f64],
  f: vec2f,
  k: int,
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
    Ok(out)
}

fn checks(out: &str) {
    let again = check_source(out);
    assert!(
        again.ok(),
        "what was written must still check: {:?}\n{out}",
        again.diagnostics
    );
}

const ALL: &str = "pub let a = Lens().title(\"a\").pts(vec2(0.0, 0.0)).ch(left, 1.0).f(vec2f(1.0, 2.0)).k(3)\n";

#[test]
fn a_text_with_escapes_and_unicode_is_written_so_that_it_reads_back_as_itself() {
    for s in ["tab\there", "cr\rx", "uni é 😀", "brace {a}", "back\\n", "q\"q"] {
        let out = write(ALL, "a.title", Literal::Str(s.into())).unwrap_or_else(|e| panic!("{s:?}: {e:?}"));
        checks(&out);
        let c = check_source(&out);
        let mut p = Program::build(&c, Budget::default()).expect("builds").program;
        let v = p.value_at("a.title").expect("a value");
        assert_eq!(
            format!("{v:?}"),
            format!("{:?}", bench_eval::Val::Str(std::rc::Rc::new(s.to_owned()))),
            "{s:?}"
        );
    }
    assert_eq!(
        write(ALL, "a.title", Literal::Str("nul\u{0}".into())).unwrap_err(),
        WriteRefusal::OutOfRange
    );
}

#[test]
fn p4_points_over_max() {
    let out = write(
        ALL,
        "a.pts",
        Literal::Points(vec![[0.0, 0.0], [1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]),
    );
    assert_eq!(
        out.map(|o| o.lines().last().map(str::to_owned)),
        Err(WriteRefusal::OutOfRange),
        "four points into `[vec2 max 2]` would write text that no longer checks (A064)"
    );
    // within the bounds still writes, and checks
    let two = write(ALL, "a.pts", Literal::Points(vec![[0.0, 0.0], [1.0, 1.0]])).expect("two points fit");
    checks(&two);
}

#[test]
fn an_int_place_takes_a_whole_negative_and_refuses_a_fraction() {
    let out = write(ALL, "a.k", Literal::F64(-2.0)).expect("-2 is whole");
    assert!(out.contains(".k(-2)"), "{out}");
    assert_eq!(
        write(ALL, "a.k", Literal::F64(2.5)).unwrap_err(),
        WriteRefusal::NotWhole
    );
    let f = write(ALL, "a.f", Literal::Vec(vec![0.1, 0.2])).expect("a vec2f");
    assert!(f.contains(".f(vec2f(0.1, 0.2))"), "{f}");
}
