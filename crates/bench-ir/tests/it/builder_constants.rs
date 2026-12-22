//! A builder-typed top-level `let` (`pub let p = B().t(1)`) is build-time data: a constant of the
//! builder's record type. Its hidden parts (the Program's name, the chain's site, the field sites)
//! are bench-eval's own bookkeeping and are dropped; the IR record holds the declared fields
//! (`project/2026-12-04-bench-ir-design.md`, leaf hIdrAC). Lowering never ends in an internal
//! error for a checked program, and the engines agree on what the constant holds.

use crate::run_common;

use run_common::*;

const DECLS: &str = "pub builder B { t: [int], k: int?, m: [String: int] }
record St { n: int }
pub language B {
  fn init(p: B) -> St { return St(n: 1) }
}
pub let p = B().t(1).t(2).k(7).m(a, 3)
pub let q = B()
";

fn agrees(body: &str) -> String {
    let src = format!("{DECLS}{body}");
    let c = checked(&src);
    let pr = lowered(&c, "main").unwrap_or_else(|e| panic!("does not lower: {e}\n{src}"));
    let (t, i) = (
        tree(&c, "main", Vec::new(), Default::default()),
        ir(&c, &pr, "main", Vec::new(), Default::default()),
    );
    assert!(agree(&t, &i), "tree {}\nir   {}\n{src}", account(&t), account(&i));
    account(&i)
}

#[test]
fn a_builder_let_lowers_and_its_fields_read() {
    let a = agrees("fn main() -> ([int], int?, [String: int]) { return (p.t, p.k, p.m) }\n");
    assert!(a.contains("[1, 2]") && a.contains("7") && a.contains("\"a\": 3"), "{a}");
}

#[test]
fn an_unset_builder_let_holds_its_empty_fields() {
    let a = agrees("fn main() -> ([int], int?) { return (q.t, q.k) }\n");
    assert!(a.contains("([], none)"), "{a}");
}

#[test]
fn a_builder_let_with_a_changed_copy_agrees() {
    agrees("fn main() -> int { return p.with(k: 9).k ?? 0 }\n");
}

/// A chain the run would make (rung 4c's leg wrote one in a helper of `init`): the refusal names the form and the way
/// out, and is a gap an author can meet, not a fault of the kit.
#[test]
fn a_builder_made_while_the_program_plays_is_refused_by_name() {
    for made in ["Lamp()", "Lamp().size(n)"] {
        let src = format!(
            "bench 1\npub builder Lamp {{ size: f64 = 1.0 }}\nfn lampOf(n: f64) -> Lamp {{\n  return {made}\n}}\n\
             fn main() -> f64 {{\n  return lampOf(2.0).size\n}}\n"
        );
        let c = bench_check::check_source(&src);
        assert!(c.ok(), "{:?}", c.diagnostics);
        let e = bench_ir::lower(&c, &["main"]).expect_err("a builder's steps have no form in the IR");
        assert!(!e.internal, "{e}");
        assert!(
            e.message
                .contains("a builder value made while the Program plays (`Lamp()"),
            "{e}"
        );
        assert!(
            e.message.contains("top-level `let`") && e.message.contains("`record`"),
            "{e}"
        );
    }
}
