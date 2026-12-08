//! Review probes for the write-back commits of session 67 (rev68b): `none` and values over optional places, a record's
//! points list, and edits to one call. Each writes into a text and checks that what is written still checks.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Program, WriteRefusal};

const HEAD: &str = "name Op
record State { n: int }
enum Shape { disc, ring }
record Osc { ratio: f64 in 0...24 = 1.0, fixed: f64 in 1...12000? = none, gain: f64 in 0...2 = 1.0 }
record Curve { name: String = \"\", pts: [vec2 max 4] = [] }
pub builder Lens {
  title: String,
  hz: f64 in 1...12000?,
  off: f64 in -5...5?,
  count: int in 1...8?,
  which: Op?,
  ops: [Op: Osc],
  osc: [Osc],
  curve: [Curve],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

fn built(program: &str) -> (String, Checked) {
    let text = format!("bench 1\n{HEAD}{program}");
    let c: Checked = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
    (text, c)
}

fn edit(
    text: &str,
    program: &str,
    address: &str,
    value: Literal,
) -> Result<(String, bench_eval::Written), WriteRefusal> {
    let c = check_source(text);
    assert!(c.ok(), "{:?}\n{text}", c.diagnostics);
    let _ = program;
    let mut p = Program::build(&c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let t = text.to_owned();
    let w = p.write_back(address, value, &|f: FileId| (f == FileId(0)).then(|| t.clone()))?;
    let mut out = text.to_owned();
    out.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
    Ok((out, w))
}

fn write(program: &str, address: &str, value: Literal) -> Result<String, WriteRefusal> {
    let (text, _) = built(program);
    let (out, _) = edit(&text, program, address, value)?;
    let again = check_source(&out);
    assert!(
        again.ok(),
        "what was written must still check: {:?}\n{out}",
        again.diagnostics
    );
    Ok(out)
}

#[test]
fn a_non_ascii_text_before_the_literal_does_not_shift_the_edit() {
    let p = "pub let a = Lens().title(\"é日本🙂\").hz(440.0).count(3).osc(ratio: 2.0, fixed: 440.0)\n";
    let o = write(p, "a.hz", Literal::None).unwrap();
    assert!(o.contains(".hz(none).count(3)"), "{o}");
    let o = write(p, "a.osc[0].fixed", Literal::None).unwrap();
    assert!(o.contains("fixed: none)"), "{o}");
    let o = write(p, "a.count", Literal::Int(5)).unwrap();
    assert!(o.contains(".count(5)"), "{o}");
}

#[test]
fn none_then_a_value_then_none_leaves_the_text_as_it_began() {
    let p = "pub let a = Lens().title(\"a\").hz(440.0).off(-3.5).count(3).osc(ratio: 2.0, fixed: 440.0)\n";
    for (addr, back) in [
        ("a.hz", Literal::F64(440.0)),
        ("a.off", Literal::F64(-3.5)),
        ("a.count", Literal::Int(3)),
        ("a.osc[0].fixed", Literal::F64(440.0)),
    ] {
        let (text, _) = built(p);
        let (none, _) = edit(&text, p, addr, Literal::None).unwrap();
        let (again, _) = edit(&none, p, addr, back).unwrap();
        assert_eq!(again, text, "{addr}");
        let (twice, _) = edit(&again, p, addr, Literal::None).unwrap();
        assert_eq!(twice, none, "{addr}");
    }
}

#[test]
fn an_optional_place_holds_its_inner_range_at_both_ends() {
    let p = "pub let a = Lens().title(\"a\").hz(none).off(none).count(none)\n";
    assert_eq!(
        write(p, "a.hz", Literal::F64(0.5)).unwrap_err(),
        WriteRefusal::OutOfRange
    );
    assert_eq!(
        write(p, "a.count", Literal::Int(0)).unwrap_err(),
        WriteRefusal::OutOfRange
    );
    assert_eq!(
        write(p, "a.off", Literal::F64(-5.5)).unwrap_err(),
        WriteRefusal::OutOfRange
    );
    assert!(write(p, "a.off", Literal::F64(-5.0)).unwrap().contains(".off(-5.0)"));
}

#[test]
fn an_optional_name_is_written_as_a_name_not_a_text() {
    let p = "pub let a = Lens().title(\"a\").which(none).ops(kick, ratio: 1.0)\n";
    // a name's literal is bare (`ops`), as for a plain name place; what is written must check
    let out = write(p, "a.which", Literal::Str("kick".into()));
    assert!(out.is_ok(), "{out:?}");
}

#[test]
fn two_fields_left_out_of_one_empty_call_are_written_together() {
    let p = "pub let a = Lens().title(\"a\").osc()\n";
    let (text, _) = built(p);
    let (_, w1) = edit(&text, p, "a.osc[0].ratio", Literal::F64(2.0)).unwrap();
    let (_, w2) = edit(&text, p, "a.osc[0].gain", Literal::F64(0.5)).unwrap();
    let mut out = text.clone();
    let mut es = bench_eval::join_inserts(&[w1.edit, w2.edit]);
    assert_eq!(es.len(), 1);
    es.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    for e in es {
        out.replace_range(e.range.start..e.range.end, &e.text);
    }
    assert!(
        check_source(&out).ok(),
        "two edits to one empty call leave an unparseable text:\n{out}"
    );
}

#[test]
fn two_fields_left_out_of_a_call_with_arguments_join_with_commas() {
    let p = "pub let a = Lens().title(\"a\").osc(ratio: 2.0)\n";
    let (text, _) = built(p);
    let (_, w1) = edit(&text, p, "a.osc[0].gain", Literal::F64(0.5)).unwrap();
    let (_, w2) = edit(&text, p, "a.osc[0].fixed", Literal::F64(440.0)).unwrap();
    let es = bench_eval::join_inserts(&[w1.edit, w2.edit]);
    assert_eq!(es.len(), 1);
    let mut out = text.clone();
    out.replace_range(es[0].range.start..es[0].range.end, &es[0].text);
    assert!(out.contains(".osc(ratio: 2.0, gain: 0.5, fixed: 440.0)"), "{out}");
    assert!(check_source(&out).ok());
}

#[test]
fn a_record_points_list_the_step_left_out_is_written_or_refused_as_computed() {
    let p = "pub let a = Lens().title(\"a\").curve(name: \"c\")\n";
    let o = write(p, "a.curve[0].pts", Literal::Points(vec![[0.5, 0.5]]));
    assert!(matches!(o, Ok(_) | Err(WriteRefusal::Computed)), "{o:?}");
}

#[test]
fn a_record_points_list_with_a_comment_or_an_empty_list_is_written() {
    let p = "pub let a = Lens().title(\"a\").curve(name: \"c\", pts: [])\n";
    let o = write(p, "a.curve[0].pts", Literal::Points(vec![[0.5, 0.5], [0.1, 0.2]])).unwrap();
    assert!(o.contains("pts: [vec2(0.5, 0.5), vec2(0.1, 0.2)])"), "{o}");
    let p = "pub let a = Lens().title(\"a\").curve(name: \"c\", pts: [vec2(0.0, 0.0), vec2(1.0, 1.0)])\n";
    let o = write(p, "a.curve[0].pts", Literal::Points(vec![[0.5, 0.5]])).unwrap();
    assert!(o.contains("pts: [vec2(0.5, 0.5)])"), "{o}");
}
