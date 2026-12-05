//! `[decide.value-write]`: a `<Name>.Value` written under an untyped name that carries another type
//! traps `name-type` in bench-eval. The lowered hook traps alike, at the same place, with the same
//! counts, for the Program it was lowered for.

#[path = "package_common/mod.rs"]
mod package_common;

use bench_rt::{Outcome, Val};
use package_common::*;

const COPY: &str = "name Col<T in f64, String> shared
pub type Cells = [Col<T>: T]
pub union Decl { number(c: new Col<f64>), text(c: new Col<String>) }
record State { row: Cells, n: int }
pub builder Sheet { column: [Decl min 1] }
fn declared(d: Decl) -> Col {
  return match d {
    .number(c) => c
    .text(c) => c
  }
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    for d in p.column {
      match d {
        .number(c) => { row[c] = 1.5 }
        .text(c) => { row[c] = \"a\" }
      }
    }
    return State(row: row, n: 0)
  }
  fn step(st: inout State, p: Sheet, copy: [int max 4]) {
    let cols = p.column.map(declared)
    for k in copy {
      let v = st.row[cols[k]]
      if v != none {
        st.row[cols[0]] = v
      }
      st.n += 1
    }
  }
  fn text(st: State, p: Sheet) -> String { return \"{st.n} {st.row.count}\" }
}
";

#[test]
fn a_value_written_under_a_name_of_another_type_traps_alike() {
    let progs = "use \"m.bench\" { Sheet }
pub let a = Sheet().number(x).text(label)
pub let b = Sheet().text(label).number(x)
";
    for name in ["a", "b"] {
        let mut rig = Rig::source(progs, &[("m.bench", COPY)]);
        rig.name = name.to_string();
        let p = rig.p();
        let Outcome::Value(st) = rig.run("init", vec![p.clone()]).outcome else {
            panic!("init failed")
        };
        let step = |rig: &mut Rig, ks: Vec<i64>| {
            let events = Val::List(std::rc::Rc::new(ks.into_iter().map(Val::Int).collect()));
            rig.try_run("step", vec![st.clone(), p.clone(), events])
        };
        // Copying column 0 onto itself fits its type; column 1's value does not fit column 0.
        assert!(step(&mut rig, vec![0, 0]).is_ok(), "{name}: same type");
        assert!(
            step(&mut rig, vec![1]).is_err(),
            "{name}: another type traps `name-type`"
        );
        assert!(step(&mut rig, vec![0, 1, 0]).is_err(), "{name}: the second copy traps");
    }
}
