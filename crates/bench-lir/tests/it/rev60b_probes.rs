//! rev60b's probes of unique-loops: programs whose result differs from bench-eval's if a hoisted
//! uniqueness test leaves a list shared inside the loop.

use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn agrees(src: &str) {
    if let Err(e) = parity_passes(src, B, &bench_lir::pass::default_pipeline()) {
        panic!("{src}\n  after {}: {}", e.pass, e.detail);
    }
}

const SHAPES: &[&str] = &[
    "fn main() -> [f64] { var xs: [f64] = [1.0, 2.0]\nfor v in xs { xs[0] += v\nxs[1] = v }\nreturn xs }",
    "fn main() -> ([f64], [f64]) { var xs: [f64] = [1.0, 2.0]\nvar ys = xs\nfor v in xs { ys[0] += v\nxs[1] += v }\nreturn (xs, ys) }",
    "fn main() -> [f64] { var xs: [f64] = [1.0, 2.0, 3.0]\nfor i in 0 ..< 3 { for v in xs { xs[i] += v } }\nreturn xs }",
    "fn main() -> [f64] { var xs: [f64] = [1.0, 2.0, 3.0]\nfor i in 0 ..< 3 { xs[i] += 1.0\nfor v in xs { xs[i] += v } }\nreturn xs }",
    // a list stored in a map, then written
    "fn main() -> ([f64], [String: [f64]]) { var xs: [f64] = [1.0, 2.0]\nvar m: [String: [f64]] = []\nfor i in 0 ..< 4 { m[\"k{i}\"] = xs\nxs[0] += 1.0 }\nreturn (xs, m) }",
    // pushed into a list of lists
    "fn main() -> ([f64], [[f64]]) { var xs: [f64] = [1.0, 2.0]\nvar all: [[f64]] = []\nfor i in 0 ..< 4 { all.push(xs)\nxs[0] += 1.0 }\nreturn (xs, all) }",
    // tuple
    "fn main() -> ([f64], [([f64], int)]) { var xs: [f64] = [1.0, 2.0]\nvar all: [([f64], int)] = []\nfor i in 0 ..< 4 { all.push((xs, i))\nxs[0] += 1.0 }\nreturn (xs, all) }",
    // swap of two lists
    "fn main() -> ([f64], [f64]) { var a: [f64] = [1.0, 2.0]\nvar b: [f64] = [5.0, 6.0]\nfor i in 0 ..< 5 { a[0] += 1.0\nlet t = a\na = b\nb = t }\nreturn (a, b) }",
    // previous iteration kept at the end of the pass
    "fn main() -> ([f64], [f64]) { var xs: [f64] = [1.0, 2.0]\nvar prev: [f64] = []\nfor i in 0 ..< 5 { xs[0] += 1.0\nprev = xs }\nreturn (xs, prev) }",
    // previous iteration kept at the start of the pass
    "fn main() -> ([f64], [f64]) { var xs: [f64] = [1.0, 2.0]\nvar prev: [f64] = []\nfor i in 0 ..< 5 { prev = xs\nxs[0] += 1.0 }\nreturn (xs, prev) }",
    // record field list, shared on a later pass through a field read
    "record R { items: [f64], n: int }\nfn f(r: inout R, k: inout [f64]) { for i in 0 ..< 6 { if i == 3 { k = r.items }\nr.items[i % 2] += 1.0 } }\nfn main() -> (R, [f64]) { var r = R(items: [1.0, 2.0], n: 1)\nvar s: [f64] = []\nf(&r, &s)\nreturn (r, s) }",
    // record field read every pass
    "record R { items: [f64] }\nfn main() -> (R, [f64]) { var r = R(items: [1.0, 2.0])\nvar s: [f64] = []\nfor i in 0 ..< 6 { s = r.items\nr.items[i % 2] += 1.0 }\nreturn (r, s) }",
    // list of lists: row copied then the grid written
    "fn main() -> ([[f64]], [f64]) { var g: [[f64]] = [[1.0, 2.0], [3.0, 4.0]]\nvar row: [f64] = []\nfor i in 0 ..< 6 { row = g[i % 2]\ng[i % 2][0] += 1.0 }\nreturn (g, row) }",
    // the grid copied on a later pass
    "fn main() -> ([[f64]], [[f64]]) { var g: [[f64]] = [[1.0, 2.0], [3.0, 4.0]]\nvar c: [[f64]] = []\nfor i in 0 ..< 6 { if i == 2 { c = g }\ng[i % 2][0] += 1.0 }\nreturn (g, c) }",
    // row of a grid written in an inner loop; row kept by the outer loop
    "fn main() -> ([[f64]], [[f64]]) { var g: [[f64]] = [[1.0, 2.0], [3.0, 4.0]]\nvar keep: [[f64]] = []\nfor i in 0 ..< 3 { keep.push(g[0])\nfor j in 0 ..< 4 { g[0][j % 2] += 1.0 } }\nreturn (g, keep) }",
    // inout list kept by a callee in the loop
    "fn bump(xs: inout [f64], keep: inout [[f64]]) { for i in 0 ..< 4 { xs[0] += 1.0\nkeep.push(xs) } }\nfn main() -> ([f64], [[f64]]) { var xs: [f64] = [1.0]\nvar k: [[f64]] = []\nbump(&xs, &k)\nreturn (xs, k) }",
    // list returned from the loop's function early, caller keeps it
    "fn f(ys: [f64]) -> [f64] { var xs = ys\nfor i in 0 ..< 10 { xs[0] += 1.0\nif i == 3 { return xs } }\nreturn xs }\nfn main() -> ([f64], [f64], [f64]) { let a: [f64] = [1.0, 2.0]\nlet b = f(a)\nlet c = f(b)\nreturn (a, b, c) }",
    // a parameter (borrowed) written through a local copy
    "fn f(ys: [f64]) -> [f64] { var xs = ys\nfor i in 0 ..< 3 { xs[0] += 1.0 }\nreturn xs }\nfn main() -> ([f64], [f64]) { var a: [f64] = [1.0, 2.0]\nvar b: [f64] = []\nfor i in 0 ..< 3 { b = f(a)\na[1] += 1.0 }\nreturn (a, b) }",
    // list shared with a variable declared after the loop starts and kept on a later pass
    "fn main() -> ([f64], [f64]) { var xs: [f64] = [1.0, 2.0]\nvar k: [f64] = []\nfor i in 0 ..< 5 { xs[0] += 1.0\nif i == 2 { let t = xs\nk = t } }\nreturn (xs, k) }",
    // while loop with break and the list shared just before the break
    "fn main() -> ([f64], [f64]) { var xs: [f64] = [1.0, 2.0]\nvar k: [f64] = []\nvar i = 0\nwhile true { xs[0] += 1.0\ni += 1\nif i == 4 { k = xs\nbreak } }\nxs[1] += 5.0\nreturn (xs, k) }",
    // nested: inner shares what outer writes
    "fn main() -> ([f64], [[f64]]) { var xs: [f64] = [1.0, 2.0]\nvar all: [[f64]] = []\nfor i in 0 ..< 3 { xs[0] += 1.0\nfor j in 0 ..< 2 { all.push(xs) } }\nreturn (xs, all) }",
    // nested: outer writes between inner loops, inner writes too
    "fn main() -> ([f64], [f64]) { var xs: [f64] = [1.0, 2.0]\nvar k: [f64] = []\nfor i in 0 ..< 3 { for j in 0 ..< 2 { xs[j] += 1.0 }\nk = xs\nxs[0] += 10.0 }\nreturn (xs, k) }",
    // a record holding the list is the thing written; the record shared late
    "record R { items: [f64] }\nfn main() -> (R, R) { var r = R(items: [1.0, 2.0])\nvar c = R(items: [])\nfor i in 0 ..< 6 { r.items[0] += 1.0\nif i == 2 { c = r }\nr.items[1] += 1.0 }\nreturn (r, c) }",
    // list in a record in a list
    "record R { items: [f64] }\nfn main() -> ([R], [R]) { var rs: [R] = [R(items: [1.0]), R(items: [2.0])]\nvar c: [R] = []\nfor i in 0 ..< 6 { if i == 2 { c = rs }\nrs[i % 2].items[0] += 1.0 }\nreturn (rs, c) }",
];

#[test]
fn sharing_shapes_agree() {
    for src in SHAPES {
        agrees(src);
    }
}
