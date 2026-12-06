//! Recursive (boxed) types on the LIR engine against bench-eval: making, matching, field reads,
//! place writes through boxes and the codec, each with value, trap and counts, and with each budget
//! cut one short (`same_program`); then a 100,000-deep value on a 256 KiB thread.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, Val};
use lir_common::*;
use run_common::lowered;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

#[test]
fn a_recursive_union_is_built_matched_and_returned() {
    for src in [
        // build, then sum through recursion
        "union L { nil, cons(h: int, t: L) }\nfn build(n: int) -> L { var l: L = .nil\nfor i in 0 ..< n { l = .cons(h: i, t: l) }\nreturn l }\nfn sum(l: L) -> int { match l {\n.nil => { return 0 }\n.cons(h, t) => { return h + sum(t) }\n} }\nfn main() -> int { return sum(build(10)) }",
        // returned whole
        "union L { nil, cons(h: int, t: L) }\nfn main() -> L { return .cons(h: 1, t: .cons(h: 2, t: .nil)) }",
        // IsCase through a box (an `if` on a case test) is not in the language: match with default
        "union L { nil, cons(h: int, t: L) }\nfn len(l: L) -> int { var n = 0\nvar cur = l\nwhile true { match cur {\n.nil => { return n }\n.cons(h, t) => { n += 1\ncur = t }\n} }\nreturn -1 }\nfn main() -> int { return len(.cons(h: 1, t: .cons(h: 2, t: .cons(h: 3, t: .nil)))) }",
    ] {
        same(src);
    }
}

#[test]
fn a_recursive_record_reads_fields_and_writes_places_through_boxes() {
    for src in [
        // a record holding itself through an optional
        "record N { v: int, next: N? }\nfn main() -> int { let a = N(v: 1, next: none)\nlet b = N(v: 2, next: a)\nreturn b.v }",
        "record N { v: int, next: N? }\nfn main() -> N { let a = N(v: 1, next: none)\nvar b = N(v: 2, next: a)\nb.v = 5\nreturn b }",
        "record N { v: int, next: N? }\nfn main() -> int { let a = N(v: 1, next: none)\nlet b = N(v: 2, next: a)\nif b.next != none { return b.next.v }\nreturn 0 }",
        // a field write through two boxes
        "record N { v: int, next: N? }\nfn main() -> N { var c = N(v: 3, next: N(v: 2, next: N(v: 1, next: none)))\nif c.next != none { if c.next.next != none { c.next.next.v = 9 } }\nreturn c }",
        // a copy is unaffected by a change to the original
        "record N { v: int, next: N? }\nfn main() -> (N, N) { let a = N(v: 1, next: N(v: 2, next: none))\nvar b = a\nif b.next != none { b.next.v = 7 }\nreturn (a, b) }",
    ] {
        same(src);
    }
}

#[test]
fn a_tree_in_a_list_in_a_union() {
    for src in [
        "union T { leaf(n: int), node(kids: [T]) }\nfn size(t: T) -> int { match t {\n.leaf(n) => { return 1 }\n.node(kids) => { var s = 1\nfor k in kids { s += size(k) }\nreturn s }\n} }\nfn main() -> int { return size(.node(kids: [.leaf(n: 1), .node(kids: [.leaf(n: 2), .leaf(n: 3)])])) }",
        "union T { leaf(n: int), node(l: T, r: T) }\nfn depth(t: T) -> int { match t {\n.leaf(n) => { return 0 }\n.node(l, r) => { let a = depth(l)\nlet b = depth(r)\nif a > b { return a + 1 }\nreturn b + 1 }\n} }\nfn mk(n: int) -> T { if n == 0 { return .leaf(n: 0) }\nreturn .node(l: mk(n - 1), r: mk(n - 1)) }\nfn main() -> int { return depth(mk(6)) }",
    ] {
        same(src);
    }
}

#[test]
fn a_boxed_value_in_a_constant_and_in_a_list() {
    for src in [
        "union L { nil, cons(h: int, t: L) }\nlet k: L = .cons(h: 1, t: .cons(h: 2, t: .nil))\nfn main() -> L { return k }",
        "union L { nil, cons(h: int, t: L) }\nfn main() -> [L] { var xs: [L] = []\nxs.push(.nil)\nxs.push(.cons(h: 1, t: .nil))\nxs[0] = .cons(h: 2, t: xs[1])\nreturn xs }",
    ] {
        same(src);
    }
}

#[test]
fn the_budgets_cut_one_short_inside_boxed_code() {
    same(
        "union L { nil, cons(h: int, t: L) }\nfn build(n: int) -> L { var l: L = .nil\nfor i in 0 ..< n { l = .cons(h: i, t: l) }\nreturn l }\nfn main() -> L { return build(20) }",
    );
}

/// Runs `main` of `src` on the LIR engine and gives the value and the copies `Unique` made.
fn copies_of(src: &str) -> (Val, u32) {
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiled").with_checked(&c);
    let run = e.execute("main", Vec::new(), B);
    assert_eq!(e.live_blocks(), Some(0), "{src}");
    let Ok(Outcome::Value(v)) = run.result else {
        panic!("{src}: {:?}", run.result)
    };
    (v, e.copies())
}

const CHAIN: &str = "record N { v: int, next: N? }\nfn mk(i: int) -> N { return N(v: i, next: N(v: i + 1, next: N(v: i + 2, next: none))) }\n";

#[test]
fn a_change_through_a_shared_box_chain_copies_each_box_on_the_path_once() {
    let shared = format!(
        "{CHAIN}fn main() -> (N, N) {{ let a = mk(1)\nvar b = a\nif b.next != none {{ if b.next.next != none {{ b.next.next.v = 9 }} }}\nreturn (a, b) }}"
    );
    let (_, copies) = copies_of(&shared);
    assert_eq!(copies, 3, "b's box, its next box and the one after that: once each");
    // Held once: changed where it lies.
    let alone = format!(
        "{CHAIN}fn main() -> N {{ var b = mk(1)\nif b.next != none {{ if b.next.next != none {{ b.next.next.v = 9 }} }}\nreturn b }}"
    );
    let (_, copies) = copies_of(&alone);
    assert_eq!(copies, 0, "nothing shared: nothing copied");
    // Only the shared part of a path is copied: the head is held once, the tail is shared.
    let tail = format!(
        "{CHAIN}fn main() -> (N, N) {{ let t = mk(5)\nvar b = N(v: 0, next: t)\nif b.next != none {{ b.next.v = 9 }}\nreturn (b, t) }}"
    );
    let (_, copies) = copies_of(&tail);
    assert_eq!(copies, 1, "only the shared box copies");
}

fn deep_program() -> (bench_check::Checked, bench_ir::Program) {
    let src = "bench 1\nunion L { nil, cons(h: int, t: L) }\nfn build(n: int) -> L { var l: L = .nil\nfor i in 0 ..< n { l = .cons(h: i, t: l) }\nreturn l }\nfn len(l: L) -> int { var n = 0\nvar cur = l\nwhile true { match cur {\n.nil => { return n }\n.cons(h, t) => { n += 1\ncur = t }\n} }\nreturn -1 }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = bench_ir::lower(&c, &["build", "len"]).expect("lowers");
    (c, p)
}

/// The number of `cons` cells of a list value, walked without recursion.
fn cons_cells(v: &Val) -> usize {
    let (mut n, mut cur) = (0, v.clone());
    while let Val::Case(r) = &cur {
        if r.index == 0 {
            break;
        }
        n += 1;
        let next = r.fields[1].clone();
        cur = next;
    }
    n
}

#[test]
fn a_100000_deep_boxed_value_crosses_the_codec_both_ways_and_drops_on_a_256_kib_stack() {
    let out = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            let (c, p) = deep_program();
            let big = Budget {
                steps: 100_000_000,
                depth: 100,
                cells: 100_000_000,
            };
            let mut e = LirEngine::new(&p, &["build", "len"])
                .expect("compiled")
                .with_checked(&c);
            let built = e.execute("build", vec![Val::Int(100_000)], big);
            assert_eq!(e.live_blocks(), Some(0), "built and read out");
            let Ok(Outcome::Value(v)) = built.result else {
                panic!("build: {:?}", built.result)
            };
            let cells = cons_cells(&v);
            // Back in, as an argument; the wrapper drops the copy it was given.
            let counted = e.execute("len", vec![v], big);
            assert_eq!(e.live_blocks(), Some(0), "passed in and dropped");
            let Ok(Outcome::Value(Val::Int(n))) = counted.result else {
                panic!("len: {:?}", counted.result)
            };
            (cells, n)
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(out, (100_000, 100_000));
}

#[test]
fn temporaries_inout_boxes_and_bridged_primitives_over_boxes() {
    for src in [
        // a field read of an owned temporary box
        "record N { v: int, next: N? }\nfn mk(i: int) -> N { return N(v: i, next: N(v: i + 1, next: none)) }\nfn main() -> int { return mk(4).v + mk(5).v }\nfn two() -> N? { return mk(5).next }",
        // an inout box changed in a callee, the caller's copy untouched
        "record N { v: int, next: N? }\nfn bump(n: inout N) { n.v += 1\nif n.next != none { n.next.v += 10 } }\nfn main() -> (N, N) { let a = N(v: 1, next: N(v: 2, next: none))\nvar b = a\nbump(&b)\nbump(&b)\nreturn (a, b) }",
        // a boxed value as a list item, matched in a for loop
        "union L { nil, cons(h: int, t: L) }\nfn main() -> int { let xs: [L] = [.nil, .cons(h: 4, t: .nil), .cons(h: 5, t: .cons(h: 6, t: .nil))]\nvar s = 0\nfor x in xs { match x {\n.nil => { s += 100 }\n.cons(h, t) => { s += h }\n} }\nreturn s }",
        // a primitive that goes through the bridge, given a box in a list
        "union L { nil, cons(h: int, t: L) }\nfn main() -> [L] { let xs: [L] = [.nil, .cons(h: 4, t: .nil)]\nreturn xs.reversed() }",
    ] {
        same(src);
    }
}
