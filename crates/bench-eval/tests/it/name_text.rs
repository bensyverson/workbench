//! `<Name>(<text>)` for a kind a Program declares (`[dataname.from-text]`, `[settle.name-from-text]`):
//! the name the text spells in the Program being run, or `none`; no checked program reaches an
//! internal error.

use crate::build_common;

use build_common::outcome;

const KINDS: &str = "pub name Op
pub name Ch
record State { n: int }
pub name Col<T in f64, String>
pub builder Patch { op: [new Op], ch: [Ch: f64], col: [new Col<f64>] }
pub language Patch {
  fn init(p: Patch) -> State { return State(n: 0) }
  fn step(st: inout State, p: Patch) { st.n += 1 }
  fn text(st: State, p: Patch) -> String { return \"{st.n}\" }
}
";

fn files() -> &'static [(&'static str, &'static str)] {
    &[("k.bench", KINDS)]
}

#[test]
fn a_declared_name_is_found_by_its_text_in_the_program_that_declares_it() {
    assert_eq!(
        outcome(
            "use \"k.bench\" { Patch, Op, Ch }
pub let a = Patch().op(car).op(mod1).ch(left, 1.0)
fn look(p: Patch) -> String {
  let c = Op(\"car\") != none
  let z = Op(\"zz\") != none
  let l = Ch(\"left\") != none
  let x = Ch(\"car\") != none
  let m = Op(\"mod1\") != none
  return \"{c} {z} {l} {x} {m}\"
}
fn main() -> String { return look(a) }",
            files()
        ),
        "true false true false true"
    );
}

#[test]
fn another_programs_names_are_not_found() {
    assert_eq!(
        outcome(
            "use \"k.bench\" { Patch, Op }
pub let a = Patch().op(car)
pub let b = Patch().op(bass)
fn look(p: Patch) -> String {
  let c = Op(\"car\") != none
  let b = Op(\"bass\") != none
  return \"{c} {b}\"
}
fn main() -> String { return look(a) + \"/\" + look(b) }",
            files()
        ),
        "true false/false true"
    );
}

#[test]
fn a_typed_kind_and_the_wrong_kind_are_looked_up_by_their_own_kind() {
    assert_eq!(
        outcome(
            "use \"k.bench\" { Patch, Op, Col }
pub let a = Patch().col(price).op(car)
fn look(p: Patch) -> String {
  let c = Col(\"price\") != none
  let d = Col(\"car\") != none
  let e = Op(\"price\") != none
  return \"{c} {d} {e}\"
}
fn main() -> String { return look(a) }",
            files()
        ),
        "true false false"
    );
}
