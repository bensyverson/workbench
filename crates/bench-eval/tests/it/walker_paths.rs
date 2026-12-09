//! The tree walker's shortcuts (project/2026-12-09-tree-walker-speed.md): a member or index read
//! whose operands are paths of locals reads them in place (`Machine::path_ref`), and an
//! assignment to a local or a field of one stores in place, moving the old value out for a
//! compound operator (`Machine::assign_local`). Each case here is one a shortcut could get wrong
//! (a shared value changed through another name, a trap skipped, a param read stale), with the
//! value the ordinary path gives.

use crate::common::show;
use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, Rec, Val};
use std::rc::Rc;

#[test]
fn a_field_path_of_locals_reads_the_innermost_field() {
    let src = "record B { c: int }\nrecord A { b: B, n: int }\n\
               fn main() -> int { let a = A(b: B(c: 3), n: 4)\nlet t = (a, 5)\nreturn a.b.c * 100 + (a).n * 10 + t.1 }";
    assert_eq!(show(src), "345");
}

#[test]
fn a_none_field_on_the_path_takes_the_ordinary_read() {
    let src = "record B { c: int }\nrecord A { b: B? }\n\
               fn main() -> int { let a = A(b: none)\nlet x = a.b?.c\nreturn x ?? 7 }";
    assert_eq!(show(src), "7");
}

#[test]
fn an_index_of_locals_reads_in_place_and_still_traps_out_of_range() {
    let ok = "fn main() -> int { let xs = [10, 20, 30]\nlet i = 2\nreturn xs[i] }";
    assert_eq!(show(ok), "30");
    let bad = "fn main() -> int { let xs = [10, 20, 30]\nlet i = 3\nreturn xs[i] }";
    assert_eq!(show(bad), "trap:index");
}

#[test]
fn a_map_index_of_locals_gives_none_for_a_missing_key() {
    let src = "fn main() -> int { let m: [String: int] = [\"a\": 1]\nlet k = \"b\"\nlet j = \"a\"\nreturn (m[k] ?? 5) * 10 + (m[j] ?? 0) }";
    assert_eq!(show(src), "51");
}

#[test]
fn a_compound_assignment_does_not_change_a_string_shared_with_another_local() {
    let src = "fn main() -> String { var a = \"x\"\nlet b = a\na += \"y\"\nreturn b + \"|\" + a }";
    assert_eq!(show(src), "\"x|xy\"");
}

#[test]
fn a_compound_assignment_does_not_change_a_list_shared_with_another_local() {
    let src = "fn main() -> int { var xs = [1]\nlet ys = xs\nxs += [2, 3]\nreturn ys.count * 10 + xs.count }";
    assert_eq!(show(src), "13");
}

#[test]
fn a_field_assignment_does_not_change_a_record_shared_with_another_local() {
    let src = "record P { x: int }\n\
               fn main() -> int { var p = P(x: 1)\nlet q = p\np.x += 1\np.x = p.x * 3\nreturn q.x * 10 + p.x }";
    assert_eq!(show(src), "16");
}

#[test]
fn the_assigned_value_runs_before_the_store_and_may_change_the_target() {
    let src = "record P { x: int }\nfn bump(p: inout P) -> int {\n  p.x += 100\n  return 1\n}\n\
               fn main() -> int { var p = P(x: 1)\np.x += bump(&p)\nreturn p.x }";
    assert_eq!(show(src), "102");
}

#[test]
fn a_compound_assignment_that_overflows_still_traps() {
    let local = "fn main() -> u8 { var x: u8 = 250\nx += 10\nreturn x }";
    assert_eq!(show(local), "trap:overflow");
    let field = "record P { x: u8 }\nfn main() -> u8 { var p = P(x: 250)\np.x += 10\nreturn p.x }";
    assert_eq!(show(field), "trap:overflow");
}

#[test]
fn a_compound_string_assignment_charges_the_cells_it_adds() {
    let src = "bench 1\nfn main() -> String { var s = \"ab\"\nfor i in 0 ..< 3 {\n  s += \"cd\"\n}\nreturn s }\n";
    let ck = check_source(src);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut p = Program::new(&ck, Budget::default()).unwrap();
    let r = p.call("main", Vec::new());
    assert!(
        matches!(r, Ok(Outcome::Value(Val::Str(ref s))) if s.as_str() == "abcdcdcd"),
        "{r:?}"
    );
    let c = p.counts();
    // the call of `main` and three passes; two cells for each `cd` added
    assert_eq!((c.steps, c.cells), (4, 6));
}

#[test]
fn a_param_reached_through_a_local_record_reads_the_value_set_last() {
    let src = "bench 1\nlet boost = param(10, in: 0...100)\nrecord Cfg { speed: Param<int> }\n\
               let cfg: Cfg = Cfg(speed: boost)\nfn get() -> int { let c = cfg\nreturn c.speed.value }\n";
    let ck = check_source(src);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut p = Program::new(&ck, Budget::default()).unwrap();
    let d = ck.const_order[0];
    let Some(Val::Record(old)) = p.constant_value(d) else {
        panic!("boost is a Param record")
    };
    let new = Val::Record(Rc::new(Rec {
        decl: old.decl,
        index: 0,
        fields: vec![Val::Int(42)],
    }));
    assert!(p.set_param(d, new));
    assert!(matches!(p.call("get", Vec::new()), Ok(Outcome::Value(Val::Int(42)))));
}
