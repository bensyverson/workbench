//! Probes from the independent review of 406ee631 (rev51c): `enter_program` picks the Program a
//! running function writes names under.

mod build_common;

use build_common::outcome;

/// `both` is handed `p` (Program `t`, label: String) and a list holding `other` (label: f64).
/// `each` is handed only the list, so no builder value is among its arguments directly and it keeps
/// the caller's Program (`t`); the write it makes is `other`'s own and right, and is checked
/// against `t`'s String.
const LISTED: &str = "name Col<T in f64, String>
type Row = [Col<T>: T]
union Step { make([Col<T>: (Row) -> T]) }
pub builder Table { step: [Step] }
fn each(ts: [Table], row: inout Row) {
  var names: [Col] = []
  for t in ts {
    for s in t.step {
      match s {
        .make(made) => { for (c, f) in made { row[c] = f(row)\n          names.push(c) } }
      }
    }
  }
  let a = names[0]
  if row[a] != none { row[a] = row[a] }
}
pub fn both(p: Table, rest: [Table]) -> String {
  var row: Row = []
  each(rest, &row)
  return \"ok\"
}
pub language Table {}
";

#[test]
#[ignore = "red probe: 0uVQGw"]
fn red_probe_enter_program_inherits_a_foreign_program_through_a_list() {
    let r = outcome(
        "use \"cols.bench\" { Table, both }
pub let t = Table().make([label: (r) => \"x\"])
pub let other = Table().make([label: (r) => 1.5])
fn main() -> String { return both(t, [other]) }",
        &[("cols.bench", LISTED)],
    );
    assert_eq!(r, "ok");
}
