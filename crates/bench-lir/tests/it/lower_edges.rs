//! Every checked integer operation and conversion at its trap edge, and the forms of the lowering
//! on small programs, each against bench-eval (value, trap kind and span, counts); and a program
//! with a form that is not compiled is `NotCompiled` naming the form and its span.

use crate::lir_common;
use crate::run_common;

use bench_rt::Budget;
use lir_common::*;
use run_common::*;
use std::collections::BTreeMap;

/// Both engines on `src`'s `main`; the LIR must compile it. Returns the tree's account.
fn same(src: &str) -> String {
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let b = Budget {
        steps: 5_000,
        depth: 50,
        cells: 5_000,
    };
    let t = tree(&c, "main", Vec::new(), b);
    let r = lir_run(&c, &p, "main", Vec::new(), b).unwrap_or_else(|e| panic!("{src}: {e}"));
    assert!(
        agree_n(&t, &r),
        "{src}\n  tree {}\n  lir  {}",
        account_n(&t),
        account_n(&r)
    );
    // And one short of each count it used.
    let n = t.counts;
    for cut in [
        Budget {
            steps: n.steps.saturating_sub(1),
            ..b
        },
        Budget {
            depth: n.depth.saturating_sub(1),
            ..b
        },
        Budget {
            cells: n.cells.saturating_sub(1),
            ..b
        },
    ] {
        let t = tree(&c, "main", Vec::new(), cut);
        let r = lir_run(&c, &p, "main", Vec::new(), cut).expect("compiled");
        assert!(
            agree_n(&t, &r),
            "{src} cut {cut:?}\n  tree {}\n  lir  {}",
            account_n(&t),
            account_n(&r)
        );
    }
    account_n(&t)
}

#[test]
fn integer_operations_at_their_edges() {
    let types = [
        ("int", vec!["-2147483648", "-1", "0", "1", "2", "46341", "2147483647"]),
        ("u8", vec!["0", "1", "2", "16", "255"]),
        ("u16", vec!["0", "1", "2", "256", "65535"]),
        ("i16", vec!["-32768", "-1", "0", "1", "2", "182", "32767"]),
        ("u32", vec!["0", "1", "2", "65536", "4294967295"]),
    ];
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut ran = 0;
    for (t, vals) in &types {
        for x in vals {
            for y in vals {
                for op in ["+", "-", "*", "/", "%", "**"] {
                    let src = format!("fn main() -> {t} {{ let a: {t} = {x}\nlet b: {t} = {y}\nreturn a {op} b }}");
                    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
                    if !c.ok() {
                        continue;
                    }
                    let acct = same(&src);
                    ran += 1;
                    let kind = acct
                        .split(';')
                        .next()
                        .unwrap_or("")
                        .split(' ')
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" ");
                    *seen.entry(kind).or_default() += 1;
                }
            }
        }
    }
    println!("ran {ran}: {seen:?}");
    for k in ["trap overflow", "trap division-by-zero", "trap negative-exponent"] {
        assert!(seen.keys().any(|s| s.starts_with(k)), "no {k}: {seen:?}");
    }
    assert!(ran > 400, "{ran}");
}

#[test]
fn unary_and_wrapping_operations_at_their_edges() {
    for t in ["int", "i16"] {
        let min = if t == "int" { "-2147483648" } else { "-32768" };
        same(&format!("fn main() -> {t} {{ let a: {t} = {min}\nreturn -a }}"));
        same(&format!("fn main() -> {t} {{ let a: {t} = {min}\nreturn abs(a) }}"));
        same(&format!("fn main() -> {t} {{ let a: {t} = 5\nreturn -a }}"));
    }
}

#[test]
fn conversions_at_their_edges() {
    for x in [
        "2.5",
        "3.0",
        "-1.0",
        "300.0",
        "256.0",
        "255.0",
        "nan",
        "inf",
        "-inf",
        "4294967296.0",
        "2147483648.0",
        "-0.0",
    ] {
        for t in ["int", "u8", "u16", "i16", "u32"] {
            same(&format!("fn main() -> {t} {{ let x: f64 = {x}\nreturn {t}(x) }}"));
        }
    }
    for x in ["-1", "0", "255", "256", "70000", "2147483647", "-2147483648"] {
        for t in ["u8", "u16", "i16", "u32", "f64"] {
            same(&format!("fn main() -> {t} {{ let n: int = {x}\nreturn {t}(n) }}"));
        }
    }
    same("fn main() -> int { let a: u16 = 7\nreturn int(a) + 1 }");
}

#[test]
fn forms_agree_with_bench_eval() {
    let cases = [
        "record P { x: int, y: f64 }\nfn main() -> f64 { var p = P(x: 1, y: 2.5)\np.x += 4\nreturn f64(p.x) * p.y }",
        "fn main() -> int { let t = (1, 2.5, true)\nreturn t.0 + (if t.2 { 3 } else { 4 }) }",
        "fn f(x: int) -> int? { if x > 2 { return x }\nreturn none }\nfn main() -> int { return (f(3) ?? 9) + (f(1) ?? 9) }",
        "enum Color { red, green, blue }\nfn main() -> int { let c = Color.green\nreturn match c {\n.red => 1\n.green => 2\n.blue => 3\n} }",
        "union Shape { circle(r: f64), rect(w: f64, h: f64) }\nfn area(s: Shape) -> f64 { return match s {\n.circle(r) => r * r * 3.0\n.rect(w, h) => w * h\n} }\nfn main() -> f64 { return area(.rect(w: 2.0, h: 3.5)) + area(.circle(r: 1.0)) }",
        "fn main() -> int { var i = 0\nvar s = 0\nwhile i < 10 { i += 1\nif i == 3 { continue }\nif i == 8 { break }\ns += i }\nreturn s }",
        "fn main() -> int { var s = 0\nfor i in 0 ..< 5 { for j in 0 ..< i { s += j } }\nreturn s }",
        "fn bump(x: inout int) { x += 1 }\nfn main() -> int { var a = 1\nbump(&a)\nbump(&a)\nreturn a }",
        "fn tick(c: inout int) -> int { c += 1\nreturn c }\nfn sub(a: int, b: int) -> int { return a - b }\nfn main() -> int { var c = 0\nreturn sub(tick(&c), tick(&c)) + c }",
        "enum E { done, other }\nrecord St { n: int }\nfn f(s: inout St, k: int) -> int fails E { s.n += 1\nif k == 0 { fail(E.done) }\nreturn try f(&s, k - 1) }\nfn main() -> (int, int) { var s = St(n: 0)\nlet r = match f(&s, 3) {\n.ok(v) => 0\n.failed(e) => 5\n}\nreturn (s.n, r) }",
        "fn fib(n: int) -> int { if n < 2 { return n }\nreturn fib(n - 1) + fib(n - 2) }\nfn main() -> int { return fib(12) }",
        "fn main() -> vec3 { let a = vec3(1.0, 2.0, 3.0)\nlet b = vec3(0.5, 0.5, 2.0)\nreturn a + cross(a, b) / 2.0 + normalize(a) * 2.0 + mix(a, b, 0.25) }",
        "fn main() -> (f32, f32) { let a = vec2f(1.5, 2.0)\nlet b = vec2f(0.5, 0.25)\nreturn (dot(a, b), length(a + b)) }",
        "fn main() -> f32 { let a: f32 = 0.1\nreturn a * a + 1.0 }",
        "fn main() -> f64 { return sin(1.0) + sqrt(2.0) + pow(2.0, 0.5) + 7.5 % 2.0 }",
        "fn main() -> int { return 1 / 0 }",
        "fn f(n: int) -> int { return f(n + 1) }\nfn main() -> int { return f(0) }",
    ];
    for src in cases {
        same(src);
    }
}

#[test]
fn a_form_that_is_not_compiled_is_named_with_its_span() {
    let src = "let K: int = 1 / 0\nfn main() -> int { return K }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    let p = lowered(&c, "main").expect("lowers to the IR");
    let n = lir_run(&c, &p, "main", Vec::new(), Budget::default()).expect_err("not compiled");
    assert!(n.form.contains("constant that traps"), "{n}");
    assert!(n.span.range.end > n.span.range.start, "{n}");
    // An unknown entry is not compiled either, and never an internal error.
    let n = bench_lir::lower::lower(&p, &["nope"]).expect_err("no entry");
    assert!(n.form.contains("entry"), "{n}");
}

#[test]
fn not_equal_between_a_nan_and_a_converted_number_is_true() {
    // Compared across types before the ruling that a comparison takes one number type.
    let a = same(
        "fn main() -> (bool, bool, bool) { let x: f64 = 0.0 / 0.0\nlet i = 1\nreturn (x != f64(i), x == f64(i), f64(i) != x) }",
    );
    assert!(a.contains("true, false, true"), "{a}");
}
