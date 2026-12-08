//! VIEWS.md "Targets: key paths": a path as a run-time value (`[path.value]`, `[path.each]`) and
//! write-back (`[path.literal]`, `[path.param]`). The checker's side is bench-check's
//! `tests/views_paths.rs`; `tests/coverage_views.rs` there reads both.

use bench_check::{Checked, FileId, check_source};
use bench_eval::{Budget, Literal, Outcome, Program, Val, WriteRefusal};

/// A lens with each place a path can name: a once field, a record item's field, a map's value, a
/// param and an integer.
const LENS: &str = "name Op
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record State { n: int }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  count: int = 2,
  speed: Param<f64>,
  surface: [Surface],
  op: [Op: f64],
  tag: [String: f64],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
fn addr(p: Lens, i: int) -> String {
  let t: Path<f64> = p.surface[i].radius
  return \"{t}\"
}
fn gapAddr(p: Lens) -> String {
  let t: Path<f64> = p.gap
  return \"{t}\"
}
fn speedAddr(p: Lens) -> String {
  let t: Path<f64> = p.speed.value
  return \"{t}\"
}
fn opAddr(p: Lens, o: Op) -> String {
  let t: Path<f64> = p.op[o]
  return \"{t}\"
}
fn tagAddr(p: Lens, k: String) -> String {
  let t: Path<f64> = p.tag[k]
  return \"{t}\"
}
fn same(p: Lens, i: int, j: int) -> bool {
  let a: Path<f64> = p.surface[i].radius
  let b: Path<f64> = p.surface[j].radius
  return a == b
}
";

const ONE: &str = "pub let a = Lens().title(\"a\").gap(1.5).count(3).speed(param(1.0, in: 0...2)).surface(radius: 40.0, thickness: 2.0).surface(radius: 60.0).op(carrier, 2.0)\n";

fn text_of(program: &str) -> String {
    format!("bench 1\n{LENS}{program}")
}

fn checked(program: &str) -> Checked {
    let c = check_source(&text_of(program));
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn built(c: &Checked) -> Program<'_> {
    Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program
}

fn show(program: &mut Program, name: &str, args: Vec<Val>) -> String {
    match program.call(name, args) {
        Ok(Outcome::Value(v)) => v.show().trim_matches('"').to_string(),
        other => panic!("{other:?}"),
    }
}

/// `address` written as `value` in `program`'s text, and the text after.
fn write(program_text: &str, address: &str, value: Literal) -> Result<String, WriteRefusal> {
    let c = checked(program_text);
    let mut p = built(&c);
    let text = text_of(program_text);
    let w = p.write_back(address, value, &|f: FileId| (f == FileId(0)).then(|| text.clone()))?;
    assert_eq!(w.file, FileId(0));
    let mut out = text.clone();
    out.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
    Ok(out.strip_prefix(&format!("bench 1\n{LENS}")).unwrap().to_string())
}

macro_rules! ok {
    ($name:ident, $rule:literal, $body:block) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $body
        }
    };
}
macro_rules! bad {
    ($name:ident, $rule:literal, $body:block) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $body
        }
    };
}

// ---- [path.value] a path is a value of the render: it prints as its address, compares, lists ----
ok!(path_value_prints_ok, "path.value", {
    let c = checked(ONE);
    let mut p = built(&c);
    let a = p.program_value("a").cloned().unwrap();
    assert_eq!(show(&mut p, "gapAddr", vec![a.clone()]), "a.gap");
    assert_eq!(
        show(&mut p, "addr", vec![a.clone(), Val::Int(1)]),
        "a.surface[1].radius"
    );
    assert_eq!(show(&mut p, "speedAddr", vec![a]), "a.speed.value");
});
bad!(path_value_compares_bad, "path.value", {
    let c = checked(ONE);
    let mut p = built(&c);
    let a = p.program_value("a").cloned().unwrap();
    let same = |p: &mut Program, i: i64, j: i64| show(p, "same", vec![a.clone(), Val::Int(i), Val::Int(j)]);
    assert_eq!(same(&mut p, 0, 0), "true");
    assert_eq!(same(&mut p, 0, 1), "false");
});

// ---- [path.each] the path with the item's index, a name for a map field ----
ok!(path_each_names_ok, "path.each", {
    let c = checked(ONE);
    let mut p = built(&c);
    let a = p.program_value("a").cloned().unwrap();
    assert_eq!(
        show(&mut p, "opAddr", vec![a, Val::Str("carrier".to_string().into())]),
        "a.op[carrier]"
    );
});
bad!(path_each_unwritten_index_bad, "path.each", {
    // A path may name a place the Program does not have; it is written nowhere.
    let r = write(ONE, "a.surface[7].radius", Literal::F64(5.0));
    assert!(matches!(r, Err(WriteRefusal::NoPlace)), "{r:?}");
});

// A map key is text: a key with a bracket, a dot, a quote, a backslash or only digits is quoted in
// the address, so the address reads back as the key it was made from.
ok!(path_each_awkward_keys_ok, "path.each", {
    let c = checked(ONE);
    let mut p = built(&c);
    let a = p.program_value("a").cloned().unwrap();
    let addr = |p: &mut Program, k: &str| match p.call("tagAddr", vec![a.clone(), Val::Str(k.to_string().into())]) {
        Ok(Outcome::Value(Val::Str(ref s))) => s.to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(addr(&mut p, "plain"), "a.tag[plain]");
    assert_eq!(addr(&mut p, "a]b"), r#"a.tag["a]b"]"#);
    assert_eq!(addr(&mut p, "3"), r#"a.tag["3"]"#);
    assert_eq!(addr(&mut p, "x.y[0]"), r#"a.tag["x.y[0]"]"#);
    assert_eq!(addr(&mut p, r#"q"\"#), r#"a.tag["q\"\\"]"#);
});
bad!(path_each_quoted_key_bad, "path.each", {
    // The quoted spelling is a key as well: it reaches the call the bare one does, and a quoted key
    // that closes its bracket early reaches nothing.
    let out = write(ONE, "a.op[\"carrier\"]", Literal::F64(0.5)).unwrap();
    assert_eq!(out, ONE.replace("op(carrier, 2.0)", "op(carrier, 0.5)"));
    let r = write(ONE, "a.op[\"carrier\"]]", Literal::F64(0.5));
    assert!(matches!(r, Err(WriteRefusal::NoPlace)), "{r:?}");
    let r = write(ONE, "a.op[carrier].x", Literal::F64(0.5));
    assert!(matches!(r, Err(WriteRefusal::NoPlace)), "{r:?}");
});

// ---- [path.literal] a literal at one call is written; nothing else is ----
ok!(path_literal_once_field_ok, "path.literal", {
    let out = write(ONE, "a.gap", Literal::F64(3.0)).unwrap();
    assert_eq!(out, ONE.replace(".gap(1.5)", ".gap(3.0)"));
});
ok!(path_literal_record_item_field_ok, "path.literal", {
    let out = write(ONE, "a.surface[0].radius", Literal::F64(55.5)).unwrap();
    assert_eq!(out, ONE.replace("radius: 40.0", "radius: 55.5"));
    let out = write(ONE, "a.surface[1].radius", Literal::F64(-5.25)).unwrap();
    assert_eq!(out, ONE.replace("radius: 60.0", "radius: -5.25"));
});
ok!(path_literal_map_and_int_ok, "path.literal", {
    let out = write(ONE, "a.op[carrier]", Literal::F64(0.5)).unwrap();
    assert_eq!(out, ONE.replace("op(carrier, 2.0)", "op(carrier, 0.5)"));
    let out = write(ONE, "a.count", Literal::Int(8)).unwrap();
    assert_eq!(out, ONE.replace("count(3)", "count(8)"));
});
ok!(path_literal_float_noise_ok, "path.literal", {
    let out = write(ONE, "a.gap", Literal::F64(2.9400000000000004)).unwrap();
    assert!(out.contains(".gap(2.94)"), "{out}");
    let out = write(ONE, "a.gap", Literal::F64(0.1 + 0.2)).unwrap();
    assert!(out.contains(".gap(0.3)"), "{out}");
    // A whole number keeps its `.0`, so the field stays a float literal.
    let out = write(ONE, "a.gap", Literal::F64(2.0)).unwrap();
    assert!(out.contains(".gap(2.0)"), "{out}");
    let out = write(ONE, "a.gap", Literal::F64(-0.0)).unwrap();
    assert!(out.contains(".gap(0.0)"), "{out}");
    // Real digits are kept: only noise past the fifteenth goes.
    let out = write(ONE, "a.gap", Literal::F64(0.123456789012345)).unwrap();
    assert!(out.contains(".gap(0.123456789012345)"), "{out}");
    let out = write(ONE, "a.gap", Literal::F64(1e-7)).unwrap();
    assert!(out.contains(".gap(0.0000001)") || out.contains(".gap(1e-7)"), "{out}");
});
bad!(path_literal_computed_bad, "path.literal", {
    let program =
        "let base: f64 = 2.0\npub let a = Lens().title(\"a\").gap(base.clamped()).speed(param(1.0, in: 0...2))\n";
    let r = write(program, "a.gap", Literal::F64(3.0));
    assert!(matches!(r, Err(WriteRefusal::Computed)), "{r:?}");
    assert_eq!(r.unwrap_err().code(), "H011");
    // A once field with no step in the chain has no call to write into (a record item's omitted field does: below).
    let program = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).surface(radius: 4.0)\n";
    let r = write(program, "a.count", Literal::Int(3));
    assert!(matches!(r, Err(WriteRefusal::Computed)), "{r:?}");
});
ok!(path_literal_omitted_field_inserted_ok, "path.literal", {
    // A record item's field its step left out is written by inserting `<field>: <literal>` after the last argument,
    // and a second write edits that literal as any other.
    let program = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).surface(radius: 4.0).surface(radius: 5.0, thickness: 2.0)\n";
    let out = write(program, "a.surface[0].thickness", Literal::F64(3.0)).unwrap();
    assert!(
        out.contains(".surface(radius: 4.0, thickness: 3.0).surface(radius: 5.0, thickness: 2.0)"),
        "{out}"
    );
    let again = write(&out, "a.surface[0].thickness", Literal::F64(7.5)).unwrap();
    assert!(again.contains(".surface(radius: 4.0, thickness: 7.5)"), "{again}");
    // a trailing comma stays after the inserted argument
    let trailing = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).surface(radius: 4.0,)\n";
    let out = write(trailing, "a.surface[0].thickness", Literal::F64(3.0)).unwrap();
    assert!(out.contains(".surface(radius: 4.0, thickness: 3.0,)"), "{out}");
    // the inserted literal is held to the place as a written one is: another type is refused
    let r = write(program, "a.surface[0].thickness", Literal::Str("x".into()));
    assert!(matches!(r, Err(WriteRefusal::WrongType)), "{r:?}");
});
bad!(path_literal_reached_twice_bad, "path.literal", {
    let program = "let sp = param(1.0, in: 0...2)\nfn make() -> Lens { return Lens().title(\"a\").speed(sp).surface(radius: 10.0) }\npub let a: Lens = make()\npub let b: Lens = make()\n";
    let r = write(program, "a.surface[0].radius", Literal::F64(3.0));
    assert!(matches!(r, Err(WriteRefusal::Several)), "{r:?}");
    assert_eq!(r.unwrap_err().code(), "H011");
});
bad!(path_literal_not_finite_bad, "path.literal", {
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let r = write(ONE, "a.gap", Literal::F64(v));
        assert!(matches!(r, Err(WriteRefusal::NotFinite)), "{r:?}");
        assert_eq!(r.unwrap_err().code(), "H012");
    }
});
bad!(path_literal_text_changed_bad, "path.literal", {
    let c = checked(ONE);
    let mut p = built(&c);
    let changed = format!("{}\n", text_of(ONE));
    let r = p.write_back("a.gap", Literal::F64(3.0), &|_| Some(changed.clone()));
    assert!(matches!(r, Err(WriteRefusal::Changed)), "{r:?}");
    assert_eq!(r.unwrap_err().code(), "H012");
    let r = p.write_back("a.gap", Literal::F64(3.0), &|_| None);
    assert!(matches!(r, Err(WriteRefusal::Changed)), "{r:?}");
});

// ---- [path.param] a param's literal is its `param(<value>, …)` value ----
ok!(path_param_literal_ok, "path.param", {
    let out = write(ONE, "a.speed.value", Literal::F64(1.25)).unwrap();
    assert_eq!(out, ONE.replace("param(1.0, in: 0...2)", "param(1.25, in: 0...2)"));
});
bad!(path_param_by_name_bad, "path.param", {
    // A param held by a top-level `let` is its own place, not a literal at this call.
    let program = "let s = param(1.0, in: 0...2)\npub let a = Lens().title(\"a\").speed(s)\n";
    let r = write(program, "a.speed.value", Literal::F64(1.5));
    assert!(matches!(r, Err(WriteRefusal::Computed)), "{r:?}");
});

// ---- a top-level `let` that holds a param is written by its name (a workbench file's slider) ----
fn write_let(program_text: &str, name: &str, value: Literal) -> Result<String, WriteRefusal> {
    let c = checked(program_text);
    let mut p = built(&c);
    let text = text_of(program_text);
    let w = p.write_param_let(name, value, &|f: FileId| (f == FileId(0)).then(|| text.clone()))?;
    let mut out = text.clone();
    out.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
    Ok(out.strip_prefix(&format!("bench 1\n{LENS}")).unwrap().to_string())
}

const HELD: &str = "let s = param(1.0, in: 0...2)\npub let a = Lens().title(\"a\").speed(s)\n";

ok!(path_param_let_written_by_name_ok, "path.param", {
    let out = write_let(HELD, "s", Literal::F64(1.5)).unwrap();
    assert_eq!(out, HELD.replace("param(1.0,", "param(1.5,"));
});
bad!(path_param_let_out_of_its_range_bad, "path.param", {
    let r = write_let(HELD, "s", Literal::F64(3.0));
    assert!(matches!(r, Err(WriteRefusal::OutOfRange)), "{r:?}");
});
bad!(path_param_let_names_no_param_bad, "path.param", {
    let r = write_let(HELD, "a", Literal::F64(1.5));
    assert!(matches!(r, Err(WriteRefusal::NoPlace)), "{r:?}");
    let r = write_let(HELD, "nothing", Literal::F64(1.5));
    assert!(matches!(r, Err(WriteRefusal::NoPlace)), "{r:?}");
});
bad!(path_param_let_with_a_computed_argument_bad, "path.param", {
    let program = "let s = param(0.5 + 0.5, in: 0...2)\npub let a = Lens().title(\"a\").speed(s)\n";
    let r = write_let(program, "s", Literal::F64(1.5));
    assert!(matches!(r, Err(WriteRefusal::Computed)), "{r:?}");
});
