//! Programs of several files, and performance promises that a slow implementation would break.

use crate::common;

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Outcome, Program, Val};

#[test]
fn a_function_constant_and_record_from_another_file_run() {
    let files = MemorySources::new().with_file(
        "lib.bench",
        "bench 1\npub record P { x: int, y: int = 3 }\npub let K: int = 10\npub fn double(p: P, by: int = 2) -> int { return (p.x + p.y) * by + K }\n",
    );
    let main = "bench 1\nuse \"lib.bench\" { P, double, K }\nfn main() -> (int, int, int) { let p = P(x: 1)\nreturn (double(p), double(p, 3), K) }\n";
    let c = check("main.bench", main, &files);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::new(&c, Budget::default()).expect("new");
    match p.call("main", vec![]) {
        Ok(Outcome::Value(v)) => assert_eq!(v.show(), "(18, 22, 10)"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_qualified_name_runs() {
    let files = MemorySources::new().with_file("lib.bench", "bench 1\npub fn inc(x: int) -> int { return x + 1 }\n");
    let main = "bench 1\nuse \"lib.bench\"\nfn main() -> int { return lib.inc(1) }\n";
    let c = check("main.bench", main, &files);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::new(&c, Budget::default()).expect("new");
    match p.call("main", vec![]) {
        Ok(Outcome::Value(Val::Int(2))) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn pushing_in_a_loop_does_not_copy_the_list_each_time() {
    // 50,000 pushes: a copy per push would be over a billion item copies.
    let src = "fn main() -> int { var xs: [int] = []\nfor i in 0 ..< 50000 { xs.push(i) }\nreturn xs.count }";
    assert_eq!(common::show(src), "50000");
}

#[test]
fn an_inout_list_is_changed_in_place_not_copied() {
    let src = "fn add(xs: inout [int], x: int) { xs.push(x) }\nfn main() -> int { var xs: [int] = []\nfor i in 0 ..< 50000 { add(&xs, i) }\nreturn xs.count }";
    assert_eq!(common::show(src), "50000");
}

#[test]
fn element_stores_do_not_copy_the_list_each_time() {
    let src = "fn main() -> int { var xs = List(20000, (i) => i)\nfor i in 0 ..< 20000 { xs[i] = xs[i] + 1 }\nreturn xs[19999] }";
    assert_eq!(common::show(src), "20000");
}
