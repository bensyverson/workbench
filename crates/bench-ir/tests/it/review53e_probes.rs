//! rev53e's probes of c05bc275 (closure unions, typed name values). Each runs on both engines.

use crate::package_common;

use bench_rt::{Outcome, Val};
use package_common::*;

fn drive(progs: &str, module: &str, name: &str, events: Vec<Vec<i64>>) -> Vec<String> {
    let mut rig = Rig::source(progs, &[("m.bench", module)]);
    rig.name = name.to_string();
    let p = rig.p();
    let Outcome::Value(mut st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let mut out = Vec::new();
    for ev in events {
        let list = Val::List(std::rc::Rc::new(ev.into_iter().map(Val::Int).collect()));
        let r = rig.try_run("step", vec![st.clone(), p.clone(), list]);
        match r {
            Ok(h) => st = h.inouts.into_iter().next().expect("state"),
            Err(e) => {
                out.push(format!("err {e:?}"));
                continue;
            }
        }
        out.push(format!("{:?}", rig.run("text", vec![st.clone(), p.clone()]).outcome));
    }
    out
}

/// A kind that lists five types: two rows hold a value of every form, read untyped and compared
/// column by column, two reads by one name (`[typed.value]`).
const NUMS: &str = "name Col<T in int, f64, Char, bool, String> shared
pub type Cells = [Col<T>: T]
pub union Decl { a(c: new Col<int>), b(c: new Col<bool>), f(c: new Col<String>), g(c: new Col<f64>), h(c: new Col<Char>) }
record State { row: Cells, two: Cells, n: String }
pub builder Sheet { column: [Decl min 1] }
fn declared(d: Decl) -> Col {
  return match d {
    .a(c) => c
    .b(c) => c
    .f(c) => c
    .g(c) => c
    .h(c) => c
  }
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    var two: Cells = []
    for d in p.column {
      match d {
        .a(c) => { row[c] = 7
          two[c] = 9 }
        .b(c) => { row[c] = true
          two[c] = false }
        .f(c) => { row[c] = \"s\"
          two[c] = \"r\" }
        .g(c) => { row[c] = 7.0
          two[c] = -1.5 }
        .h(c) => { row[c] = 'z'
          two[c] = 'a' }
      }
    }
    return State(row: row, two: two, n: \"\")
  }
  fn step(st: inout State, p: Sheet, ks: [int max 8]) {
    let cols = p.column.map(declared)
    var out = \"\"
    for i in ks {
      let c = cols[i]
      let a = st.row[c]
      let b = st.two[c]
      if a != none && b != none {
        out += \"{i}:{a == b}{a < b}{a <= b}{b < a}{a == a} [{a}]\"
      }
    }
    st.n = out
  }
  fn text(st: State, p: Sheet) -> String { return st.n }
}
";

const FORMS_PROGS: &str = "use \"m.bench\" { Sheet }
pub let a = Sheet().a(w).b(x).f(y).g(z).h(q)
";

/// Values of all five forms, stored, read untyped, compared by one name and printed: both engines
/// agree (the rig compares value and counts), and each form orders as its type does (`false` first).
#[test]
fn name_values_of_every_form_compare_alike_on_both_engines() {
    let got = drive(FORMS_PROGS, NUMS, "a", vec![vec![0, 1, 2, 3, 4]]);
    assert_eq!(got.len(), 1);
    let text = &got[0];
    for want in [
        "0:falsetruetruefalsetrue [7]",
        "1:falsefalsefalsetruetrue [true]",
        "2:falsefalsefalsetruetrue [s]",
        "3:falsefalsefalsetruetrue [7]",
        "4:falsefalsefalsetruetrue [z]",
    ] {
        assert!(text.contains(want), "{want} in {text}");
    }
}

/// `[typed.value]`, `[num.compare-types]`: values of two different types are never compared. The
/// checker refuses comparing two `Col.Value`s read by two names (their forms may differ), and the
/// engines' shared code holds an `int` and an `f64` of one value unequal and unordered.
#[test]
fn mixed_form_name_values_are_never_compared() {
    let module = NUMS.replace(
        "let a = st.row[c]\n      let b = st.two[c]",
        "let a = st.row[c]\n      let b = st.row[cols[0]]",
    );
    let ck = bench_check::check(
        "main.bench",
        &format!("bench 1\n{FORMS_PROGS}\n"),
        &bench_check::MemorySources::new().with_file("m.bench", &format!("bench 1\n{module}\n")),
    );
    assert!(
        ck.codes().contains(&bench_check::codes::BAD_OPERAND),
        "{:?}",
        ck.diagnostics
            .iter()
            .map(|d| d.diagnostic.message.clone())
            .collect::<Vec<_>>()
    );
    let (i, x) = (Val::Int(7), Val::F64(7.0));
    assert!(!bench_rt::val_eq(&i, &x) && !bench_rt::val_eq(&x, &i));
    assert!(!bench_rt::same_value_zero(&i, &x));
    assert_eq!(bench_rt::val_cmp(&i, &x), None);
    assert_eq!(bench_rt::val_cmp(&Val::Int(0), &Val::Bool(true)), None);
}

/// A kind that lists a type narrower than `int` (or `f32`) has no case in `<Name>.Value` for it:
/// lowering refuses it (as the README says) instead of handing back a program the verifier rejects.
#[test]
fn a_kind_listing_a_narrow_type_is_refused_not_mislowered() {
    let module = "name Col<T in int, u8, f32> shared
pub type Cells = [Col<T>: T]
pub union Decl { a(c: new Col<u8>), b(c: new Col<f32>) }
record State { row: Cells }
pub builder Sheet { column: [Decl min 1] }
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    for d in p.column {
      match d {
        .a(c) => { row[c] = u8(7) }
        .b(c) => { row[c] = f32(0.5) }
      }
    }
    return State(row: row)
  }
  fn step(st: inout State, p: Sheet, ks: [int max 4]) {}
  fn text(st: State, p: Sheet) -> String { return \"{st.row.count}\" }
}
";
    let progs = "use \"m.bench\" { Sheet }
pub let a = Sheet().a(w).b(x)
";
    let ck = bench_check::check(
        "main.bench",
        &format!("bench 1\n{progs}\n"),
        &bench_check::MemorySources::new().with_file("m.bench", &format!("bench 1\n{module}\n")),
    );
    assert!(
        ck.ok(),
        "{:?}",
        ck.diagnostics
            .iter()
            .map(|d| d.diagnostic.message.clone())
            .collect::<Vec<_>>()
    );
    let lowered = bench_ir::lower_program(&ck, "a", &["init"]);
    match lowered {
        Err(e) => assert!(!e.internal, "{e}"),
        Ok(p) => {
            let found = bench_ir::verify(&p);
            assert!(
                found.is_empty(),
                "lowered, but the verifier rejects it: {:?}",
                found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
            );
        }
    }
}

/// A builder value made by a function (`fn mk(k) -> B`): its lambdas capture the function's locals,
/// one case for the lambda and the capture in its fields, per Program. (Was refused with
/// "a lambda that no declaration holds".)
#[test]
fn lambdas_captured_in_a_function_building_the_builder_run_alike() {
    let progs = "use \"m.bench\" { Patch }
fn mk(k: f64, t: String) -> Patch { return Patch().title(t).curve((x) => x * k).more((x) => x + k) }
pub let a: Patch = mk(3.0, \"a\")
pub let c: Patch = mk(5.0, \"c\")
pub let b = Patch().title(\"b\").curve((x) => x - 1.0)
";
    let mut seen = Vec::new();
    for n in ["a", "c", "b"] {
        seen.push(drive(progs, FMOD, n, vec![vec![1, 2], vec![0]]));
    }
    assert_ne!(seen[0], seen[1], "the two captures differ");
}

const FMOD: &str = "name Op\nrecord State { level: f64 }
pub union Gate { open(k: int, f: (f64) -> int fails), shut }
pub builder Patch { title: String, curve: (f64) -> f64, more: [(f64) -> f64], tbl: [Op: (f64) -> f64], gates: [Gate] }
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [int max 4]) {
    for n in nudge {
      var y = p.curve(st.level + f64(n))
      for f in p.more { y += f(y) }
      for (k, f) in p.tbl { y += f(y) }
      for g in p.gates {
        match g {
          .open(k, f) => {
            match f(y) {
              .ok(v) => { y += f64(v + k) }
              .failed(e) => { y -= 1.0 }
            }
          }
          .shut => {}
        }
      }
      st.level = y
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.title} {st.level}\" }
}
";

/// Lambdas and functions by name in a list, a map, a union case (with a failing signature and a
/// capture-free case beside), two Programs of one file: both engines agree, counts and traps too.
#[test]
fn closures_in_many_places_agree_on_both_engines() {
    let progs = "use \"m.bench\" { Patch }
let z: f64 = 3.0
fn dbl(x: f64) -> f64 { return x * 2.0 }
fn chk(x: f64) -> int fails {
if x > 5.0 { fail(\"big\") }
return int(x)
}
pub let a = Patch().title(\"a\").curve(dbl).more((x) => x + z).more(dbl).more((x) => x + z)
  .tbl(p1, (x) => x * 2.0).tbl(q1, dbl)
  .open(k: 4, f: (x) => if x > 5.0 { fail(\"big\") } else { int(x) }).shut().open(k: 1, f: (x) => if x > 9.0 { fail(\"huge\") } else { int(x) }).open(k: 2, f: (x) => int(x))
pub let b = Patch().title(\"b\").curve((x) => x - 1.0).more((x) => x * x)
";
    for n in ["a", "b"] {
        let got = drive(progs, FMOD, n, vec![vec![1, 2], vec![3], vec![0, 0, 0, 2]]);
        assert_eq!(got.len(), 3, "{n}");
    }
}
