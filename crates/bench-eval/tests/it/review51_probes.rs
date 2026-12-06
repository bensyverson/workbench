//! rev51-mod: probes of commits 9d38aa32 and 675c8de9 (build time). Each asserts what MODULES.md says.

use crate::build_common;

use build_common::outcome;

const ALIASED: &str = "type Maybe = String?
pub builder B { m: Maybe, n: int = 1 }
pub language B {}
";

/// A required field whose type is an alias of an optional is called with `none` and read: the
/// field holds a legitimate `none`, so reading it is no `unset`.
#[test]
fn unset_on_legit_none_after_alias() {
    let r = outcome(
        "use \"b.bench\" { B }
pub let p = B().m(none)
fn main() -> String {
  if p.m == none {
    return \"none\"
  }
  return \"some\"
}",
        &[("b.bench", ALIASED)],
    );
    assert_eq!(r, "none");
}

/// The documented hole: a read through a helper traps `unset` at build, not Internal.
#[test]
fn unset_through_helper_traps() {
    let r = outcome(
        "use \"b.bench\" { B, grow }
pub let p = B().grow().m(\"x\")
fn main() -> String { return \"ok\" }",
        &[(
            "b.bench",
            "pub builder B { m: String, n: int = 1 }
pub language B {}
fn mm(p: B) -> String { return p.m }
pub fn grow(p: B) -> B { return p.with(n: mm(p).chars.count) }
",
        )],
    );
    assert!(r.starts_with("trap:unset@"), "{r}");
}

/// A step function reading a required field of a finished builder it was given as a second
/// argument is fine at run time (the checker refuses it: see the check probe).
#[test]
fn unset_second_builder_is_set() {
    let r = outcome(
        "use \"b.bench\" { B, like }
pub let base = B().m(\"abc\")
pub let p = B().m(\"x\").like(base)
fn main() -> String { return \"{p.n}\" }",
        &[(
            "b.bench",
            "pub builder B { m: String, n: int = 1 }
pub language B {}
fn mm(o: B) -> String { return o.m }
pub fn like(p: B, o: B) -> B { return p.with(n: mm(o).chars.count) }
",
        )],
    );
    assert_eq!(r, "3");
}

const COLUMNS: &str = "name Col<T in f64, String>
type Row = [Col<T>: T]
union Step { make([Col<T>: (Row) -> T]) }
pub builder Table { step: [Step] }
pub fn move(p: Table) -> String {
  var row: Row = []
  var names: [Col] = []
  for s in p.step {
    match s {
      .make(made) => {
        for (c, f) in made {
          row[c] = f(row)
          names.push(c)
        }
      }
    }
  }
  let a = names[0]
  let b = names[1]
  if row[a] != none { row[b] = row[a] }
  if row[b] != none { return \"{row[b]}\" }
  return \"\"
}
pub language Table {}
";

/// Another Program declares `label` as an f64; the f64 written under this Program's String `label`
/// still traps `name-type` (`[decide.value-write]`): the check is by the Program the written builder
/// value belongs to, not by every Program that declares the text.
#[test]
fn name_type_traps_across_programs() {
    let r = outcome(
        "use \"cols.bench\" { Table, move }
pub let t = Table().make([price: (r) => 2.5]).make([label: (r) => \"x\"])
pub let other = Table().make([label: (r) => 1.5])
fn main() -> String { return move(t) }",
        &[("cols.bench", COLUMNS)],
    );
    assert_eq!(r, "trap:name-type@cols.bench:20");
}

/// The same text declared with other types elsewhere does not make this Program's own right
/// write trap, whichever Program runs first.
#[test]
fn name_type_each_program_keeps_its_own_type() {
    let r = outcome(
        "use \"cols.bench\" { Table, move }
pub let other = Table().make([label: (r) => 1.5])
pub let t = Table().make([label: (r) => \"x\"]).make([tag: (r) => \"y\"])
fn main() -> String { return move(t) }",
        &[("cols.bench", COLUMNS)],
    );
    assert_eq!(r, "x");
}

const SITEMOD: &str = "name Op
union Problem { bad(at: Site) }
pub builder S { n: int, ops: [Op: f64] }
fn mk() -> S { return S().n(1) }
pub language S {
  fn check(p: S) -> [Problem] {
    let q = mk()
    return [.bad(at: site(q))]
  }
}
";

/// A chain made inside `check` (build time, but after the top-level lets) gets no site; a
/// Problem at it must still build to a Problem, not Internal or a panic.
#[test]
fn site_of_chain_made_in_check() {
    let r = outcome(
        "use \"s.bench\" { S }
pub let p = S().n(2)
fn main() -> String { return \"ok\" }",
        &[("s.bench", SITEMOD)],
    );
    eprintln!("SITEOUT {r}");
    assert!(!r.starts_with("error:"), "{r}");
}

/// A chain made by a step function at build time keeps a site (it runs while `building`).
#[test]
fn site_in_step_function_at_build() {
    let r = outcome(
        "use \"s2.bench\" { S, extra }
pub let p = S().n(2).extra()
fn main() -> String { return \"ok\" }",
        &[(
            "s2.bench",
            "name Op
union Problem { bad(at: Site) }
pub builder S { n: int, ops: [Op: f64] }
pub fn extra(p: S) -> S { return p.with(n: 3) }
pub language S {
  fn check(p: S) -> [Problem] { return [.bad(at: site(p))] }
}
",
        )],
    );
    eprintln!("SITEOUT2 {r}");
    assert!(r.starts_with("problems:"), "{r}");
}
