//! Probes from review 54c of commit d87d6630 (heap forms in the lowering): each program runs in
//! bench-eval and in the LIR engine, at the default budget and each count cut one short, with the
//! live-block count asserted zero. A refused program is listed, never counted as agreeing.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine};
use lir_common::*;
use run_common::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

const B: Budget = Budget {
    steps: 50_000,
    depth: 40,
    cells: 50_000,
};

#[derive(Debug)]
enum Verdict {
    Agree,
    Refused(String),
    Differ(String),
}

fn judge(src: &str) -> Verdict {
    let r = catch_unwind(AssertUnwindSafe(|| judge_inner(src)));
    match r {
        Ok(v) => v,
        Err(e) => {
            let m = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Differ(format!("PANIC {}", m.chars().take(600).collect::<String>()))
        }
    }
}

fn judge_inner(src: &str) -> Verdict {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    if !c.ok() {
        return Verdict::Differ(format!("does not check: {:?}", c.diagnostics));
    }
    let p = lowered(&c, "main").unwrap();
    let t = tree(&c, "main", Vec::new(), B);
    let r = match lir_run(&c, &p, "main", Vec::new(), B) {
        Ok(r) => r,
        Err(e) => return Verdict::Refused(format!("{e}")),
    };
    if !agree_n(&t, &r) {
        return Verdict::Differ(format!("tree {}\n  lir  {}", account_n(&t), account_n(&r)));
    }
    let n = t.counts;
    for cut in [
        Budget {
            steps: n.steps.saturating_sub(1),
            ..B
        },
        Budget {
            depth: n.depth.saturating_sub(1),
            ..B
        },
        Budget {
            cells: n.cells.saturating_sub(1),
            ..B
        },
        Budget {
            cells: n.cells / 2,
            ..B
        },
    ] {
        let t = tree(&c, "main", Vec::new(), cut);
        let r = lir_run(&c, &p, "main", Vec::new(), cut).expect("compiled");
        if !agree_n(&t, &r) {
            return Verdict::Differ(format!(
                "cut {cut:?}\n  tree {}\n  lir  {}",
                account_n(&t),
                account_n(&r)
            ));
        }
    }
    Verdict::Agree
}

fn sweep(name: &str, srcs: &[&str]) {
    let (mut ok, mut refused, mut bad) = (0, Vec::new(), Vec::new());
    for s in srcs {
        match judge(s) {
            Verdict::Agree => ok += 1,
            Verdict::Refused(w) => refused.push(format!("{s}\n  refused: {w}")),
            Verdict::Differ(w) => bad.push(format!("{s}\n  {w}")),
        }
    }
    println!("{name}: agree {ok}, refused {}, differ {}", refused.len(), bad.len());
    for r in &refused {
        println!("REFUSED {r}");
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n---\n"));
}

#[test]
fn borrowed_reads_across_a_change() {
    sweep(
        "aliasing",
        &[
            "fn main() -> [int] { var xs = [7]\nfor i in 0 ..< 9 { xs.push(xs[0]) }\nreturn xs }",
            "fn main() -> [int] { var xs = [7]\nfor i in 0 ..< 9 { xs.push(xs[i]) }\nreturn xs }",
            "fn main() -> [[int]] { var m = [[7]]\nfor i in 0 ..< 9 { m.push(m[0]) }\nreturn m }",
            "fn main() -> [[int]] { var m = [[7]]\nfor i in 0 ..< 5 { m.push(m[i]) }\nm[0].push(1)\nreturn m }",
            "fn main() -> [int] { var a = [1, 2]\na = a + a\na = a + a\nreturn a }",
            "fn main() -> [String] { var a = [\"x\"]\na = a + a\na = a + a\nreturn a }",
            "fn main() -> String { var s = \"ab\"\ns = s + s\ns = s + s\nreturn s }",
            "record R { f: [int], g: [int] }\nfn main() -> R { var r = R(f: [1], g: [2])\nr.f = r.f\nr.g = r.f\nr.g.push(3)\nreturn r }",
            "record R { f: [int], g: [int] }\nfn main() -> R { var r = R(f: [1], g: [2])\nr.f = r.f + r.f\nr.f = r.g + r.f\nreturn r }",
            "record R { f: [int], g: [int] }\nfn main() -> R { var r = R(f: [1], g: [2])\nlet t = r.f\nr.f = r.g\nr.g = t\nreturn r }",
            "record R { f: [int], g: [int] }\nfn main() -> R { var r = R(f: [1], g: [2])\nlet t = r.f\nr.f = r.g\nr.g = t\nr.f.push(5)\nr.g.push(6)\nreturn r }",
            "fn main() -> [int] { var xs = [1, 2, 3]\nxs.swapAt(0, 2)\nxs.push(xs[0])\nreturn xs }",
            "fn main() -> [[int]] { var m = [[1], [2]]\nm.swapAt(0, 1)\nm[0].push(9)\nm[1] = m[0]\nm[1].push(8)\nreturn m }",
            "fn main() -> [[int]] { var m = [[1], [2]]\nm[0] = m[1]\nm[0].push(5)\nreturn m }",
            "fn main() -> [[int]] { var m = [[1], [2]]\nm[0] = m[0] + m[1]\nm[1] = m[1] + m[1]\nreturn m }",
            "fn main() -> [int] { var xs = [1, 2]\nxs[0] = xs[1] + xs.count\nxs.push(xs.count)\nreturn xs }",
        ],
    );
}

#[test]
fn borrowed_and_inout_arguments() {
    sweep(
        "args",
        &[
            "record R { a: [int], b: [int] }\nfn f(a: [int], b: inout [int]) -> int { b.push(1)\nreturn a.count }\nfn main() -> (R, int) { var r = R(a: [1], b: [2])\nr.b = r.a\nlet n = f(r.a, &r.b)\nreturn (r, n) }",
            "record R { a: [int], b: [int] }\nfn f(a: [int], b: inout [int]) -> int { b.push(1)\nb.push(a.count)\nreturn a.count }\nfn main() -> (R, int) { let l = [1, 2]\nvar r = R(a: l, b: l)\nlet n = f(r.a, &r.b)\nreturn (r, n) }",
            "fn f(a: [int], b: inout [int]) -> int { b.push(1)\nreturn a.count }\nfn main() -> ([int], int) { let a = [1, 2]\nvar b = a\nlet n = f(a, &b)\nreturn (b, n) }",
            "fn f(a: [int], b: inout [int]) -> int { b.push(1)\nreturn a.count }\nfn main() -> ([int], int, [int]) { var a = [1, 2]\nvar b = [3]\nlet n = f(a, &b)\nreturn (b, n, a) }",
            "fn f(a: inout [int], b: inout [int]) { a.push(b.count)\nb.push(a.count) }\nfn main() -> ([int], [int]) { let l = [1]\nvar a = l\nvar b = l\nf(&a, &b)\nreturn (a, b) }",
            "fn id(xs: [int]) -> [int] { return xs }\nfn main() -> ([int], [int]) { let a = [1]\nvar b = id(a)\nb.push(2)\nreturn (a, b) }",
            "fn id(xs: [int]) -> [int] { return xs }\nfn main() -> ([int], [int]) { var a = [1]\nvar b = id(a)\na.push(3)\nb.push(2)\nreturn (a, b) }",
            "fn app(xs: inout [int], ys: [int]) { for y in ys { xs.push(y) } }\nfn main() -> [int] { var a = [1, 2]\nlet b = a\napp(&a, b)\nreturn a }",
            "fn app(xs: inout [[int]], ys: [int]) { xs[0] = ys\nxs[0].push(1) }\nfn main() -> ([[int]], [int]) { var a = [[1], [2]]\nlet y = a[1]\napp(&a, y)\nreturn (a, y) }",
            "fn f(xs: inout [int]) { xs.push(1) }\nfn main() -> [[int]] { var m = [[0], [0]]\nm[0] = m[1]\nf(&m[0])\nreturn m }",
        ],
    );
}

#[test]
fn unions_whose_cases_overlay() {
    sweep(
        "unions",
        &[
            "union U { a(xs: [int]), b(n: int, m: int), c }\nfn main() -> [U] { var u: U = .a(xs: [1])\nvar out: [U] = []\nout.push(u)\nu = .b(n: 3, m: 4)\nout.push(u)\nu = .c\nout.push(u)\nu = .a(xs: [9, 9])\nout.push(u)\nreturn out }",
            "union U { a(xs: [int]), b(n: int, m: int) }\nfn main() -> [U] { var xs: [U] = [.a(xs: [1]), .b(n: 1, m: 2)]\nxs[0] = .b(n: 5, m: 6)\nxs[1] = .a(xs: [7])\nxs[0] = xs[1]\nreturn xs }",
            "union U { a(xs: [int]), b(n: int, m: int) }\nfn main() -> [U] { var xs: [U] = [.a(xs: [1]), .b(n: 1, m: 2)]\nxs[0] = .b(n: 5, m: 6)\nxs.push(xs[0])\nxs.push(.a(xs: [1,2,3]))\nxs[3] = xs[1]\nreturn xs }",
            "union U { a(xs: [int]), b(n: int, m: int) }\nfn f(u: U) -> int { match u {\n.a(xs) => { return xs.count }\n.b(n, m) => { return n + m }\n} }\nfn main() -> int { var u: U = .a(xs: [1, 2, 3])\nvar t = f(u)\nu = .b(n: 10, m: 20)\nt += f(u)\nu = .a(xs: [])\nreturn t + f(u) }",
            "union U { a(xs: [int]), b(n: int, m: int) }\nfn main() -> U { var u: U = .a(xs: [1])\nlet v = u\nu = .b(n: 1, m: 2)\nreturn v }",
            "union U { a(xs: [int]), b(n: int, m: int) }\nrecord R { u: U, k: [int] }\nfn main() -> [R] { var r = R(u: .a(xs: [1]), k: [2])\nvar out: [R] = [r]\nr.u = .b(n: 8, m: 9)\nout.push(r)\nr.u = .a(xs: [4])\nout.push(r)\nreturn out }",
            "union U { a(xs: [int]), b(n: int, m: int) }\nfn main() -> U? { var o: U? = .a(xs: [1])\no = .b(n: 1, m: 2)\no = .a(xs: [3, 4])\nreturn o }",
            "union U { a(s: String, xs: [int]), b(n: int, m: int, k: int) }\nfn main() -> [U] { var u: U = .a(s: \"hello\", xs: [1])\nvar out: [U] = [u]\nu = .b(n: 1, m: 2, k: 3)\nout.push(u)\nu = .a(s: \"x\", xs: [])\nout.push(u)\nreturn out }",
        ],
    );
}

#[test]
fn early_exits_with_owned_lists() {
    sweep(
        "exits",
        &[
            "fn f(n: int) -> int { var xs = [1, 2]\nfor i in 0 ..< 10 { var ys = [i, i]\nys.push(n)\nif i == n { return ys.count + xs.count }\nxs.push(i) }\nreturn xs.count }\nfn main() -> int { return f(3) + f(20) }",
            "fn f(n: int) -> int { var t = 0\nfor i in 0 ..< 10 { let ys = [i, i] + [n]\nif i == 2 { continue }\nif i == n { break }\nt += ys.count }\nreturn t }\nfn main() -> int { return f(5) }",
            "fn f(n: int) -> int { var t = 0\nfor a in [[1, 2], [3], [4, 5, 6]] { var b = a + a\nfor x in b { let c = [x] + b\nif c.count > n { return t }\nt += x } }\nreturn t }\nfn main() -> int { return f(4) + f(100) }",
            "fn f(n: int) -> int { var t = 0\nwhile t < 100 { let ys = [t] + [t]\nif ys.count == n { break }\nt += 1\nif t == 7 { return ys[0] } }\nreturn t }\nfn main() -> int { return f(2) + f(3) }",
            "fn f(n: int) -> [String] { var out: [String] = []\nfor i in 0 ..< n { let s = \"a\" + \"b\"\nif i == 2 { return out + [s] }\nout.push(s + s) }\nreturn out }\nfn main() -> [String] { return f(5) + f(1) }",
            "fn g(n: int) -> int fails { if n > 2 { fail(\"big\") }\nreturn n }\nfn f(n: int) -> int fails { var xs = [1]\nfor i in 0 ..< 5 { let ys = xs + [i]\nxs.push(try g(i))\nif ys.count > 20 { return 0 } }\nreturn xs.count }\nfn main() -> int { return match f(1) {\n.ok(v) => v\n.failed(e) => -1\n} }",
            "fn g(n: int) -> int fails { if n > 2 { fail(\"big\") }\nreturn n }\nfn f(n: int) -> int fails { let a = [1, 2, 3]\nlet b = a + [1, try g(n), 3] + a\nreturn b.count }\nfn main() -> int { return match f(1) {\n.ok(v) => v\n.failed(e) => -1\n} + match f(5) {\n.ok(v) => v\n.failed(e) => -1\n} }",
            "fn g(n: int) -> [int] fails { if n > 2 { fail(\"big\") }\nreturn [n] }\nfn h(a: [int], b: [int]) -> int { return a.count + b.count }\nfn f(n: int) -> int fails { return h([1, 2] + [3], try g(n)) }\nfn main() -> int { return match f(1) {\n.ok(v) => v\n.failed(e) => -1\n} + match f(9) {\n.ok(v) => v\n.failed(e) => -1\n} }",
            "fn g(n: int) -> int fails { if n > 2 { fail(\"big\") }\nreturn n }\nfn f(n: int) -> [int] fails { var xs = [1, 2]\nxs.push(try g(n))\nxs.push(try g(n + 5))\nreturn xs }\nfn main() -> int { return match f(1) {\n.ok(v) => v.count\n.failed(e) => -1\n} }",
            "fn g(n: int) -> int fails { if n > 2 { fail(\"big\") }\nreturn n }\nfn h(a: String, n: int) -> String { return a + a }\nfn f(n: int) -> [String] fails { let s = \"q\" + \"r\"\nreturn [s + s, \"z\" + s, h(\"k\" + \"z\", try g(n))] }\nfn main() -> int { return match f(1) {\n.ok(v) => v.count\n.failed(e) => -1\n} + match f(7) {\n.ok(v) => v.count\n.failed(e) => -1\n} }",
            "fn main() -> int { var xs = [1, 2, 3]\nvar t = 0\nfor x in xs { xs.push(x)\nxs[0] = 9\nt += x }\nreturn t + xs.count }",
            "fn f(m: [[int]]) -> int { for a in m { for b in a { if b == 3 { return b } } }\nreturn 0 }\nfn main() -> int { return f([[1], [2, 3]]) }",
            "fn f(a: [int]) -> [int] { if a.count > 1 { return a }\nlet b = a + a\nreturn b }\nfn main() -> [int] { return f([1]) + f([1, 2]) }",
        ],
    );
}

#[test]
fn optionals_tuples_and_nesting() {
    sweep(
        "nesting",
        &[
            "fn main() -> [int]? { var o: [int]? = [1]\no = [1, 2]\nreturn o }",
            "fn main() -> ([int]?, int) { var o: [int]? = [1]\nvar n = 0\nif o != none { n = o.count\no.push(5) }\nreturn (o, n) }",
            "fn main() -> [int]? { var o: [int]? = [1]\nlet p = o\nif o != none { o.push(5) }\nreturn p }",
            "fn main() -> [[int]?] { var xs: [[int]?] = [[1], none, [2]]\nxs[1] = [3]\nxs[0] = none\nxs.push(xs[2])\nreturn xs }",
            "fn main() -> ([int], [String]) { var t = ([1], [\"a\"])\nt.0.push(2)\nt.1.push(\"b\")\nlet u = t\nt.0.push(3)\nreturn (u.0, t.1) }",
            "fn main() -> [([int], String)] { var xs = [([1], \"a\"), ([2], \"b\")]\nxs[0].0.push(5)\nxs.push(xs[1])\nxs[2].0.push(6)\nreturn xs }",
            "record R { xs: [int], s: String }\nfn main() -> [R] { var a = R(xs: [1], s: \"a\")\nvar l = [a, a, a]\nl[0].xs.push(2)\nl[1].s = l[1].s + \"b\"\nl[2] = l[0]\nl[2].xs.push(3)\nreturn l }",
            "record R { xs: [[int]] }\nfn main() -> (R, R) { var a = R(xs: [[1], [2]])\nlet b = a\na.xs[1].push(3)\na.xs[0] = a.xs[1]\na.xs[0].push(4)\nreturn (a, b) }",
            "fn main() -> [[[int]]] { var m = [[[1]]]\nm[0].push(m[0][0])\nm[0][1].push(2)\nm.push(m[0])\nm[1][0].push(3)\nreturn m }",
            "fn main() -> [int] { let k = [1, 2, 3]\nvar a = k\na[0] = 9\nvar b = k\nb.push(4)\nreturn k + a + b }",
            "fn mk() -> [int] { return [1, 2] }\nfn main() -> [int] { var a = mk()\na.push(3)\nvar b = mk()\nb[0] = 7\nvar c = mk()\nreturn a + b + c + mk() }",
            "fn mk() -> [String] { return [\"a\", \"b\"] }\nfn main() -> [String] { var a = mk()\na[0] = a[0] + \"x\"\nvar b = mk()\nreturn a + b }",
            "fn mk() -> String { return \"abc\" }\nfn main() -> String { var a = mk()\na = a + \"d\"\nreturn a + mk() }",
            "let K: [int] = [1, 2, 3]\nfn main() -> [int] { var a = K\na.push(4)\na[0] = 5\nvar b = K\nb[1] = 8\nreturn a + b + K }",
            "record R { xs: [int] }\nlet D: R = R(xs: [1])\nfn main() -> [R] { var a = D\na.xs.push(2)\nvar b = D\nb.xs[0] = 4\nreturn [a, b, D] }",
            "fn main() -> int { var t = 0\nfor i in 0 ..< 4 { var a = [1, 2]\na.push(i)\nvar b = [[1], [2]]\nb[0].push(i)\nt += a.count + b[0].count }\nreturn t }",
            "fn main() -> [int] { var out: [int] = []\nfor i in 0 ..< 4 { var a = [1, 2]\na[0] = i\nout = out + a }\nreturn out }",
        ],
    );
}

#[test]
fn strings_and_equality() {
    sweep(
        "strings",
        &[
            "fn main() -> bool { let s = \"\"\nreturn s == \"\" && s + s == \"\" }",
            "fn main() -> [bool] { let a = \"abc\"\nlet b = \"ab\" + \"c\"\nreturn [a == b, a != b, a == \"abd\", a == \"ab\", \"\" == a] }",
            "fn main() -> String { var s = \"\"\nfor i in 0 ..< 20 { s = s + \"ab\"\nif i > 9 { break } }\nreturn s }",
            "fn main() -> [String] { var xs: [String] = []\nfor i in 0 ..< 4 { xs.push(\"k\" + \"v\") }\nxs[1] = xs[0] + xs[2]\nreturn xs }",
            "fn main() -> bool { let a = [\"a\", \"b\"]\nlet b = [\"a\", \"b\"]\nreturn a == b && a != [\"a\"] }",
            "record P { n: String, v: [int] }\nfn main() -> [bool] { let a = P(n: \"x\", v: [1])\nlet b = P(n: \"x\", v: [1])\nlet c = P(n: \"x\", v: [2])\nreturn [a == b, a == c, a != c] }",
            "fn main() -> [bool] { let a: [int]? = [1]\nlet b: [int]? = [1]\nreturn [a == b, a == none, none == a] }",
            "fn main() -> String { let a = \"héllo wörld ✓\"\nreturn a + a }",
            "fn main() -> bool { let a = \"héllo\"\nreturn a == \"héllo\" }",
        ],
    );
}

#[test]
fn capacity_and_cells_mid_copy() {
    sweep(
        "capacity",
        &[
            "fn main() -> [int max 6] { var xs: [int max 6] = [1, 2, 3]\nlet ys = xs\nxs.push(4)\nxs.push(5, 6, 7)\nreturn ys }",
            "fn main() -> [int max 5] { let a: [int max 5] = [1, 2, 3]\nreturn a + a }",
            "fn main() -> [int] { let a = [1, 2, 3]\nvar t: [int] = []\nfor i in 0 ..< 30 { t = t + a }\nreturn t }",
            "fn main() -> [[int]] { var m = [[1, 2, 3], [4, 5, 6]]\nlet n = m\nm[0].push(1)\nm[1][0] = 8\nm.push(m[0])\nreturn m + n }",
            "fn main() -> [String] { var m = [\"abc\", \"def\"]\nlet n = m\nm.push(\"x\")\nm[0] = m[0] + m[1]\nreturn m + n }",
        ],
    );
}

fn run_main(src: &str, b: Budget) -> (LirEngine<'static>, bench_rt::Execution) {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = Box::leak(Box::new(lowered(&c, "main").unwrap()));
    let c = Box::leak(Box::new(c));
    let mut e = LirEngine::new(p, &["main"]).expect("compiled").with_checked(c);
    let r = e.execute("main", Vec::new(), b);
    (e, r)
}

#[test]
fn linear_pushes_make_no_copy() {
    let big = Budget {
        steps: 2_000_000,
        depth: 40,
        cells: 2_000_000,
    };
    let mut bad = Vec::new();
    for (src, name) in [
        (
            "fn main() -> int { var xs: [int] = []\nfor i in 0 ..< 500 { xs.push(i) }\nreturn xs.count }",
            "plain",
        ),
        (
            "fn f(xs: inout [int], i: int) { xs.push(i) }\nfn main() -> int { var xs: [int] = []\nfor i in 0 ..< 500 { f(&xs, i) }\nreturn xs.count }",
            "inout fn",
        ),
        (
            "record R { xs: [int] }\nfn main() -> int { var r = R(xs: [])\nfor i in 0 ..< 500 { r.xs.push(i) }\nreturn r.xs.count }",
            "record field",
        ),
        (
            "fn main() -> int { var m: [[int]] = [[], []]\nfor i in 0 ..< 500 { m[1].push(i) }\nreturn m[1].count }",
            "nested",
        ),
        (
            "fn main() -> int { var xs: [int] = []\nfor i in 0 ..< 500 { xs.push(xs.count) }\nreturn xs.count }",
            "self-read",
        ),
        (
            "fn main() -> int { var xs: [int] = [1]\nfor i in 0 ..< 500 { xs.push(xs[0]) }\nreturn xs.count }",
            "self-index",
        ),
        (
            "fn main() -> int { var xs: [int] = [0]\nfor i in 0 ..< 500 { xs[0] = xs[0] + 1 }\nreturn xs[0] }",
            "store",
        ),
        (
            "fn main() -> int { var o: [int]? = [1]\nfor i in 0 ..< 500 { if o != none { o.push(i) } }\nreturn 0 }",
            "optional",
        ),
        (
            "fn main() -> int { var xs: [String] = []\nfor i in 0 ..< 500 { xs.push(\"a\") }\nreturn xs.count }",
            "strings",
        ),
    ] {
        let (e, r) = run_main(src, big);
        assert!(r.result.is_ok(), "{name}: {:?}", r.result);
        assert_eq!(e.live_blocks(), Some(0), "{name}");
        println!("{name}: copies {}", e.copies());
        if e.copies() != 0 {
            bad.push(format!("{name}: {} copies", e.copies()));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

fn ints(v: &[i64]) -> bench_rt::Val {
    bench_rt::Val::list(v.iter().map(|i| bench_rt::Val::Int(*i)).collect())
}

#[test]
fn entry_codec_with_inout_heap_arguments_and_heap_failures() {
    use bench_rt::Val;
    let src = "fn ent(xs: inout [int], o: inout [String]?, t: ([int], String)) -> [int] fails { xs.push(t.0.count)\nif o != none { o.push(t.1) }\nif xs.count > 3 { fail(t.1 + \"!\") }\nreturn xs + t.0 }\nfn main() -> int { return 0 }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered(&c, "ent").unwrap();
    let b = Budget {
        steps: 10_000,
        depth: 20,
        cells: 10_000,
    };
    for (xs, o) in [
        (vec![1], Val::opt(Some(Val::list(vec![Val::str("a")])))),
        (vec![1, 2, 3], Val::opt(Some(Val::list(vec![])))),
        (vec![], Val::None),
        (vec![1, 2, 3, 4, 5], Val::None),
    ] {
        let args = vec![
            ints(&xs),
            o.clone(),
            Val::Tuple(std::rc::Rc::new(vec![ints(&[5, 6]), Val::str("sé")])),
        ];
        let t = tree(&c, "ent", args.clone(), b);
        let mut e = LirEngine::new(&p, &["ent"]).unwrap().with_checked(&c);
        let r = e.execute("ent", args, b);
        assert!(agree_n(&t, &r), "tree {}\n lir {}", account_n(&t), account_n(&r));
        assert_eq!(e.live_blocks(), Some(0), "{xs:?}");
        let got = e.inouts().to_vec();
        let mut want_xs = xs.clone();
        want_xs.push(2);
        let want_o = match &o {
            Val::None => Val::None,
            v => {
                let mut items = v.as_list().to_vec();
                items.push(Val::str("sé"));
                Val::list(items)
            }
        };
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(format!("{:?}", got[0].1), format!("{:?}", ints(&want_xs)));
        assert_eq!(format!("{:?}", got[1].1), format!("{:?}", want_o));
    }
}

/// A borrowed read taken earlier in an expression, then a later operand changes the place it read
/// (a nested call with `&<xs>`): bench-eval's earlier operand is a value, the lowering's is a
/// pointer into a block the call may free.
#[test]
fn borrowed_operand_then_later_operand_changes_the_place() {
    sweep(
        "borrow-then-change",
        &[
            "fn g(xs: inout [int]) -> int { xs.push(1)\nxs.push(2)\nxs.push(3)\nxs.push(4)\nreturn 0 }\nfn h(a: [int], n: int) -> int { return a.count + n }\nfn main() -> int { var xs = [1, 2, 3]\nreturn h(xs, g(&xs)) }",
            "fn g(xs: inout [int]) -> int { xs.push(1)\nxs.push(2)\nxs.push(3)\nxs.push(4)\nreturn 0 }\nfn main() -> [int] { var xs = [1, 2, 3]\nreturn xs + [g(&xs)] }",
            "fn g(xs: inout [int]) -> int { xs.push(1)\nxs.push(2)\nxs.push(3)\nxs.push(4)\nreturn 0 }\nfn main() -> int { var xs = [1, 2, 3]\nreturn xs[g(&xs)] }",
            "fn g(xs: inout [int]) -> int { xs.push(1)\nxs.push(2)\nxs.push(3)\nxs.push(4)\nreturn 0 }\nfn main() -> ([int], int) { var xs = [1, 2, 3]\nreturn (xs, g(&xs)) }",
            "fn g(xs: inout [int]) -> int { xs[0] = 9\nreturn 0 }\nfn main() -> ([int], int) { var xs = [1, 2, 3]\nreturn (xs, g(&xs)) }",
            "fn g(xs: inout [int]) -> int { xs = []\nreturn 0 }\nfn main() -> ([int], int) { var xs = [1, 2, 3]\nreturn (xs, g(&xs)) }",
            "fn g(s: inout String) -> int { s = s + \"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz\"\nreturn 0 }\nfn main() -> (String, int) { var s = \"ab\"\nreturn (s, g(&s)) }",
            "fn g(xs: inout [int]) -> int { xs = []\nreturn 0 }\nfn h(a: [int], n: int) -> int { return a.count + n }\nfn main() -> int { var xs = [1, 2, 3]\nxs.push(h(xs, g(&xs)))\nreturn xs.count + xs[0] }",
            "fn g(xs: inout [int]) -> int { xs = []\nreturn 0 }\nfn main() -> [int] { var xs = [1, 2, 3]\nxs = xs + [g(&xs)]\nreturn xs }",
            "fn g(xs: inout [[int]]) -> int { xs = [[7]]\nreturn 0 }\nfn main() -> [[int]] { var xs = [[1], [2, 3]]\nxs[g(&xs)] = xs[1]\nreturn xs }",
            "fn g(xs: inout [[int]]) -> int { xs = [[7]]\nreturn 0 }\nfn main() -> [[int]] { var xs = [[1], [2, 3]]\nxs[0] = [g(&xs)] + xs[1]\nreturn xs }",
            "fn g(xs: inout [int]) -> int fails { xs = []\nreturn 0 }\nfn h(a: [int], n: int) -> int { return a.count + n }\nfn f() -> int fails { var xs = [1, 2, 3]\nreturn h(xs, try g(&xs)) }\nfn main() -> int { return match f() {\n.ok(v) => v\n.failed(e) => -1\n} }",
            "record R { xs: [int], n: int }\nfn g(xs: inout [int]) -> int { xs = []\nreturn 7 }\nfn main() -> R { var r = R(xs: [1, 2], n: 0)\nreturn R(xs: r.xs, n: g(&r.xs)) }",
            "fn g(xs: inout [[int]]) -> int { xs = []\nreturn 0 }\nfn main() -> [[int]] { var m = [[1], [2]]\nreturn [m[0], [g(&m)]] }",
        ],
    );
}

/// Was `interpolation_of_strings_is_refused_today`: `show` of a String was refused, so `concat`
/// (list.rs and expr_heap.rs) was never reached, and the probe asked that `concat` of one owned
/// string be checked for releasing the value it returns (SUSPECTED) once it compiled. The
/// primitive bridge (leaf LAGjfu) compiles `show`; the check is this: each program agrees with
/// bench-eval at every cut budget with zero live blocks after the result is read out.
#[test]
fn interpolation_of_strings_compiles_and_frees_what_it_made() {
    for src in [
        "fn mk() -> String { return \"a\" + \"b\" }\nfn main() -> String { let s = \"{mk()}\"\nreturn s }",
        "fn main() -> String { let s = \"ab\"\nreturn \"{s}\" }",
        "fn main() -> String { let s = \"ab\"\nreturn \"a{s}b\" }",
    ] {
        match judge(src) {
            Verdict::Agree => {}
            v => panic!("{src}: {v:?}"),
        }
    }
}

/// Finding 1: `counted_loop` (list.rs) never resets its counter, so `<a> + <b>` on lists whose
/// items hold pointers dups nothing the second time the same code runs (a loop).
#[test]
fn list_plus_with_pointer_items_in_a_loop() {
    sweep(
        "plus-in-loop",
        &[
            "fn main() -> [[int]] { var a = [1, 2]\nvar m = [[1]]\nfor i in 0 ..< 2 { m = [a] + m }\nreturn m }",
            "fn main() -> ([int], [[int]]) { var a = [1, 2]\nvar m = [[1]]\nfor i in 0 ..< 2 { m = [a] + m }\na = [9, 9]\nreturn (a, m) }",
            "fn main() -> ([int], [[int]]) { var a = [1, 2]\nvar b = [3]\nvar m = [[1], [2, 3]]\nb = m[1]\nfor i in 0 ..< 3 { m = (([m[0], m[1]] + [a, b]) + [(m[1] + [1, 1])]) }\nb = [9, 9]\nreturn (a, m) }",
            "fn main() -> [String] { var xs = [\"a\" + \"b\"]\nfor i in 0 ..< 3 { xs = xs + xs }\nreturn xs }",
            "fn main() -> [[int]] { var m = [[1]]\nvar i = 0\nwhile i < 3 { m = m + m\ni += 1 }\nreturn m }",
        ],
    );
}

/// The same program shapes without a loop, or with the loop in a callee called twice (fresh
/// locals each call), agree: the counter is only stale within one activation.
#[test]
fn list_plus_with_pointer_items_outside_a_loop_agrees() {
    sweep(
        "plus-no-loop",
        &[
            "fn main() -> [[int]] { var a = [1, 2]\nvar m = [[1]]\nm = [a] + m\nm = [a] + m\nreturn m }",
            "fn f(a: [int], m: [[int]]) -> [[int]] { return [a] + m }\nfn main() -> [[int]] { var a = [1, 2]\nvar m = [[1]]\nfor i in 0 ..< 1 { m = f(a, m) }\nreturn m }",
            "fn f(a: [int], m: [[int]]) -> [[int]] { return [a] + m }\nfn main() -> ([int], [[int]]) { var a = [1, 2]\nvar m = [[1]]\nm = f(a, m)\nm = f(a, m)\na = [9]\nreturn (a, m) }",
        ],
    );
}

#[test]
fn match_bindings_and_branch_results() {
    sweep(
        "bindings",
        &[
            "union U { a(xs: [int]), b(n: int) }\nfn main() -> int { var u: U = .a(xs: [1, 2, 3])\nmatch u {\n.a(xs) => { u = .b(n: 1)\nreturn xs.count }\n.b(n) => { return n }\n}\n}",
            "union U { a(xs: [int]), b(n: int) }\nfn main() -> int { var l: [U] = [.a(xs: [1, 2, 3])]\nmatch l[0] {\n.a(xs) => { l[0] = .b(n: 1)\nl.push(.b(n: 2))\nreturn xs.count }\n.b(n) => { return n }\n}\n}",
            "union U { a(xs: [int]), b(n: int) }\nfn main() -> int { var u: U = .a(xs: [1, 2, 3])\nmatch u {\n.a(xs) => { u = .a(xs: [])\nu = .b(n: 2)\nlet t = xs + xs\nreturn t.count }\n.b(n) => { return n }\n}\n}",
            "fn main() -> int { var m = [[1, 2], [3]]\nvar t = 0\nfor a in m { m[0] = [5]\nm = []\nt += a.count }\nreturn t }",
            "fn main() -> int { var m = [[1, 2], [3]]\nlet a = m[0]\nm[0] = [5]\nm = []\nreturn a.count }",
            "fn main() -> int { let a = [1]\nlet c = true\nlet x = if c { a } else { a + a }\nlet y = if !c { a } else { a + a }\nreturn x.count * 10 + y.count }",
            "fn main() -> [int] { var a = [1]\nlet c = a.count == 1\nvar x = if c { a } else { a + a }\nx.push(2)\nreturn a + x }",
            "fn main() -> [int] { var a = [1]\nlet c = a.count == 2\nvar x = if c { a } else { a + a }\nx.push(2)\nreturn a + x }",
            "fn main() -> [int] { let o: [int]? = [1]\nlet n: [int]? = none\nreturn (o ?? [9]) + (n ?? [8]) }",
            "fn mk() -> [int] { return [4, 5] }\nfn main() -> [int] { let n: [int]? = none\nvar x = n ?? mk()\nx.push(1)\nreturn x }",
            "fn main() -> bool { let a = [1, 2]\nreturn a.count > 5 && (a + a).count > 3 || (a + a + a).count == 6 }",
        ],
    );
}

#[test]
fn owned_temporaries_released() {
    sweep(
        "temps",
        &[
            "fn mk() -> [int] { return [4, 5] }\nfn main() -> int { mk()\nlet _ = mk()\nreturn mk()[1] + mk().count + ([1] + [2])[1] }",
            "record R { xs: [int], s: String }\nfn mk() -> R { return R(xs: [1, 2], s: \"a\" + \"b\") }\nfn main() -> [int] { let x = mk().xs\nvar y = mk().xs\ny.push(1)\nreturn x + y + mk().xs + mk().xs }",
            "record R { xs: [int], s: String }\nfn mk() -> R { return R(xs: [1, 2], s: \"a\" + \"b\") }\nfn main() -> String { return mk().s + mk().s }",
            "fn mk() -> ([int], [int]) { return ([1], [2, 3]) }\nfn main() -> int { return mk().0.count + mk().1.count }",
            "fn mk() -> [[int]] { return [[1], [2, 3]] }\nfn main() -> [int] { var a = mk()[1]\na.push(9)\nreturn a + mk()[0] }",
            "fn mk() -> String { return \"a\" + \"b\" }\nfn main() -> bool { return mk() == \"ab\" && mk() + mk() == \"abab\" && mk() != mk() + \"c\" }",
            "fn mk() -> [int] { return [4, 5] }\nfn main() -> int { var t = 0\nfor x in mk() { t += x }\nfor x in mk() + mk() { t += x }\nreturn t }",
            "fn mk() -> [int] { return [4, 5] }\nfn main() -> int { var t = 0\nfor x in mk() { if x == 4 { continue }\nt += x }\nfor x in mk() + mk() { if x == 5 { break }\nt += x }\nreturn t }",
            "fn mk() -> [int] { return [4, 5] }\nfn f(a: [int], b: [int]) -> int { return a.count + b.count }\nfn main() -> int { return f(mk(), mk()) + f(mk() + mk(), [1]) }",
            "fn g(n: int) -> [int] fails { if n > 2 { fail(\"big\") }\nreturn [n] }\nfn f(n: int) -> [[int]] fails { return [[1] + [2], try g(n)] }\nfn main() -> int { return match f(1) {\n.ok(v) => v.count\n.failed(e) => -1\n} + match f(9) {\n.ok(v) => v.count\n.failed(e) => -1\n} }",
            "record R { xs: [int], ys: [int] }\nfn g(n: int) -> [int] fails { if n > 2 { fail(\"big\") }\nreturn [n] }\nfn f(n: int) -> R fails { return R(xs: [1] + [2], ys: try g(n)) }\nfn main() -> int { return match f(1) {\n.ok(v) => v.xs.count\n.failed(e) => -1\n} + match f(9) {\n.ok(v) => v.xs.count\n.failed(e) => -1\n} }",
            "fn g(n: int) -> String fails { if n > 2 { fail(\"big\") }\nreturn \"z\" }\nfn f(n: int) -> String fails { return \"a\" + \"b\" + (try g(n)) }\nfn main() -> int { return match f(1) {\n.ok(v) => 1\n.failed(e) => -1\n} + match f(9) {\n.ok(v) => 1\n.failed(e) => -1\n} }",
            "fn g(n: int) -> int fails { if n > 2 { fail(\"big\") }\nreturn n }\nfn f(n: int) -> int fails { var xs = [[1], [2]]\nxs[0].push(try g(n))\nxs[1] = xs[0] + [try g(n + 1)]\nreturn xs.count }\nfn main() -> int { return match f(1) {\n.ok(v) => v\n.failed(e) => -1\n} + match f(2) {\n.ok(v) => v\n.failed(e) => -1\n} + match f(9) {\n.ok(v) => v\n.failed(e) => -1\n} }",
            "fn f(xs: inout [int], n: int) -> int fails { xs.push(n)\nif n > 1 { fail(\"x\") }\nreturn n }\nfn main() -> [[int]] { var m = [[0], [0]]\nlet r = match f(&m[1], 5) {\n.ok(v) => 0\n.failed(e) => 1\n}\nm.push([r])\nreturn m }",
            "record R { xs: [int] }\nfn f(xs: inout [int], n: int) -> int fails { xs.push(n)\nif n > 1 { fail(\"x\") }\nreturn n }\nfn main() -> [R] { var m = [R(xs: [0])]\nlet w = m\nlet r = match f(&m[0].xs, 5) {\n.ok(v) => 0\n.failed(e) => 1\n}\nm.push(R(xs: [r]))\nreturn m + w }",
        ],
    );
}

// ---- a typed generator of aliasing-heavy programs, compared against bench-eval ----

struct Gen {
    s: u64,
    depth: usize,
    ids: usize,
    in_loop: bool,
    /// Off by default: `+` on lists of lists or strings inside a loop trips finding 1.
    plus_in_loops: bool,
}

impl Gen {
    fn r(&mut self, n: usize) -> usize {
        self.s ^= self.s << 13;
        self.s ^= self.s >> 7;
        self.s ^= self.s << 17;
        ((self.s >> 11) % n as u64) as usize
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.r(xs.len())]
    }
    fn int(&mut self, d: usize) -> String {
        let leaf = d == 0 || self.r(3) == 0;
        if leaf {
            let mut pool = vec![
                "k",
                "1",
                "2",
                "a.count",
                "m.count",
                "r.n",
                "r.xs.count",
                "a[0]",
                "m[0][0]",
                "a[k]",
                "m[k][0]",
                "r.xs[k]",
            ];
            if self.in_loop {
                pool.push("i");
            }
            return self.pick(&pool).to_string();
        }
        match self.r(3) {
            0 => format!("({} + {})", self.int(d - 1), self.int(d - 1)),
            1 => format!("{}.count", self.list(d - 1)),
            _ => format!("{}[0]", self.list(d - 1)),
        }
    }
    fn list(&mut self, d: usize) -> String {
        let leaf = d == 0 || self.r(3) == 0;
        if leaf {
            return self
                .pick(&["a", "b", "r.xs", "q.xs", "m[0]", "m[1]", "n[0]", "[k, 1]"])
                .to_string();
        }
        match self.r(4) {
            0 => format!("({} + {})", self.list(d - 1), self.list(d - 1)),
            1 => format!("[{}, {}]", self.int(d - 1), self.int(d - 1)),
            2 => format!("mkl({}, {})", self.list(d - 1), self.int(d - 1)),
            _ => format!("({} + [{}])", self.list(d - 1), self.int(d - 1)),
        }
    }
    fn mat(&mut self, d: usize) -> String {
        let leaf = d == 0 || self.r(3) == 0 || (self.in_loop && !self.plus_in_loops);
        if leaf {
            return self.pick(&["m", "n", "[a, b]", "[m[0], m[1]]"]).to_string();
        }
        match self.r(3) {
            0 => format!("({} + {})", self.mat(d - 1), self.mat(d - 1)),
            1 => format!("[{}, {}]", self.list(d - 1), self.list(d - 1)),
            _ => format!("({} + [{}])", self.mat(d - 1), self.list(d - 1)),
        }
    }
    fn st(&mut self, d: usize) -> String {
        let leaf = d == 0 || self.r(3) == 0;
        if leaf {
            return self.pick(&["s", "t", "r.s", "q.s", "\"lit\"", "\"\""]).to_string();
        }
        format!("({} + {})", self.st(d - 1), self.st(d - 1))
    }
    fn strs(&mut self, d: usize) -> String {
        match if self.in_loop && !self.plus_in_loops {
            self.r(2)
        } else {
            self.r(3)
        } {
            0 => "xs".to_string(),
            1 => format!("[{}, {}]", self.st(d), self.st(d)),
            _ => format!("(xs + [{}])", self.st(d)),
        }
    }
    fn rec(&mut self, d: usize) -> String {
        match self.r(3) {
            0 => self.pick(&["r", "q"]).to_string(),
            1 => format!("R(xs: {}, s: {}, n: {})", self.list(d), self.st(d), self.int(d)),
            _ => "r".to_string(),
        }
    }
    fn un(&mut self, d: usize) -> String {
        match self.r(4) {
            0 => "u".to_string(),
            1 => format!(".a(ux: {})", self.list(d)),
            2 => format!(".b(bn: {}, bm: {})", self.int(d), self.int(d)),
            _ => format!(".c(us: {})", self.st(d)),
        }
    }
    fn stmts(&mut self, d: usize, n: usize) -> String {
        let mut out = String::new();
        for _ in 0..n {
            out += &self.stmt(d);
            out.push('\n');
        }
        out
    }
    fn stmt(&mut self, d: usize) -> String {
        self.ids += 1;
        let id = self.ids;
        let e = 2;
        let big = d > 0;
        let k = self.r(if big { 30 } else { 22 });
        match k {
            0 => format!("a = {}", self.list(e)),
            1 => format!("b = {}", self.list(e)),
            2 => format!("m = {}", self.mat(e)),
            3 => format!("n = {}", self.mat(e)),
            4 => format!("r = {}", self.rec(e)),
            5 => format!("q = {}", self.rec(e)),
            6 => format!("u = {}", self.un(e)),
            7 => format!("{} = {}", self.pick(&["s", "t"]), self.st(e)),
            8 => format!("xs = {}", self.strs(1)),
            9 => format!("k = {}", self.int(e)),
            10 => format!(
                "{}.push({})",
                self.pick(&["a", "b", "r.xs", "q.xs", "m[0]", "n[1]"]),
                self.int(e)
            ),
            11 => format!("{}.push({})", self.pick(&["m", "n"]), self.list(e)),
            12 => format!("xs.push({})", self.st(e)),
            13 => format!(
                "{}[0] = {}",
                self.pick(&["a", "b", "r.xs", "m[1]", "n[0]"]),
                self.int(e)
            ),
            14 => format!("{}[1] = {}", self.pick(&["m", "n"]), self.list(e)),
            15 => format!("r.xs = {}", self.list(e)),
            16 => format!("{} = {}", self.pick(&["r.s", "q.s"]), self.st(e)),
            17 => format!(
                "grow(&{}, {})",
                self.pick(&["a", "b", "r.xs", "q.xs", "m[0]", "n[1]"]),
                self.pick(&["k", "1"])
            ),
            18 => format!(
                "growm(&{}, {})",
                self.pick(&["m", "n"]),
                self.pick(&["a", "b", "r.xs", "[k]"])
            ),
            19 => format!("let w{id} = {}\nk = w{id}.count + k", self.list(e)),
            20 => format!(
                "k = match mayfail(&{}, k) {{\n.ok(v) => v\n.failed(e) => 0\n}}",
                self.pick(&["a", "b", "r.xs", "m[1]"])
            ),
            21 => self
                .pick(&[
                    "mix(a, &b, m)",
                    "mix(r.xs, &q.xs, n)",
                    "mix(m[0], &n[1], m)",
                    "mix(b, &a, n)",
                    "mix([k, 1], &r.xs, [a, b])",
                ])
                .to_string(),
            // control
            22 => format!(
                "if {} % 2 == 0 {{\n{}}} else {{\n{}}}",
                self.int(1),
                self.stmts(d - 1, 2),
                self.stmts(d - 1, 1)
            ),
            23 => {
                let was = self.in_loop;
                self.in_loop = true;
                let body = self.stmts(d - 1, 3);
                let exit = match self.r(4) {
                    0 => "if i == 1 { break }\n".to_string(),
                    1 => "if i == 1 { continue }\n".to_string(),
                    2 => "if i == 2 { return (a, b, m, n, r, q, u, s, t, xs, k) }\n".to_string(),
                    _ => String::new(),
                };
                self.in_loop = was;
                format!("for i in 0 ..< 3 {{\n{exit}{body}}}")
            }
            24 => {
                let was = self.in_loop;
                self.in_loop = true;
                let body = self.stmts(d - 1, 2);
                self.in_loop = was;
                format!("for i in {} {{\nif i == 1 {{ break }}\n{body}}}", self.list(1))
            }
            25 => {
                let was = self.in_loop;
                self.in_loop = true;
                let body = self.stmts(d - 1, 2);
                self.in_loop = was;
                format!("for ml in {} {{\n{body}a = ml + a\n}}", self.mat(1))
            }
            26 => format!(
                "match u {{\n.a(ux) => {{\n{}a = ux + a\n}}\n.b(bn, bm) => {{\n{}k = bn + bm\n}}\n.c(us) => {{\n{}s = us + s\n}}\n}}",
                self.stmts(d - 1, 2),
                self.stmts(d - 1, 1),
                self.stmts(d - 1, 1)
            ),
            27 => "if k > 4 { return (a, b, m, n, r, q, u, s, t, xs, k) }".to_string(),
            28 => format!("var z{id} = {}\nz{id}.push(k)\na = z{id}", self.list(e)),
            _ => format!(
                "let c{id} = {}\n{}.push(c{id}.n)",
                self.rec(e),
                self.pick(&["a", "r.xs"])
            ),
        }
    }
}

const PRELUDE: &str = "record R { xs: [int], s: String, n: int }
union U { a(ux: [int]), b(bn: int, bm: int), c(us: String) }
fn mkl(x: [int], k: int) -> [int] { var y = x\ny.push(k)\nreturn y }
fn grow(x: inout [int], k: int) { x.push(k)\nx.push(x.count) }
fn growm(x: inout [[int]], l: [int]) { x.push(l)\nx[0].push(x.count) }
fn mix(x: [int], y: inout [int], z: [[int]]) { y.push(x.count + z.count) }
fn mayfail(x: inout [int], k: int) -> int fails { x.push(k)\nif k > 3 { fail(\"big\") }\nreturn k }
";

fn gen_program(seed: u64) -> String {
    let mut g = Gen {
        s: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        depth: 0,
        ids: 0,
        in_loop: false,
        plus_in_loops: std::env::var("REV54C_NO_PLUS").is_err(),
    };
    let _ = g.depth;
    let body = g.stmts(2, 7);
    format!(
        "{PRELUDE}fn main() -> ([int], [int], [[int]], [[int]], R, R, U, String, String, [String], int) {{
var a = [1, 2]
var b = [3]
var m = [[1], [2, 3]]
var n = [[4], [5]]
var r = R(xs: [6], s: \"r\", n: 1)
var q = R(xs: [7], s: \"q\", n: 2)
var u: U = .a(ux: [8])
var s = \"s\"
var t = \"t\"
var xs = [\"x\"]
var k = 0
{body}return (a, b, m, n, r, q, u, s, t, xs, k)
}}"
    )
}

#[test]
fn generated_aliasing_programs_agree_with_bench_eval() {
    let count: u64 = std::env::var("REV54C_N")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let first: u64 = std::env::var("REV54C_FROM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let (mut ok, mut refused, mut unchecked, mut bad) = (0, 0, 0, Vec::new());
    let mut forms = std::collections::BTreeMap::<String, usize>::new();
    for seed in first..first + count {
        let src = gen_program(seed);
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        if !c.ok() {
            unchecked += 1;
            if std::env::var("REV54C_SHOW").is_ok() {
                println!("UNCHECKED {seed}: {:?}\n{src}", c.diagnostics.first());
            }
            continue;
        }
        match judge(&src) {
            Verdict::Agree => ok += 1,
            Verdict::Refused(w) => {
                refused += 1;
                *forms.entry(w).or_default() += 1;
            }
            Verdict::Differ(w) => bad.push(format!("seed {seed}\n{src}\n  {w}")),
        }
    }
    println!(
        "generated: agree {ok}, refused {refused}, unchecked {unchecked}, differ {}",
        bad.len()
    );
    for (f, n) in &forms {
        println!("  refused {n:4} {f}");
    }
    assert!(ok > count as usize / 4, "too few programs ran: {ok} of {count}");
    assert!(
        bad.is_empty(),
        "{} differ:\n{}",
        bad.len(),
        bad.iter().take(3).cloned().collect::<Vec<_>>().join("\n---\n")
    );
}

#[test]
fn scratch_program_from_env() {
    let Ok(path) = std::env::var("REV54C_FILE") else { return };
    let src = std::fs::read_to_string(path).unwrap();
    match judge(&src) {
        Verdict::Agree => println!("AGREE"),
        Verdict::Refused(w) => println!("REFUSED {w}"),
        Verdict::Differ(w) => println!("DIFFER {w}"),
    }
}
