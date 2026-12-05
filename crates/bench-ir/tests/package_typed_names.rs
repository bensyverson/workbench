//! A typed name's value (`<Name>.Value`, the per-entry `<T>` of `[<Name><T>: <T>]`): one IR union
//! per kind of name, transparent (the engine holds the payload), unwrapped where the checker knows
//! the entry's type and wrapped where a value is stored. Every run is on both engines, values and
//! counts compared directly.

#[path = "package_common/mod.rs"]
mod package_common;

use bench_rt::{Outcome, Val};
use package_common::*;

const MOD: &str = "name Col<T in f64, int, String, bool> shared
pub type Cells = [Col<T>: T]
pub union Decl { number(c: new Col<f64>), whole(c: new Col<int>), text(c: new Col<String>), flag(c: new Col<bool>) }
pub union Step { keep((Cells) -> bool), derive(c: new Col<T>, make: (Cells) -> T?) }
record State { rows: [Cells], note: String }
pub builder Sheet { column: [Decl min 1], step: [Step] }
fn fill(p: Sheet, k: int) -> Cells {
  var cells: Cells = []
  for d in p.column {
    match d {
      .number(c) => { cells[c] = 1.5 * f64(k) }
      .whole(c) => { cells[c] = k * 2 }
      .text(c) => { cells[c] = \"t{k}\" }
      .flag(c) => { cells[c] = k > 1 }
    }
  }
  return cells
}
fn declared(d: Decl) -> Col {
  return match d {
    .number(c) => c
    .whole(c) => c
    .text(c) => c
    .flag(c) => c
  }
}
fn names(p: Sheet) -> [Col] {
  return p.column.map(declared)
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var rows = [fill(p, 1), fill(p, 2), fill(p, 3)]
    for s in p.step {
      match s {
        .keep(test) => { rows = rows.filter(test) }
        .derive(c, make) => {
          var out: [Cells] = []
          for r in rows {
            var r2 = r
            r2.remove(c)
            let v = make(r)
            if v != none { r2[c] = v }
            out.push(r2)
          }
          rows = out
        }
      }
    }
    return State(rows: rows, note: \"\")
  }
  fn step(st: inout State, p: Sheet, drop: [int max 4]) {
    for k in drop {
      let r = fill(p, k)
      st.rows.push(r)
    }
    st.note = \"\"
    for r in st.rows {
      for c in names(p) {
        let v = r[c]
        if v != none {
          st.note += \"{v},\"
        }
      }
    }
  }
  fn text(st: State, p: Sheet) -> String {
    var out = st.note
    for d in p.column {
      match d {
        .number(c) => { for r in st.rows { out += \" n{r[c] ?? 0.0}\" } }
        .whole(c) => { for r in st.rows { out += \" w{(r[c] ?? 0) + 1}\" } }
        .text(c) => {
          for r in st.rows {
            let t = r[c] ?? \"-\"
            out += \" t\" + t
          }
        }
        .flag(c) => { for r in st.rows { out += \" f{r[c] == true}\" } }
      }
    }
    return out
  }
}
";

const PROGS: &str = "use \"m.bench\" { Sheet }
pub let a = Sheet().number(x).whole(n).text(label).flag(on)
  .keep((r) => unwrap(r[x], (u) => u > 2.0, else: false))
  .derive(d, make: (r) => unwrap(r[x], r[n], (u, k) => u * f64(k)))
  .derive(lab, make: (r) => r[label]?.slice(0, 1))
pub let b = Sheet().text(label).number(x)
";

fn run(program: &str) -> Vec<String> {
    let mut rig = Rig::source(PROGS, &[("m.bench", MOD)]);
    rig.name = program.to_string();
    let p = rig.p();
    let Outcome::Value(mut st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let mut out = Vec::new();
    for drop in [vec![], vec![4, 0], vec![-3]] {
        let events = Val::List(std::rc::Rc::new(drop.into_iter().map(Val::Int).collect()));
        st = rig
            .run("step", vec![st.clone(), p.clone(), events])
            .inouts
            .into_iter()
            .next()
            .expect("state");
        out.push(format!("{:?}", rig.run("text", vec![st.clone(), p.clone()]).outcome));
    }
    out
}

/// Cells of four types in one map: stored (wrapped), read by a typed name (unwrapped) and by an
/// untyped one (the union itself, printed as its payload).
#[test]
fn cells_of_several_types_read_and_stored_alike_on_both_engines() {
    let a = run("a");
    assert!(a[0].contains("3,4,t2,true,4.5,6,t3,true,"), "{}", a[0]);
    let b = run("b");
    assert!(b[0].contains("t1,1.5,"), "{}", b[0]);
}
