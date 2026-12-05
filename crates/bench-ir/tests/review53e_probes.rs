//! rev53e's probes of c05bc275 (closure unions, typed name values). Each runs on both engines.

#[path = "package_common/mod.rs"]
mod package_common;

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

/// Names that list several int widths, f32 and f64: stored, read untyped, compared, printed.
const NUMS: &str = "name Col<T in int, f64, Char, bool, String> shared
pub type Cells = [Col<T>: T]
pub union Decl { a(c: new Col<int>), b(c: new Col<bool>), f(c: new Col<String>), g(c: new Col<f64>), h(c: new Col<Char>) }
record State { row: Cells, n: String }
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
    for d in p.column {
      match d {
        .a(c) => { row[c] = 7 }
        .b(c) => { row[c] = true }
        .f(c) => { row[c] = \"s\" }
        .g(c) => { row[c] = 7.0 }
        .h(c) => { row[c] = 'z' }
      }
    }
    return State(row: row, n: \"\")
  }
  fn step(st: inout State, p: Sheet, ks: [int max 8]) {
    let cols = p.column.map(declared)
    var out = \"\"
    for i in ks {
      for j in ks {
        let a = st.row[cols[i]]
        let b = st.row[cols[j]]
        if a != none && b != none {
          out += \"{i}{j}:{a == b}{a < b}{a <= b} \"
        }
      }
      let v = st.row[cols[i]]
      if v != none { out += \"[{v}]\" }
    }
    st.n = out
  }
  fn text(st: State, p: Sheet) -> String { return st.n }
}
";

const FORMS_PROGS: &str = "use \"m.bench\" { Sheet }
pub let a = Sheet().a(w).b(x).f(y).g(z).h(q)
";

/// Values of all five forms, stored, read untyped, compared pairwise and printed: both engines
/// agree (the rig compares value and counts).
#[test]
fn name_values_of_every_form_compare_alike_on_both_engines() {
    let got = drive(FORMS_PROGS, NUMS, "a", vec![vec![0, 1, 2, 3, 4]]);
    assert_eq!(got.len(), 1);
}

/// `[typed.value]`: values of two different types are never equal and order by the listing order
/// (`int` before `f64`). bench-rt's `eq_one` and `val_cmp` compare an `Int` with an `F64` by
/// magnitude, and mixed forms of other kinds do not order at all, in both engines (the shared code).
/// Not a disagreement between engines; a deviation from MODULES.md, so it stays ignored.
#[test]
#[ignore = "red probe for the typed-value mixed-form equality and order"]
fn red_probe_mixed_form_name_values_never_equal_and_order_by_listing() {
    let got = drive(FORMS_PROGS, NUMS, "a", vec![vec![0, 1, 2, 3, 4]]);
    let text = &got[0];
    // i = 0 (int 7), j = 3 (f64 7.0): not equal, int < f64.
    assert!(text.contains("03:falsetruetrue"), "{text}");
    // i = 0 (int), j = 1 (bool): int listed before bool.
    assert!(text.contains("01:falsetruetrue"), "{text}");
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
