//! Probes from the independent review of commits 23f8eb41 and 70d6e3c8 (rev51b-ir): compound
//! stores to default map entries, place spans, closure-union sharing. Each program runs under the
//! default budget and every small cut of each budget; the engines must agree exactly.

mod run_common;

use bench_rt::Budget;
use run_common::*;

/// The first difference as `Err`, or the IR's account under the default budget.
fn probe(src: &str) -> Result<String, String> {
    let full_src = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full_src);
    if !c.ok() {
        return Err(format!("does not check: {:?}\n{src}", c.diagnostics));
    }
    let p = lowered(&c, "main").map_err(|e| format!("does not lower: {e}\n{src}"))?;
    let full = Budget::default();
    let mut budgets = vec![full];
    for n in 0..24 {
        budgets.push(Budget { steps: n, ..full });
        budgets.push(Budget {
            depth: n as u32 / 4,
            ..full
        });
        budgets.push(Budget { cells: n, ..full });
    }
    for b in budgets {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        if !agree(&t, &i) {
            return Err(format!(
                "under {b:?}\n  tree {}\n  ir   {}\n{src}",
                account(&t),
                account(&i)
            ));
        }
    }
    Ok(account(&ir(&c, &p, "main", Vec::new(), full)))
}

fn all(srcs: &[&str]) {
    let bad: Vec<String> = srcs.iter().filter_map(|s| probe(s).err()).collect();
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n\n"));
}

#[test]
fn nested_default_compound_orders_agree() {
    all(&[
        // a plain store through defaults: the keys are added after the value runs
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 0] = 1 / 0\nreturn m.count }",
        "fn z(n: int) -> int { return 10 / n }\nfn main() -> int { var m: [int: [int]] = []\nm[1, default: []].push(z(0))\nreturn m.count }",
        "fn main() -> int { var m: [int: [int]] = []\nm[1, default: []][0] = 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 2147483647] += 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = [1: []]\nm[1, default: []][2, default: 2147483647] += 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = [1: [2: 5]]\nm[1, default: []][2, default: 0] += 3\nreturn m[1, default: []][2, default: 0] }",
        "fn z(n: int) -> int { return 10 / n }\nfn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 0] += z(0)\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 0] /= 0\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 7] /= 2\nreturn m[1, default: []][2, default: 0] }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 7] *= 2147483647\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 7] -= 1\nm[1, default: []][2, default: 7] -= 1\nm[1, default: []][3, default: 7] -= 1\nreturn m[1, default: []][2, default: 0] + m[1, default: []][3, default: 0] }",
        "fn main() -> int { var m: [int: [int: [int]]] = []\nm[1, default: []][2, default: []].push(1 / 0)\nreturn m.count }",
        "fn main() -> int { var m: [int: [int]] = []\nm[1, default: []][5] += 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int]] = []\nm[1, default: [0]][0] += 1\nreturn m[1, default: [0]][0] }",
        "fn main() -> int { var m: [int: [int]] = []\nm[1, default: [0]][0] = 9\nreturn m[1, default: [0]][0] }",
        "fn main() -> int { var m: [int: int] = [1: 1]\nm[1, default: 1 / 0] += 1\nreturn m[1] ?? 0 }",
        "fn main() -> int { var m: [int: int] = []\nm[1, default: 1 / 0] += 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 1 / 0] += 1\nreturn m.count }",
        "fn main() -> int { var m: [int: int] = []\nm[1 / 0, default: 0] += 1\nreturn m.count }",
        "fn main() -> int { var m: [int: int] = []\nm[1, default: 0] += 1 / 0\nreturn m.count }",
        "fn main() -> String { var m: [int: String] = []\nm[1, default: \"a\"] += \"b\"\nm[1, default: \"a\"] += \"c\"\nreturn m[1] ?? \"\" }",
        "fn main() -> f64 { var m: [int: f64] = []\nm[1, default: 0.5] *= 3.0\nm[2, default: -0.0] += -0.0\nreturn (m[1] ?? 0.0) + (m[2] ?? 0.0) }",
        "fn main() -> u8 { var m: [int: u8] = []\nm[1, default: 250] += 10\nreturn m[1] ?? 0 }",
        "fn bump(x: inout int, d: int) { x += d }\nfn main() -> int { var m: [int: [int]] = []\nbump(&m[1, default: [1]][3], 1)\nreturn m.count }",
        "fn f(m: [int: int]) -> int { return m.count }\nfn main() -> int { var m: [int: int] = []\nm[1, default: 0] += f(m)\nreturn m[1] ?? 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var m: [int: R] = []\nm[1, default: R(a: 1, xs: [])].a += 5\nreturn m[1, default: R(a: 0, xs: [])].a }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var m: [int: R] = []\nm[1, default: R(a: 2147483647, xs: [])].a += 1\nreturn m.count }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var m: [int: R] = []\nm[1, default: R(a: 1, xs: [])].xs[2] += 1\nreturn m.count }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var m: [int: R] = []\nm[1, default: R(a: 1, xs: [1])].xs[0] += 1\nreturn m[1, default: R(a: 0, xs: [0])].xs[0] }",
    ]);
}

#[test]
fn place_spans_with_parentheses_and_chains_agree() {
    all(&[
        "fn main() -> int { var xs = [1, 2]\n(xs)[5] = 3\nreturn 0 }",
        "fn main() -> int { var xs = [1, 2]\n(xs[5]) = 3\nreturn 0 }",
        "fn main() -> int { var xs = [1, 2]\n((xs))[5] += 3\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\nxs[1][5] = 3\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\n(xs[1])[5] = 3\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\nxs[7][0] = 3\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\nxs[7][0] += 3\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\nxs[1].push(1 / 0)\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\nxs[7].push(1)\nreturn 0 }",
        "fn main() -> int { var xs = [[1], [2]]\n(xs[7]).push(1)\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var r = R(a: 1, xs: [1])\nr.xs[9] = 1\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var r = R(a: 1, xs: [1])\n(r).xs[9] = 1\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var r = R(a: 1, xs: [1])\n(r.xs)[9] += 1\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var r = R(a: 1, xs: [1])\nr.xs.push(1 / 0)\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var rs = [R(a: 1, xs: [1])]\nrs[0].xs[3] = 1\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var rs = [R(a: 1, xs: [1])]\nrs[2].xs[0] = 1\nreturn 0 }",
        "record R { a: int, xs: [int] }\nfn main() -> int { var rs = [R(a: 1, xs: [1])]\nrs[2].a += 1\nreturn 0 }",
        "fn main() -> int { var t = ([1], 2)\nt.0[4] = 1\nreturn 0 }",
        "fn main() -> int { var t = ([1], 2)\n(t.0)[4] += 1\nreturn 0 }",
        "fn bump(x: inout int) { x += 1 }\nfn main() -> int { var xs = [1]\nbump(&(xs[3]))\nreturn 0 }",
        "fn bump(x: inout int) { x += 1 }\nfn main() -> int { var xs = [[1]]\nbump(&xs[0][3])\nreturn 0 }",
        "fn bump(x: inout int) { x += 1 }\nfn main() -> int { var xs = [[1]]\nbump(&xs[2][0])\nreturn 0 }",
        "fn main() -> int { var m: [int: int] = []\n(m)[1, default: 1 / 0] += 1\nreturn 0 }",
        "fn main() -> int { var m: [int: int] = []\n(m[1, default: 2147483647]) += 1\nreturn 0 }",
        "fn main() -> int { var m: [int: int] = []\n(m[1, default: 5]) += 1\nreturn m[1] ?? 0 }",
        "fn main() -> int { var m: [int: [int]] = []\n(m[1, default: []]).push(1)\nreturn m[1, default: []].count }",
        "fn main() -> int { var m: [int: [int]] = []\nm[1, default: []].push(1 / 0)\nreturn m.count }",
        "fn main() -> int { var m: [int: [int]] = []\n(m[1, default: []])[3] = 1\nreturn m.count }",
    ]);
}

#[test]
fn place_spans_under_calls_and_loops_agree() {
    all(&[
        "fn main() -> int { var xs = [[1, 2], [3]]\nreturn xs.map((r) => r[5]).count }",
        "fn main() -> int { var xs = [1, 2]\nvar t = 0\nfor i in 0 ..< 3 { xs[i] += 1\nt += xs[i] }\nreturn t }",
        "fn main() -> int { var xs = [[1, 2], [3]]\nfor i in 0 ..< 3 { xs[i][0] += 1 }\nreturn 0 }",
        "fn f(xs: inout [int]) { xs[9] = 1 }\nfn main() -> int { var xs = [1]\nf(&xs)\nreturn 0 }",
        "fn f(xs: inout [int]) { xs[9] += 1 }\nfn main() -> int { var xs = [1]\nf(&xs)\nreturn 0 }",
        "fn main() -> int { var xs = [3, 1, 2]\nxs.swapAt(0, 5)\nreturn 0 }",
        "fn main() -> int { var xs = [[3, 1, 2]]\nxs[0].swapAt(0, 5)\nreturn 0 }",
        "fn main() -> int { var xs = [[3, 1, 2]]\nxs[1].swapAt(0, 5)\nreturn 0 }",
        "fn main() -> int { var xs: [[int]] = [[]]\nlet y = xs[0].removeLast()\nreturn y }",
        "fn main() -> int { var xs: [[int]] = [[]]\nlet y = xs[3].removeLast()\nreturn y }",
    ]);
}

#[test]
fn choice_unions_shared_across_specializations_agree() {
    all(&[
        // a choice inside a lambda lifted at two sites
        "fn app(f: (int) -> int, x: int) -> int { return f(x) }\nfn twice(g: (bool) -> int) -> int { return g(true) + g(false) }\nfn main() -> int { let k = 3\nlet xs = [1, 2]\nlet a = (c: bool) => app(if c { (y: int) => y + k } else { (y: int) => y - 1 }, 1)\nlet b = (c: bool) => app(if c { (y: int) => y * xs.count } else { (y: int) => y }, 7)\nreturn twice(a) + twice(b) + twice(a) }",
        "fn app(f: (int) -> int, x: int) -> int { return f(x) }\nfn twice(g: (bool) -> int) -> int { return g(true) + g(false) }\nfn main() -> int { let k = 0\nlet a = (c: bool) => app(if c { (y: int) => 10 / (y - k) } else { (y: int) => y - 1 }, 0)\nreturn twice(a) }",
        // the same lambda with a choice, lifted at two call sites with different closures passed on
        "fn app(f: (int) -> int, x: int) -> int { return f(x) }\nfn go(h: (int) -> int, c: bool) -> int { let g = if c { h } else { (y: int) => h(y) + 1 }\nreturn app(g, 5) }\nfn main() -> int { let k = 3\nlet xs = [1, 2]\nreturn go((x) => x + k, true) + go((x) => x * xs.count, false) + go((x) => x, true) + go((x) => x, false) }",
        // a choice in a generic function whose arms capture values of the type parameter
        "fn go<T>(c: bool, v: T, w: T, f: (T) -> T) -> T { let h = if c { (x: T) => f(v) } else { (x: T) => f(w) }\nreturn h(v) }\nfn main() -> (int, String, bool) { let k = 4\nreturn (go(true, 1, 2, (x) => x + k), go(false, \"a\", \"b\", (s) => s + \"!\"), go(true, true, false, (b) => !b)) }",
        "fn go<T>(c: bool, v: T, w: T, f: (T) -> T) -> T { let h = if c { (x: T) => f(v) } else { (x: T) => f(w) }\nreturn h(v) }\nfn main() -> (int, int) { let k = 4\nlet xs = [1, 2, 3]\nreturn (go(true, 1, 2, (x) => x + k), go(false, 1, 2, (x) => x * xs.count + go(true, 5, 6, (y) => y - k))) }",
        "fn go<T>(c: bool, v: T, w: T, f: (T) -> T) -> T { let h = if c { (x: T) => f(v) } else { (x: T) => f(w) }\nreturn h(v) }\nfn main() -> int { return go(true, 1, 0, (x) => 10 / x) + go(false, 1, 0, (x) => 10 / x) }",
        // recursion where the choice's arms capture a parameter that is itself a union
        "fn r(f: (int) -> int, n: int) -> int { if n == 0 { return f(1) }\nlet g = if n % 2 == 0 { f } else { (x: int) => f(x) + n }\nreturn r(g, n - 1) }\nfn main() -> int { let k = 3\nreturn r((x) => x + k, 4) + r((x) => x * 2, 3) + r((x) => 100 / (x - 1), 2) }",
        "fn r(f: (int) -> int, n: int) -> int { if n == 0 { return f(1) }\nlet g = if n % 2 == 0 { f } else { (x: int) => f(x) + n }\nreturn r(g, n - 1) }\nfn main() -> int { return r((x) => 100 / (x - 1), 3) }",
        // the same choice site reached from two callers with different capture shapes
        "fn sel(c: bool, f: (int) -> int, g: (int) -> int) -> int { let h = if c { f } else { g }\nreturn h(2) }\nfn main() -> int { let k = 9\nlet s = [1, 2, 3]\nreturn sel(true, (x) => x + k, (x) => x) + sel(false, (x) => x * s.count, (x) => x - 1) + sel(true, (x) => x, (x) => x) }",
        "fn sel(c: bool, f: (int) -> int, g: (int) -> int) -> int { let h = if c { f } else { g }\nreturn h(0) }\nfn main() -> int { return sel(true, (x) => 1 / x, (x) => x) + sel(false, (x) => 1 / x, (x) => x) }",
        "fn sel<T>(i: int, a: (T) -> T, b: (T) -> T, v: T) -> T { let h = match i % 3 {\n0 => a\n1 => b\n_ => (x: T) => a(b(x))\n}\nreturn h(v) }\nfn main() -> (int, String) { var t = 0\nvar s = \"\"\nfor i in 0 ..< 6 { t += sel(i, (x: int) => x + i, (x: int) => x * 2, 1)\ns += sel(i, (x: String) => x + \"a\", (x: String) => x + \"b\", \"\") }\nreturn (t, s) }",
    ]);
}

/// Both engines at every cells budget 0..=4, as Err on the first difference.
fn cells_cut(src: &str) -> Result<(), String> {
    let c = checked(src);
    let p = lowered(&c, "main").map_err(|e| format!("does not lower: {e}"))?;
    for cells in 0..=4 {
        let b = Budget {
            cells,
            ..Budget::default()
        };
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        if !agree(&t, &i) {
            return Err(format!(
                "cells {cells}\n  tree {}\n  ir   {}\n{src}",
                account(&t),
                account(&i)
            ));
        }
    }
    Ok(())
}

/// bench-eval charges a place's new map keys together, after the whole walk; the IR charges each
/// key as it is added. Under a cells budget the walk's first key already passes, a walk that adds
/// two keys counts 2 cells in bench-eval and 1 in the IR (same trap kind and span).
#[test]
#[ignore = "red probe: vYsBiJ"]
fn red_probe_two_keys_added_by_one_place_charge_together() {
    for src in [
        "fn main() -> int { var m: [int: [int: [int]]] = []\nm[1, default: []][2, default: []].push(3)\nreturn 0 }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 3] = 3\nreturn 0 }",
        "fn bump(x: inout int, d: int) { x += d }\nfn main() -> int { var m: [int: [int: int]] = []\nbump(&m[1, default: []][2, default: 5], 1)\nreturn 0 }",
    ] {
        cells_cut(src).unwrap();
    }
}

/// `[lines.eval-order]`: arguments left to right. bench-eval walks an `inout` place when it
/// reaches the argument, so the key it adds is there before a later argument runs; the IR runs the
/// later arguments first. The trap is the same, the cells count differs (1 in bench-eval, 0 in the
/// IR).
#[test]
#[ignore = "red probe: vYsBiJ"]
fn red_probe_inout_place_default_is_added_before_a_later_argument_runs() {
    cells_cut(
        "fn bump(x: inout int, d: int) { x += d }\nfn main() -> int { var m: [int: int] = []\nbump(&m[1, default: 0], 1 / 0)\nreturn m.count }",
    )
    .unwrap();
}

/// The same, seen in a value: a later argument that fails (not a trap) leaves the key in the
/// caller's map in bench-eval and not in the IR.
#[test]
#[ignore = "red probe: vYsBiJ"]
fn red_probe_inout_place_key_survives_a_failing_later_argument() {
    let src = "fn bump(x: inout int, d: int) { x += d }\nfn f(d: int) -> int fails { fail(\"no\") }\nfn g(m: inout [int: int]) -> int fails { bump(&m[1, default: 0], try f(0))\nreturn 0 }\nfn main() -> int { var m: [int: int] = []\nlet r = match g(&m) {\n.ok(v) => 0\n.failed(e) => 1\n}\nreturn m.count * 10 + r }";
    let r = probe(src);
    assert!(r.is_ok(), "{}", r.unwrap_err());
}
