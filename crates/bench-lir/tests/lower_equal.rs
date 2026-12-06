//! `==`, string order, and SameValueZero `contains`, `indexOf` and `lastIndexOf` on
//! the LIR engine against bench-eval (value, trap, counts, every cut budget), over every heap type
//! and a generated set of edge values (`nan`, `-0`, empty, nested), then two 100,000-deep equal
//! values compared on a 256 KiB thread.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, Val};
use lir_common::*;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

#[test]
fn lists_tuples_records_optionals_and_unions_compare_by_content() {
    for src in [
        "fn main() -> (bool, bool, bool) { return ([1, 2] == [1, 2], [1, 2] == [1, 3], [1] != [1, 2]) }",
        "fn main() -> (bool, bool) { let a = [\"x\", \"y\"]\nreturn (a == [\"x\", \"y\"], a == [\"x\", \"z\"]) }",
        "fn main() -> (bool, bool, bool) { return ([[1], [2, 3]] == [[1], [2, 3]], [[1], []] == [[1], [0]], [[1]] != [[1]]) }",
        "fn main() -> (bool, bool) { return ((\"a\", [1]) == (\"a\", [1]), (\"a\", [1]) == (\"a\", [2])) }",
        "record P { x: f64, s: String, xs: [int] }\nfn main() -> (bool, bool) { let a = P(x: 1.5, s: \"a\", xs: [1])\nreturn (a == P(x: 1.5, s: \"a\", xs: [1]), a == P(x: 1.5, s: \"a\", xs: [2])) }",
        "fn main() -> (bool, bool, bool, bool) { let a: [int]? = [1]\nlet b: [int]? = none\nlet c: [int]? = [1]\nlet d: [int]? = [2]\nreturn (a == c, a == b, b == b, a == d) }",
        "union U { n(i: int), t(s: String), l(xs: [int]), z }\nfn main() -> (bool, bool, bool, bool, bool) { let a: U = .l(xs: [1, 2])\nlet b: U = .l(xs: [1, 2])\nlet c: U = .t(s: \"x\")\nlet d: U = .z\nlet e: U = .z\nreturn (a == b, a == c, c == c, d == e, a == d) }",
        "union L { nil, cons(h: int, t: L) }\nfn main() -> (bool, bool, bool) { let a: L = .cons(h: 1, t: .cons(h: 2, t: .nil))\nlet b: L = .cons(h: 1, t: .cons(h: 2, t: .nil))\nlet c: L = .cons(h: 1, t: .cons(h: 3, t: .nil))\nreturn (a == b, a == c, a != c) }",
        "record N { v: int, next: N?, tags: [String] }\nfn main() -> (bool, bool) { let a = N(v: 1, next: N(v: 2, next: none, tags: [\"x\"]), tags: [])\nlet b = N(v: 1, next: N(v: 2, next: none, tags: [\"x\"]), tags: [])\nlet c = N(v: 1, next: N(v: 2, next: none, tags: [\"y\"]), tags: [])\nreturn (a == b, a == c) }",
    ] {
        same(src);
    }
}

#[test]
fn floats_inside_structures_follow_ieee_for_equality() {
    for src in [
        "fn main() -> (bool, bool, bool) { let n = nan\nreturn ([n] == [n], [0.0] == [-0.0], n == n) }",
        "record P { x: f64, k: String }\nfn main() -> (bool, bool) { let a = P(x: nan, k: \"a\")\nreturn (a == a, P(x: 0.0, k: \"a\") == P(x: -0.0, k: \"a\")) }",
        "fn main() -> (bool, bool) { let a = [[nan], [1.0]]\nreturn (a == a, [[0.0]] == [[-0.0]]) }",
    ] {
        same(src);
    }
}

/// Every pair of the `values` as `a == b` and `a != b` of type `ty`, in one program (`decls` first).
fn all_pairs(decls: &str, ty: &str, values: &[&str]) {
    for (i, a) in values.iter().enumerate() {
        for (j, b) in values.iter().enumerate() {
            let src = format!(
                "{decls}fn main() -> (bool, bool) {{ let a: {ty} = {a}\nlet b: {ty} = {b}\nreturn (a == b, a != b) }} // {i} {j}"
            );
            same(&src);
        }
    }
}

#[test]
fn generated_edge_values_agree_for_every_pair() {
    all_pairs("", "f64", &["0.0", "-0.0", "nan", "1.0", "inf"]);
    all_pairs("", "String", &["\"\"", "\"a\"", "\"ab\"", "\"é\"", "\"z\""]);
    all_pairs(
        "",
        "[f64]",
        &["[]", "[0.0]", "[-0.0]", "[nan]", "[nan, 1.0]", "[1.0, nan]"],
    );
    all_pairs(
        "",
        "[String]",
        &["[]", "[\"\"]", "[\"a\"]", "[\"a\", \"b\"]", "[\"a\", \"\"]"],
    );
    all_pairs("", "[[int]]", &["[]", "[[]]", "[[1]]", "[[1], []]", "[[], [1]]"]);
    all_pairs(
        "",
        "(String, [f64])",
        &["(\"\", [])", "(\"a\", [nan])", "(\"a\", [-0.0])", "(\"a\", [0.0])"],
    );
    all_pairs("", "[int]?", &["none", "[]", "[1]", "[1, 2]"]);
    all_pairs(
        "union U { a, b(x: f64), c(s: String, xs: [f64]) }\n",
        "U",
        &[
            ".a",
            ".b(x: nan)",
            ".b(x: 0.0)",
            ".b(x: -0.0)",
            ".c(s: \"\", xs: [])",
            ".c(s: \"s\", xs: [nan])",
            ".c(s: \"s\", xs: [0.0])",
        ],
    );
    all_pairs(
        "union L { nil, cons(h: f64, t: L) }\n",
        "L",
        &[
            ".nil",
            ".cons(h: 1.0, t: .nil)",
            ".cons(h: nan, t: .nil)",
            ".cons(h: 1.0, t: .cons(h: 2.0, t: .nil))",
            ".cons(h: -0.0, t: .nil)",
            ".cons(h: 0.0, t: .nil)",
        ],
    );
}

#[test]
fn strings_order_by_code_point() {
    for src in [
        "fn main() -> (bool, bool, bool, bool) { return (\"a\" < \"b\", \"abc\" < \"abd\", \"ab\" < \"abc\", \"abc\" < \"ab\") }",
        "fn main() -> (bool, bool, bool, bool) { return (\"\" < \"a\", \"b\" >= \"b\", \"b\" <= \"a\", \"b\" > \"a\") }",
        "fn main() -> (bool, bool, bool, bool) { return (\"é\" > \"z\", \"😀\" > \"\u{ff}\", \"é\" < \"z\", \"😀\" > \"é\") }",
        "fn main() -> int { var n = 0\nfor w in [\"b\", \"a\", \"c\", \"ab\"] { if w < \"b\" { n += 1 } }\nreturn n }",
        "fn pick(a: String, b: String) -> String { if a < b { return a }\nreturn b }\nfn main() -> String { return pick(\"x\" + \"y\", \"x\" + \"z\") }",
    ] {
        same(src);
    }
}

#[test]
fn contains_and_index_of_use_same_value_zero_inside_records_and_lists() {
    for src in [
        "fn main() -> (bool, int?, int?, int?) { let xs = [1.0, nan, -0.0, nan]\nreturn (xs.contains(nan), xs.indexOf(nan), xs.lastIndexOf(nan), xs.indexOf(0.0)) }",
        "fn main() -> (bool, bool, int?, int?) { let xs: [int] = []\nreturn (xs.contains(1), [1, 2, 3].contains(3), [1, 2, 3].indexOf(4), [1, 2, 1].lastIndexOf(1)) }",
        "record P { x: f64, k: String }\nfn main() -> (bool, int?, int?) { let xs = [P(x: nan, k: \"a\"), P(x: -0.0, k: \"b\")]\nreturn (xs.contains(P(x: nan, k: \"a\")), xs.indexOf(P(x: 0.0, k: \"b\")), xs.lastIndexOf(P(x: nan, k: \"c\"))) }",
        "fn main() -> (bool, int?, int?) { let xs = [[nan], [0.0], [nan]]\nreturn (xs.contains([-0.0]), xs.indexOf([nan]), xs.lastIndexOf([nan])) }",
        "fn main() -> (bool, int?, int?) { let xs = [\"a\", \"b\", \"a\"]\nreturn (xs.contains(\"b\"), xs.indexOf(\"a\"), xs.lastIndexOf(\"a\")) }",
        "fn main() -> (bool, int?) { let xs = [(1, nan), (2, 0.0)]\nreturn (xs.contains((1, nan)), xs.indexOf((2, -0.0))) }",
        "union L { nil, cons(h: f64, t: L) }\nfn main() -> (bool, int?) { let xs: [L] = [.nil, .cons(h: nan, t: .nil)]\nreturn (xs.contains(.cons(h: nan, t: .nil)), xs.indexOf(.nil)) }",
    ] {
        same(src);
    }
}

fn deep_program() -> (bench_check::Checked, bench_ir::Program) {
    let src = "bench 1\nunion L { nil, cons(h: f64, t: L) }\nfn build(n: int, last: f64) -> L { var l: L = .cons(h: last, t: .nil)\nfor i in 0 ..< n { l = .cons(h: 1.0, t: l) }\nreturn l }\nfn same(n: int, a: f64, b: f64) -> bool { return build(n, a) == build(n, b) }\nfn has(n: int, a: f64) -> bool { let xs: [L] = [.nil, build(n, a)]\nreturn xs.contains(build(n, a)) }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = bench_ir::lower(&c, &["same", "has"]).expect("lowers");
    (c, p)
}

#[test]
fn two_100000_deep_equal_values_compare_on_a_256_kib_stack() {
    let out = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            let (c, p) = deep_program();
            let big = Budget {
                steps: 100_000_000,
                depth: 100,
                cells: 100_000_000,
            };
            let mut e = LirEngine::new(&p, &["same", "has"]).expect("compiled").with_checked(&c);
            let mut run = |entry: &str, args: Vec<Val>| {
                let r = e.execute(entry, args, big);
                assert_eq!(e.live_blocks(), Some(0), "{entry}");
                match r.result {
                    Ok(Outcome::Value(Val::Bool(b))) => b,
                    other => panic!("{entry}: {other:?}"),
                }
            };
            let n = || Val::Int(100_000);
            let f = Val::F64;
            (
                run("same", vec![n(), f(2.0), f(2.0)]),
                run("same", vec![n(), f(2.0), f(3.0)]),
                // a `nan` at the bottom: unequal to itself under `==`
                run("same", vec![n(), f(f64::NAN), f(f64::NAN)]),
                // and equal to itself for `contains`
                run("has", vec![n(), f(f64::NAN)]),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(out, (true, false, false, true));
}

#[test]
fn contains_and_index_of_are_native_not_bridged() {
    let src = "bench 1\nfn main() -> (bool, int?, int?) { let xs = [[nan], [0.0], [nan]]\nreturn (xs.contains([-0.0]), xs.indexOf([nan]), xs.lastIndexOf([nan])) }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = run_common::lowered(&c, "main").expect("lowers");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiled").with_checked(&c);
    let r = e.execute("main", Vec::new(), B);
    assert!(matches!(r.result, Ok(Outcome::Value(_))), "{:?}", r.result);
    assert_eq!(e.bridge_calls(), Vec::<(String, u64)>::new(), "no primitive is bridged");
}
