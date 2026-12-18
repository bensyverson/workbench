//! Probes from review 54b of the lowering and the LIR engine: each one tries to make the engine
//! differ from bench-eval. A probe for a finding left open is `red_probe_*` and ignored.

use crate::lir_common;
use crate::run_common;

use bench_rt::Budget;
use lir_common::*;
use run_common::*;

fn budget() -> Budget {
    Budget {
        steps: 5_000,
        depth: 50,
        cells: 5_000,
    }
}

/// Both engines on `src`'s `main` at the default budget and each count one short. `Ok(true)` when
/// they agree, `Ok(false)` when the lowering refuses, `Err(report)` on a difference.
fn compare(src: &str) -> Result<bool, String> {
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    if !c.ok() {
        return Ok(false);
    }
    let Ok(p) = lowered(&c, "main") else { return Ok(false) };
    if bench_lir::lower::lower(&p, &["main"]).is_err() {
        return Ok(false);
    }
    let b = budget();
    let t = tree(&c, "main", Vec::new(), b);
    let Ok(r) = lir_run(&c, &p, "main", Vec::new(), b) else {
        return Ok(false);
    };
    if !agree_n(&t, &r) {
        return Err(format!("{src}\n  tree {}\n  lir  {}", account_n(&t), account_n(&r)));
    }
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
        if !agree_n(&t, &r) {
            return Err(format!(
                "{src} cut {cut:?}\n  tree {}\n  lir  {}",
                account_n(&t),
                account_n(&r)
            ));
        }
    }
    Ok(true)
}

fn sweep(srcs: Vec<String>) -> (usize, usize, Vec<String>) {
    let (mut ran, mut refused, mut bad) = (0, 0, Vec::new());
    for s in srcs {
        match compare(&s) {
            Ok(true) => ran += 1,
            Ok(false) => refused += 1,
            Err(e) => bad.push(e),
        }
    }
    (ran, refused, bad)
}

fn report(name: &str, (ran, refused, bad): (usize, usize, Vec<String>)) {
    println!("{name}: ran {ran}, refused/unchecked {refused}, differ {}", bad.len());
    assert!(
        bad.is_empty(),
        "{} differ:\n{}",
        bad.len(),
        bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
    );
}

const INTS: [(&str, &[&str]); 5] = [
    (
        "int",
        &[
            "-2147483648",
            "-2147483647",
            "-1",
            "0",
            "1",
            "2",
            "31",
            "32",
            "33",
            "46340",
            "46341",
            "2147483647",
        ],
    ),
    (
        "u8",
        &["0", "1", "2", "7", "8", "9", "15", "16", "17", "31", "32", "128", "255"],
    ),
    (
        "u16",
        &["0", "1", "2", "15", "16", "17", "31", "32", "256", "32768", "65535"],
    ),
    (
        "i16",
        &[
            "-32768", "-32767", "-1", "0", "1", "2", "15", "16", "17", "31", "32", "182", "32767",
        ],
    ),
    (
        "u32",
        &[
            "0",
            "1",
            "2",
            "15",
            "16",
            "31",
            "32",
            "33",
            "65535",
            "65536",
            "2147483648",
            "4294967295",
        ],
    ),
];

#[test]
#[ignore = "prerelease"]
fn every_integer_operator_at_its_edges() {
    let mut srcs = Vec::new();
    for (t, vals) in INTS {
        for x in vals {
            for y in vals {
                for op in [
                    "+", "-", "*", "/", "%", "**", "+%", "-%", "*%", "+|", "-|", "&", "|", "^", "<<", ">>", "<", "<=",
                    "==", "!=", ">", ">=",
                ] {
                    srcs.push(format!(
                        "fn main() -> {} {{ let a: {t} = {x}\nlet b: {t} = {y}\nreturn a {op} b }}",
                        if matches!(op, "<" | "<=" | "==" | "!=" | ">" | ">=") {
                            "bool"
                        } else {
                            t
                        }
                    ));
                }
            }
        }
    }
    report("int ops", sweep(srcs));
}

#[test]
fn every_unary_and_compound_form() {
    let mut srcs = Vec::new();
    for (t, vals) in INTS {
        for x in vals {
            for e in ["-a", "~a", "abs(a)", "min(a, 3)", "max(a, 3)", "min(a, a)", "a / 2 * 2"] {
                srcs.push(format!("fn main() -> {t} {{ let a: {t} = {x}\nreturn {e} }}"));
            }
            for op in [
                "+=", "-=", "*=", "/=", "%=", "<<=", ">>=", "&=", "|=", "^=", "+%=", "-%=", "*%=",
            ] {
                srcs.push(format!("fn main() -> {t} {{ var a: {t} = {x}\na {op} 3\nreturn a }}"));
            }
        }
    }
    report("unary", sweep(srcs));
}

fn lit(t: &str, x: &str) -> String {
    if t == "f32" { format!("f32({x})") } else { x.to_string() }
}

const FLOATS: [&str; 18] = [
    "0.0",
    "-0.0",
    "1.0",
    "-1.0",
    "0.5",
    "-0.5",
    "2.5",
    "-2.5",
    "3.5",
    "1e300",
    "-1e300",
    "nan",
    "inf",
    "-inf",
    "16777217.0",
    "1e-320",
    "1e-40",
    "3.4e38",
];

#[test]
#[ignore = "prerelease"]
fn float_operators_and_prims() {
    let mut srcs = Vec::new();
    for t in ["f64", "f32"] {
        for x in FLOATS {
            let x = &lit(t, x);
            for y in FLOATS {
                let y = &lit(t, y);
                for op in ["+", "-", "*", "/", "%", "<", "<=", "==", "!=", ">", ">="] {
                    let r = if matches!(op, "<" | "<=" | "==" | "!=" | ">" | ">=") {
                        "bool"
                    } else {
                        t
                    };
                    srcs.push(format!(
                        "fn main() -> {r} {{ let a: {t} = {x}\nlet b: {t} = {y}\nreturn a {op} b }}"
                    ));
                }
                for f in ["min", "max", "pow", "atan2", "hypot", "mix(a, b, 0.25)"] {
                    let e = if f.starts_with("mix") {
                        f.to_string()
                    } else {
                        format!("{f}(a, b)")
                    };
                    srcs.push(format!(
                        "fn main() -> {t} {{ let a: {t} = {x}\nlet b: {t} = {y}\nreturn {e} }}"
                    ));
                }
            }
            for f in [
                "-a",
                "abs(a)",
                "floor(a)",
                "ceil(a)",
                "trunc(a)",
                "sqrt(a)",
                "exp(a)",
                "log(a)",
                "sin(a)",
                "cos(a)",
                "tan(a)",
                "sign(a)",
                "roundHalfUp(a)",
                "roundHalfAway(a)",
                "roundHalfEven(a)",
                "hypot(a, a, a)",
            ] {
                srcs.push(format!("fn main() -> {t} {{ let a: {t} = {x}\nreturn {f} }}"));
            }
            for f in ["isNan(a)", "isFinite(a)"] {
                srcs.push(format!("fn main() -> bool {{ let a: {t} = {x}\nreturn {f} }}"));
            }
        }
    }
    report("floats", sweep(srcs));
}

#[test]
fn float_conversions() {
    let mut srcs = Vec::new();
    for x in FLOATS {
        for t in ["int", "u8", "u16", "i16", "u32"] {
            srcs.push(format!("fn main() -> {t} {{ let x: f64 = {x}\nreturn {t}(x) }}"));
            srcs.push(format!("fn main() -> {t} {{ let x: f32 = f32({x})\nreturn {t}(x) }}"));
        }
        srcs.push(format!("fn main() -> f32 {{ let x: f64 = {x}\nreturn f32(x) }}"));
        srcs.push(format!("fn main() -> f64 {{ let x: f32 = f32({x})\nreturn f64(x) }}"));
    }
    for (t, vals) in INTS {
        for x in vals {
            for to in ["f64", "f32", "int", "u8", "u16", "i16", "u32"] {
                srcs.push(format!("fn main() -> {to} {{ let n: {t} = {x}\nreturn {to}(n) }}"));
            }
        }
    }
    report("conversions", sweep(srcs));
}

fn programs(label: &str, srcs: &[&str]) {
    let (mut ran, mut refused, mut bad) = (0, Vec::new(), Vec::new());
    for s in srcs {
        let full = format!("bench 1\n{s}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() {
            println!(
                "DOES NOT CHECK: {s}\n  {:?}",
                c.diagnostics.first().map(|d| d.diagnostic.message.clone())
            );
            continue;
        }
        if let Ok(p) = lowered(&c, "main")
            && let Err(n) = bench_lir::lower::lower(&p, &["main"])
        {
            refused.push(format!("{}: {s}", n.form));
            continue;
        }
        match compare(s) {
            Ok(true) => ran += 1,
            Ok(false) => refused.push(format!("(lowering to IR): {s}")),
            Err(e) => bad.push(e),
        }
    }
    println!("{label}: ran {ran}, refused {}:\n{}", refused.len(), refused.join("\n"));
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn control_and_data_forms() {
    programs(
        "forms",
        &[
            // evaluation order, inout, aliasing
            "fn bump(x: inout int, d: int) -> int { x += d\nreturn x }\nfn main() -> (int, int, int) { var a = 1\nlet t = (a, bump(&a, 10), a)\nreturn t }",
            "fn bump(x: inout int, d: int) -> int { x += d\nreturn x }\nfn main() -> int { var a = 1\nreturn a + bump(&a, 10) * a }",
            "fn bump(x: inout int) -> int { x += 1\nreturn x }\nfn main() -> int { var a = 1\nlet b = if a == 1 { bump(&a) } else { 0 }\nreturn a * 100 + b }",
            "record P { x: int, y: int }\nfn setx(p: inout P, v: int) -> int { p.x = v\nreturn p.y }\nfn main() -> P { var p = P(x: 1, y: 2)\nlet q = P(x: p.x, y: setx(&p, 9))\nreturn .(x: q.x * 10 + p.x, y: q.y) }",
            "fn swap(a: inout int, b: inout int) { let t = a\na = b\nb = t }\nfn main() -> (int, int) { var x = 1\nvar y = 2\nswap(&x, &y)\nreturn (x, y) }",
            // fails + inout
            "enum E { bad }\nfn f(x: inout int, k: int) -> int fails E { x += k\nif x > 5 { fail(E.bad) }\nreturn x }\nfn main() -> (int, int) { var s = 0\nvar r = 0\nfor i in 0 ..< 10 { match f(&s, i) {\n.ok(v) => r += v\n.failed(e) => r += 1000\n} }\nreturn (s, r) }",
            "fn f(k: int) -> int fails { if k > 2 { fail(\"big\") }\nreturn k }\nfn g(k: int) -> int fails { return try f(k) + try f(k + 1) }\nfn main() -> int { return match g(2) {\n.ok(v) => v\n.failed(m) => -1\n} }",
            // loops
            "fn main() -> int { var s = 0\nfor i in 5 ..< 2 { s += 1 }\nfor i in -3 ..< 3 { s += i * 10 }\nreturn s }",
            "fn main() -> int { var s = 0\nfor i in 2147483640 ..< 2147483647 { s += 1 }\nreturn s }",
            "fn main() -> u32 { var s: u32 = 0\nlet a: u32 = 4294967290\nlet b: u32 = 4294967295\nfor i in a ..< b { s += 1 }\nreturn s }",
            "fn main() -> u32 { var s: u32 = 0\nlet a: u32 = 4294967290\nlet b: u32 = 4294967295\nfor i in a ..< b { s += i - 4294967289 }\nreturn s }",
            "fn main() -> int { var s = 0\nlet a: i16 = -5\nlet b: i16 = 32767\nfor i in a ..< 5 { s += int(i) }\nreturn s }",
            "fn main() -> int { var s = 0\nfor i in 0 ..< 300 { let u = u8(i % 256)\ns += int(u) }\nreturn s }",
            "fn main() -> int { var s = 0\nfor i in -2147483648 ..< -2147483640 { s += 1 }\nreturn s }",
            "fn main() -> u8 { var s: u8 = 0\nfor i in 250 ..< 255 { s += 1 }\nreturn s }",
            "fn main() -> int { var n = 0\nwhile true { n += 1\nif n > 100 { break } }\nreturn n }",
            "fn main() -> int { var n = 0\nvar s = 0\nwhile n < 50 { n += 1\nif n % 2 == 0 { continue }\ns += n }\nreturn s }",
            "fn main() -> int { var s = 0\nfor i in 0 ..< 4 { for j in 0 ..< 4 { if j > i { break }\nif j == 1 { continue }\ns += i * j } }\nreturn s }",
            // match
            "enum C { a, b, c }\nfn main() -> int { var s = 0\nfor i in 0 ..< 3 { let c = if i == 0 { C.a } else if i == 1 { C.b } else { C.c }\nmatch c {\n.a => s += 1\n.b, .c => s += 10\n} }\nreturn s }",
            "fn k(n: int) -> int { return match n {\n0 => 10\n1 => 20\n-5 => 30\n_ => 40\n} }\nfn main() -> int { return k(0) + k(1) + k(-5) + k(7) }",
            "fn k(n: u32) -> int { return match n {\n4294967295 => 1\n0 => 2\n_ => 3\n} }\nfn main() -> int { return k(4294967295) * 100 + k(0) * 10 + k(5) }",
            "fn k(n: i16) -> int { return match n {\n-32768 => 1\n32767 => 2\n_ => 3\n} }\nfn main() -> int { return k(-32768) * 100 + k(32767) * 10 + k(5) }",
            "fn k(n: u8) -> int { return match n {\n255 => 1\n_ => 3\n} }\nfn main() -> int { return k(255) * 100 + k(5) }",
            "fn k(c: Char) -> int { return match c {\n'a' => 1\n'z' => 2\n_ => 3\n} }\nfn main() -> int { return k('a') * 100 + k('z') }",
            "union S { circle(r: f64), rect(w: f64, h: f64), unit, tri(a: int, b: int, c: int) }\nfn area(s: S) -> f64 { return match s {\n.circle(r) => r * r\n.rect(h, w) => w * h\n.unit => 1.0\n.tri(c) => f64(c)\n} }\nfn main() -> f64 { return area(.circle(r: 2.0)) + area(.rect(w: 2.0, h: 3.0)) + area(.unit) + area(.tri(a: 1, b: 2, c: 3)) }",
            "union S { a(x: int), b(y: f64, z: int), c(w: f64) }\nfn main() -> bool { let p: S = .b(y: 1.5, z: 2)\nlet q: S = .b(y: 1.5, z: 2)\nlet r: S = .c(w: 1.5)\nreturn p == q && p != r && !(p == r) }",
            "union S { a(x: int), b(y: f64) }\nfn main() -> bool { let p: S = .b(y: nan)\nreturn p == p }",
            "fn main() -> (bool, bool, bool) { let a = (nan, 1)\nlet b = (0.0, 1)\nlet c = (-0.0, 1)\nreturn (a == a, b == c, a != a) }",
            "fn main() -> (bool, bool) { let a: f64? = nan\nlet b: f64? = none\nreturn (a == a, b == none) }",
            "fn f(x: int) -> int? { if x > 2 { return x }\nreturn none }\nfn main() -> (bool, bool, bool, int) { let a = f(1)\nlet b = f(1)\nlet c = f(5)\nreturn (a == b, a == c, c == 5, (c ?? 0) + (a ?? 7)) }",
            "record R { a: int?, b: f64? }\nfn main() -> bool { let x = R(a: 1, b: none)\nlet y = R(a: 1, b: none)\nreturn x == y }",
            "fn main() -> int { let t: (int, (f64, bool)?) = (1, (2.0, true))\nlet u: (int, (f64, bool)?) = (1, none)\nreturn if t == u { 1 } else if t.1 != none { 2 } else { 3 } }",
            // optionals
            "record N { v: int, nxt: int? }\nfn main() -> int { let n = N(v: 1, nxt: 2)\nreturn (n.nxt ?? 0) + n.v }",
            "fn main() -> int { var x: int? = none\nvar s = 0\nfor i in 0 ..< 5 { if x == none { x = i } else { s += x ?? 0\nx = none } }\nreturn s }",
            "fn main() -> int { var best: int? = none\nfor i in 0 ..< 6 { let v = (i * 7) % 5\nif best == none || v > (best ?? 0) { best = v } }\nreturn best ?? -1 }",
            // vectors
            "fn main() -> f64 { let v = vec3(1.0, 2.0, 3.0)\nvar s = 0.0\nfor i in 0 ..< 3 { s += v[i] }\nreturn s }",
            "fn main() -> f64 { let v = vec3(1.0, 2.0, 3.0)\nreturn v[3] }",
            "fn main() -> vec3 { let v = vec3(1.0, 2.0, 3.0)\nreturn v.with(y: 9.0) }",
            "fn main() -> vec2 { let a = vec2(1.0, nan)\nreturn normalize(a) + mix(a, vec2(0.0, 0.0), 0.5) }",
            "fn main() -> f64 { return length(vec3(0.0, 0.0, 0.0)) + dot(vec2(1.0, 2.0), vec2(3.0, 4.0)) }",
            "fn main() -> vec2 { return normalize(vec2(0.0, 0.0)) }",
            "fn main() -> f32 { let a = vec3f(1.0, 2.0, 3.0)\nlet b = vec3f(0.1, 0.2, 0.3)\nreturn dot(a, b) + length(cross(a, b)) }",
            "fn main() -> bool { let a = vec3(1.0, 2.0, 3.0)\nlet b = vec3(1.0, 2.0, 3.0)\nreturn a == b && a != vec3(1.0, 2.0, 4.0) }",
            "fn main() -> bool { return vec2(nan, 1.0) == vec2(nan, 1.0) }",
            // lambdas
            "fn main() -> int { let k = 10\nlet f = (a: int) -> int => a + k\nreturn f(5) + f(6) }",
            "fn ap(f: (int) -> int, x: int) -> int { return f(f(x)) }\nfn main() -> int { let k = 3\nreturn ap((a) => a * k, 2) + ap((a) => a + 1, 2) }",
            "fn twice(x: int) -> int { return x * 2 }\nfn ap(f: (int) -> int, x: int) -> int { return f(x) }\nfn main() -> int { return ap(twice, 4) + ap((a) => a - 1, 4) }",
            "fn ap(f: (int) -> int, x: int) -> int { return f(x) }\nfn main() -> int { var s = 0\nfor i in 0 ..< 4 { let j = i\ns += ap((a) => a * j, 3) }\nreturn s }",
            // consts
            "let K: int = 6 * 7\nlet F: f64 = 1.5 * 2.0\nlet V: vec2 = vec2(1.0, 2.0)\nfn main() -> f64 { return f64(K) + F + V.y }",
            // recursion and budgets
            "fn f(n: int) -> int { if n == 0 { return 0 }\nreturn 1 + f(n - 1) }\nfn main() -> int { return f(40) }",
            "fn f(n: int) -> int { if n == 0 { return 0 }\nreturn 1 + f(n - 1) }\nfn main() -> int { return f(60) }",
            "fn main() -> int { var n = 0\nwhile true { n += 1 }\nreturn n }",
            // entry defaults
            "fn main(x: int = 5, y: int = 10 / 0) -> int { return x + y }",
            // shadowing
            // char
            "fn main() -> Char? { return Char(0xd800) }",
            "fn main() -> Char? { return Char(65) }",
            "fn main() -> (Char?, Char?, bool) { let a = Char(0x110000)\nlet b = Char(-1)\nreturn (a, b, a == b) }",
        ],
    );
}

#[test]
fn entry_arguments_and_defaults() {
    use bench_rt::Val;
    use std::rc::Rc;
    let cases: Vec<(&str, Vec<Val>)> = vec![
        (
            "fn main(a: u32, b: i16, c: u8) -> (u32, i16, u8) { return (a, b, c) }",
            vec![Val::Int(4294967295), Val::Int(-5), Val::Int(255)],
        ),
        (
            "fn main(a: u32, b: i16, c: u8) -> int { return int(a / 2) + int(b) + int(c) }",
            vec![Val::Int(4294967295), Val::Int(-32768), Val::Int(255)],
        ),
        (
            "fn main(a: f32, b: f64) -> (f32, f64) { return (a * 3.0, b) }",
            vec![Val::F64(0.1), Val::F64(-0.0)],
        ),
        ("fn main(a: int?) -> int { return a ?? -1 }", vec![Val::None]),
        ("fn main(a: int?) -> int { return a ?? -1 }", vec![Val::Int(7)]),
        (
            "fn main(a: int?, b: int = 4) -> int { return (a ?? -1) + b }",
            vec![Val::Int(7)],
        ),
        (
            "fn main(a: int?, b: int = 4) -> int { return (a ?? -1) + b }",
            vec![Val::Int(7), Val::Int(1)],
        ),
        ("fn main(a: int?, b: int = 4) -> int { return (a ?? -1) + b }", vec![]),
        (
            "fn main(a: int?, b: int = 4) -> int { return (a ?? -1) + b }",
            vec![Val::None, Val::Int(1), Val::Int(2)],
        ),
        (
            "fn main(a: bool, c: Char) -> (bool, Char) { return (!a, c) }",
            vec![Val::Bool(true), Val::Char('x')],
        ),
        (
            "fn main(v: vec3) -> vec3 { return v * 2.0 }",
            vec![Val::Vec(3, Rc::new([1.0, 2.0, 3.0, 0.0]))],
        ),
        (
            "fn main(v: vec2f) -> vec2f { return v * 2.0 }",
            vec![Val::VecF(2, Rc::new([1.0, 2.5, 0.0, 0.0]))],
        ),
        (
            "fn main(t: (int, f64)) -> f64 { return f64(t.0) + t.1 }",
            vec![Val::Tuple(Rc::new(vec![Val::Int(2), Val::F64(0.5)]))],
        ),
        ("fn main(a: int, b: int = 1 / 0) -> int { return a }", vec![Val::Int(1)]),
        (
            "fn main(a: int, b: int = 1 / 0) -> int { return a }",
            vec![Val::Int(1), Val::Int(2)],
        ),
        ("fn main(a: int = 3 + 4) -> int { return a }", vec![]),
        (
            "fn main(a: int, b: int) -> int { return a / b }",
            vec![Val::Int(1), Val::Int(0)],
        ),
        (
            "fn main(a: int, b: int) -> int { return a / b }",
            vec![Val::Int(-2147483648), Val::Int(-1)],
        ),
    ];
    let mut bad = Vec::new();
    for (src, args) in cases {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() {
            bad.push(format!(
                "does not check: {src}: {:?}",
                c.diagnostics.first().map(|d| d.diagnostic.message.clone())
            ));
            continue;
        }
        let p = lowered(&c, "main").expect("lowers");
        for b in [
            budget(),
            Budget { steps: 0, ..budget() },
            Budget { depth: 0, ..budget() },
            Budget { steps: 1, ..budget() },
        ] {
            let t = tree(&c, "main", args.clone(), b);
            let Ok(r) = lir_run(&c, &p, "main", args.clone(), b) else {
                bad.push(format!("refused: {src}"));
                continue;
            };
            if !agree_n(&t, &r) {
                bad.push(format!(
                    "{src} {args:?} {b:?}\n  tree {}\n  lir  {}",
                    account_n(&t),
                    account_n(&r)
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn has_main(c: &bench_check::Checked) -> bool {
    c.file(bench_check::FileId(0))
        .parsed
        .file
        .decls
        .iter()
        .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"))
}

/// Every `stride`th corpus program, from the first, runs over the grid; returns the number of runs.
fn a_grid_of_budgets_over_every_nth_corpus_program(stride: usize) -> usize {
    let (mut runs, mut programs, mut bad) = (0, 0, Vec::new());
    for Case { name, src, budget } in corpus().into_iter().step_by(stride) {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(p) = lowered(&c, "main") else { continue };
        if bench_lir::lower::lower(&p, &["main"]).is_err() {
            continue;
        }
        let n = tree(&c, "main", Vec::new(), budget).counts;
        if n.steps > 400 {
            continue;
        }
        programs += 1;
        let mut ss: Vec<u64> = (0..=n.steps.min(10)).collect();
        ss.extend([n.steps.saturating_sub(2), n.steps.saturating_sub(1), n.steps]);
        let mut ds: Vec<u32> = (0..=n.depth.min(6)).collect();
        ds.extend([n.depth.saturating_sub(1), n.depth]);
        for s in &ss {
            for d in &ds {
                let b = Budget {
                    steps: *s,
                    depth: *d,
                    ..budget
                };
                let t = tree(&c, "main", Vec::new(), b);
                let r = lir_run(&c, &p, "main", Vec::new(), b).expect("compiled");
                runs += 1;
                if !agree_n(&t, &r) {
                    bad.push(format!(
                        "{name} {b:?}\n  tree {}\n  lir  {}",
                        account_n(&t),
                        account_n(&r)
                    ));
                }
            }
        }
    }
    println!("grid: {programs} programs, {runs} runs, {} differ", bad.len());
    assert!(
        bad.is_empty(),
        "{}",
        bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
    );
    runs
}

/// The fast suite's sample of the grid below: one program in eight.
#[test]
fn a_sample_of_the_step_and_depth_budget_grid_over_the_corpus() {
    assert!(a_grid_of_budgets_over_every_nth_corpus_program(8) > 60);
}

#[test]
#[ignore = "prerelease"]
fn a_grid_of_step_and_depth_budgets_over_the_corpus() {
    assert!(a_grid_of_budgets_over_every_nth_corpus_program(1) > 500);
}

#[test]
fn a_budget_below_a_constants_initializer_traps_as_bench_eval_does() {
    let src = "let K: int = 3 * 4\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> int { return TWICE }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}");
    let p = lowered(&c, "main").expect("lowers");
    let b = Budget {
        steps: 0,
        depth: 50,
        cells: 5_000,
    };
    let t = tree(&c, "main", Vec::new(), b);
    assert!(account(&t).starts_with("trap"), "{}", account_n(&t));
    let r = lir_run(&c, &p, "main", Vec::new(), b).expect("compiled");
    assert!(agree_n(&t, &r), "tree {}\n  lir  {}", account_n(&t), account_n(&r));
    // A budget that fits still agrees, with the counts of `main` alone.
    let ok = budget();
    let t = tree(&c, "main", Vec::new(), ok);
    let r = lir_run(&c, &p, "main", Vec::new(), ok).expect("compiled");
    assert!(agree_n(&t, &r), "tree {}\n  lir  {}", account_n(&t), account_n(&r));
}

#[test]
fn a_second_call_with_the_same_budget_runs_no_initializer() {
    use bench_rt::Engine;
    let src = "let K: int = 3 * 4\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> int { return TWICE }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    let p = lowered(&c, "main").expect("lowers");
    let mut e = bench_lir::lower::LirEngine::new(&p, &["main"])
        .expect("compiles")
        .with_checked(&c);
    let tiny = Budget { steps: 0, ..budget() };
    assert_eq!(e.init_runs(), 0);
    for _ in 0..3 {
        assert!(account(&e.execute("main", Vec::new(), budget())).starts_with("value"));
    }
    assert_eq!(e.init_runs(), 1, "three calls, one budget, one run of the initializers");
    // A trap is remembered too, and a different budget runs them again.
    for _ in 0..2 {
        assert!(account(&e.execute("main", Vec::new(), tiny)).starts_with("trap"));
    }
    assert_eq!(e.init_runs(), 2);
    assert!(account(&e.execute("main", Vec::new(), budget())).starts_with("value"));
    assert_eq!(e.init_runs(), 2);
}

/// Not an assertion: the per-call cost of the initializer check on `scripts/interp-speed/fm.bench`
/// (`voice`, two constants), with the memo and without it (`init_error` every call).
/// `cargo test --release -p bench-lir --test it review54b_probes init_check_cost -- --nocapture --ignored`
#[test]
#[ignore = "timing only"]
fn init_check_cost() {
    use bench_rt::Engine;
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/interp-speed/fm.bench"
    ))
    .expect("fm.bench");
    let c = bench_check::check_source(&src);
    assert!(c.ok());
    let p = lowered(&c, "voice").expect("lowers");
    let args = || {
        vec![
            bench_rt::Val::F64(440.0),
            bench_rt::Val::F64(0.0005),
            bench_rt::Val::F64(44100.0),
        ]
    };
    let b = Budget {
        steps: 10_000_000_000,
        depth: 100,
        cells: 10_000_000_000,
    };
    let mut e = bench_lir::lower::LirEngine::new(&p, &["voice"])
        .expect("compiles")
        .with_checked(&c);
    let n = 300;
    let t = std::time::Instant::now();
    for _ in 0..n {
        e.execute("voice", args(), b);
    }
    let with = t.elapsed() / n;
    let t = std::time::Instant::now();
    for _ in 0..n {
        let _ = bench_lir::lower::init_error(&p, Some(&c), b);
    }
    let check = t.elapsed() / n;
    println!("voice call with the memo {with:?}; the unmemoized check alone {check:?} per call");
}

#[test]
fn depth_budget_past_max_frames_is_a_depth_trap() {
    let src = "fn f(n: int) -> int { return f(n + 1) + 1 }\nfn main() -> int { return f(0) }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok());
    let p = lowered(&c, "main").unwrap();
    for depth in [372u32, 5_000, 300_000, 1_000_000, u32::MAX] {
        let b = Budget {
            steps: u64::MAX,
            depth,
            cells: 1_000,
        };
        let t = tree(&c, "main", Vec::new(), b);
        let r = lir_run(&c, &p, "main", Vec::new(), b).expect("compiled");
        println!("depth {depth}\n  tree {}\n  lir  {}", account_n(&t), account_n(&r));
        // bench-eval stops at a host stack limit of its own (a depth trap); the engine must also
        // end in a depth trap and never in an internal error.
        assert!(
            account_n(&r).starts_with("trap depth"),
            "depth budget {depth}: {}",
            account_n(&r)
        );
    }
}

#[test]
fn deep_nesting_is_refused_or_agrees_never_broken() {
    let mut srcs = Vec::new();
    for n in [
        50usize, 100, 140, 150, 160, 170, 200, 300, 350, 400, 420, 440, 450, 500, 600,
    ] {
        let ifs = format!(
            "fn main() -> int {{ var s = 0\n{}s += 1\n{}return s }}",
            "if s == 0 { ".repeat(n),
            "}".repeat(n)
        );
        let fors = format!(
            "fn main() -> int {{ var s = 0\n{}s += 1\n{}return s }}",
            "for i in 0 ..< 1 { ".repeat(n),
            "}".repeat(n)
        );
        let whiles = format!(
            "fn main() -> int {{ var s = 0\n{}s += 1\nbreak\n{}return s }}",
            "while true { ".repeat(n),
            "}".repeat(n)
        );
        let ands = format!(
            "fn main() -> bool {{ let a = 1\nreturn {}a == 1{} }}",
            "(a == 1 && ".repeat(n),
            ")".repeat(n)
        );
        let ors = format!(
            "fn main() -> bool {{ let a = 1\nreturn {}a == 2{} }}",
            "(a == 1 || ".repeat(n),
            ")".repeat(n)
        );
        let sum = format!(
            "fn main() -> int {{ let a = 1\nreturn {}a{} }}",
            "(a + ".repeat(n),
            ")".repeat(n)
        );
        let sel = format!(
            "fn main() -> int {{ let a = 1\nreturn {}2{} }}",
            "(if a == 1 { 3 + ".repeat(n),
            " } else { 4 })".repeat(n)
        );
        let sel2 = format!(
            "fn main() -> int {{ let a = 1\nreturn {}2{} }}",
            "(if a == 1 { 7 } else { 3 + ".repeat(n),
            "})".repeat(n)
        );
        srcs.extend([ifs, fors, whiles, ands, ors, sum, sel, sel2]);
    }
    let mut refused = 0;
    let mut bad = Vec::new();
    let mut ran = 0;
    for s in &srcs {
        let full = format!("bench 1\n{s}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() {
            println!(
                "nocheck n={} {:?}",
                s.len(),
                c.diagnostics.first().map(|d| d.diagnostic.message.clone())
            );
            continue;
        }
        let Ok(p) = lowered(&c, "main") else {
            continue;
        };
        let r = std::panic::catch_unwind(|| bench_lir::lower::lower(&p, &["main"]).map(|_| ()));
        match r {
            Err(_) => bad.push(format!("PANIC lowering {}", &s[..60.min(s.len())])),
            Ok(Err(_)) => refused += 1,
            Ok(Ok(())) => {
                let r = std::panic::catch_unwind(|| compare(s));
                match r {
                    Err(_) => bad.push(format!("PANIC run {}", &s[..60.min(s.len())])),
                    Ok(Ok(_)) => ran += 1,
                    Ok(Err(e)) => bad.push(e.chars().take(300).collect()),
                }
            }
        }
    }
    println!("nesting: ran {ran}, refused {refused}, bad {}", bad.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn assignment_hazards_and_nested_shapes() {
    programs(
        "forms2",
        &[
            "fn main() -> (int, int) { var t = (1, 2)\nt = (t.1, t.0)\nreturn t }",
            "fn main() -> (int, int, int) { var t = (1, 2, 3)\nt = (t.2, t.0, t.1)\nreturn t }",
            "record P { x: int, y: int }\nfn main() -> P { var p = P(x: 1, y: 2)\np = P(x: p.y, y: p.x)\nreturn p }",
            "fn main() -> vec3 { var v = vec3(1.0, 2.0, 3.0)\nv = vec3(v.y, v.z, v.x)\nreturn v }",
            "fn main() -> (f64, f64) { var a = 1.0\nvar b = 2.0\nfor i in 0 ..< 5 { let t = a\na = b\nb = t + b }\nreturn (a, b) }",
            "record In { a: int?, b: (int, f64) }\nrecord Out { i: In, j: In?, k: vec2 }\nfn main() -> Out { var o = Out(i: In(a: 1, b: (2, 3.0)), j: none, k: vec2(1.0, 2.0))\no.j = o.i\no.i.a = none\no.k = vec2(o.k.y, o.k.x)\nreturn o }",
            "record In { a: int?, b: (int, f64) }\nrecord Out { i: In, j: In? }\nfn main() -> bool { var o = Out(i: In(a: 1, b: (2, 3.0)), j: none)\nlet q = o\no.j = o.i\nreturn o == q || o.j == o.i }",
            "union U { a(x: int), b(y: f64), c(z: f32), d(w: u8), e }\nfn pick(i: int) -> U { return match i {\n0 => .a(x: -5)\n1 => .b(y: 2.5)\n2 => .c(z: f32(1.5))\n3 => .d(w: 200)\n_ => .e\n} }\nfn show(u: U) -> f64 { return match u {\n.a(x) => f64(x)\n.b(y) => y\n.c(z) => f64(z)\n.d(w) => f64(w)\n.e => 0.5\n} }\nfn main() -> f64 { var s = 0.0\nfor i in 0 ..< 5 { s = s * 3.0 + show(pick(i)) }\nreturn s }",
            "union U { a(x: int), b(y: f64), c(z: f32), d(w: u8), e }\nfn main() -> bool { var u: U = .b(y: 2.5)\nvar v: U = .c(z: f32(2.5))\nlet r = u == v\nu = .a(x: 3)\nv = .a(x: 3)\nreturn !r && u == v }",
            "union U { a(p: (int, int)), b(q: int?), c }\nfn f(u: U) -> int { return match u {\n.a(p) => p.0 * 10 + p.1\n.b(q) => q ?? -1\n.c => 99\n} }\nfn main() -> int { return f(.a(p: (3, 4))) + f(.b(q: none)) + f(.b(q: 7)) + f(.c) }",
            "union U { a(p: (int, int)), b(q: int?), c }\nfn main() -> (bool, bool, bool) { let x: U = .b(q: none)\nlet y: U = .b(q: none)\nlet z: U = .b(q: 0)\nreturn (x == y, x == z, x != z) }",
            "union E { lit(v: int), add(l: int, r: int), neg(e: int) }\nfn ev(e: E) -> int { return match e {\n.lit(v) => v\n.add(l, r) => l + r\n.neg(e) => -e\n} }\nfn main() -> int { var s = 0\nfor i in 0 ..< 6 { let e: E = if i % 3 == 0 { .lit(v: i) } else if i % 3 == 1 { .add(l: i, r: 2) } else { .neg(e: i) }\ns += ev(e) }\nreturn s }",
            "fn f(a: int?, b: int?) -> int { return (a ?? 0) * 10 + (b ?? 0) }\nfn main() -> int { return f(1, none) + f(none, 2) + f(3, 4) + f(none, none) }",
            "fn f(t: (int?, f64?)) -> f64 { return f64(t.0 ?? 0) + (t.1 ?? 0.5) }\nfn main() -> f64 { return f((1, none)) + f((none, 2.0)) }",
            "fn inc(p: inout (int, int)) { p.0 += 1\np.1 += 2 }\nfn main() -> (int, int) { var p = (0, 0)\nfor i in 0 ..< 4 { inc(&p) }\nreturn p }",
            "record P { v: vec2, n: int? }\nfn mv(p: inout P, d: vec2) { p.v = p.v + d\np.n = (p.n ?? 0) + 1 }\nfn main() -> P { var p = P(v: vec2(0.0, 0.0), n: none)\nmv(&p, vec2(1.0, 2.0))\nmv(&p, vec2(0.5, 0.5))\nreturn p }",
            "fn a(x: inout int) { x += 1 }\nfn b(x: inout int) { a(&x)\na(&x) }\nfn main() -> int { var n = 0\nb(&n)\nb(&n)\nreturn n }",
            "enum E { bad, worse }\nfn f(k: int) -> int fails E { if k == 0 { fail(E.bad) }\nif k == 1 { fail(E.worse) }\nreturn k }\nfn g(k: int) -> int fails E { let a = try f(k)\nreturn a + try f(k - 1) }\nfn main() -> int { var s = 0\nfor i in 0 ..< 4 { match g(i) {\n.ok(v) => s += v\n.failed(e) => s += match e {\n.bad => 100\n.worse => 1000\n}\n} }\nreturn s }",
            "record St { n: int }\nunion Er { a(code: int), b }\nfn f(s: inout St, k: int) -> (int, f64) fails Er { s.n += 1\nif k == 3 { fail(.a(code: s.n)) }\nif k == 4 { fail(.b) }\nreturn (k, 0.5) }\nfn main() -> int { var s = St(n: 0)\nvar t = 0\nfor i in 0 ..< 6 { match f(&s, i) {\n.ok(v) => t += v.0\n.failed(e) => t += match e {\n.a(code) => code * 100\n.b => 7\n}\n} }\nreturn t * 100 + s.n }",
            "fn main() -> int { var t = 0\nfor i in 0 ..< 6 { t += (if i % 2 == 0 { i } else { 10 / (i - 3) }) }\nreturn t }",
            "fn main() -> int { var t = 0\nfor i in 0 ..< 6 { let s = if i < 3 { i * 100 } else { i }\nt = t + s }\nreturn t }",
            "fn main() -> f32 { var a: f32 = 0.1\nfor i in 0 ..< 10 { a = a * 1.1 + 0.01 }\nreturn a }",
            "fn main() -> f64 { var a = 0.1\nfor i in 0 ..< 10 { a = a * 1.1 + f64(f32(a)) }\nreturn a }",
            "fn f(x: f32) -> f64 { return f64(x) }\nfn main() -> f64 { return f(f32(0.1)) + f(1.0e10) }",
            "fn main() -> (f32, f64) { let a: f32 = 16777216.0\nreturn (a + 1.0, f64(a) + 1.0) }",
            "fn main() -> int { return int(f32(2.5) * 2.0) }",
            "fn main() -> bool { let a: f32 = 0.1\nlet b: f64 = 0.1\nreturn f64(a) == b }",
            "fn main() -> bool { let a: f32 = 0.1\nlet b: f64 = 0.1\nreturn f64(a) < b || f64(a) > b }",
            "fn main() -> (bool, bool, bool, bool) { let a: u32 = 4294967295\nlet b: int = -1\nlet c: u8 = 255\nlet d: i16 = -1\nreturn (f64(a) > f64(b), i16(c) > d, a == 4294967295, d < i16(c)) }",
            "fn main() -> (bool, bool) { let a: u32 = 4000000000\nlet b: f64 = 4000000000.0\nreturn (f64(a) == b, f64(a) < b + 1.0) }",
            "fn main() -> bool { let a: int = 16777217\nlet b: f32 = 16777216.0\nreturn f64(a) == f64(b) }",
            "fn main() -> bool { let a: u32 = 4294967295\nlet b: f32 = f32(4294967296.0)\nreturn f64(a) < f64(b) }",
        ],
    );
}

#[test]
fn converted_ne_with_nan_is_true() {
    // `1 != nan` is true (IEEE: `!=` is the negation of `==`). The operands were of two types
    // before the ruling that a comparison takes one number type; they are converted now.
    let src = "fn main() -> (bool, bool, bool, bool) { let a: int = 1\nlet b: f64 = nan\nlet c: f32 = f32(nan)\nlet d: u8 = 1\nreturn (f64(a) != b, b != f64(a), f64(c) != f64(a), f64(d) != f64(c)) }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap();
    let t = tree(&c, "main", Vec::new(), budget());
    let i = ir(&c, &p, "main", Vec::new(), budget());
    let r = lir_run(&c, &p, "main", Vec::new(), budget()).unwrap();
    println!("tree {}\nir   {}\nlir  {}", account_n(&t), account_n(&i), account_n(&r));
    assert!(agree_n(&t, &r), "the LIR differs from bench-eval");
}

#[test]
#[ignore = "prerelease"]
/// Every pair of number types, each side converted to `f64` before it is compared (a comparison
/// takes one number type, `[num.compare-types]`; these compared across types before the ruling).
fn converted_comparisons() {
    let ints: Vec<(&str, Vec<&str>)> = vec![
        ("int", vec!["-2147483648", "-1", "0", "1", "16777217", "2147483647"]),
        ("u8", vec!["0", "1", "255"]),
        ("u16", vec!["0", "65535"]),
        ("i16", vec!["-32768", "-1", "0", "32767"]),
        ("u32", vec!["0", "1", "16777217", "2147483648", "4294967295"]),
    ];
    let floats: Vec<&str> = vec![
        "0.0",
        "-0.0",
        "1.0",
        "-1.0",
        "16777216.0",
        "4294967295.0",
        "4294967296.0",
        "-2147483649.0",
        "nan",
        "inf",
        "-inf",
        "0.5",
    ];
    let mut srcs = Vec::new();
    for (t, xs) in &ints {
        for x in xs {
            for ft in ["f64", "f32"] {
                for y in &floats {
                    let y = if ft == "f32" {
                        format!("f32({y})")
                    } else {
                        y.to_string()
                    };
                    for op in ["<", "<=", "==", "!=", ">", ">="] {
                        srcs.push(format!(
                            "fn main() -> bool {{ let a: {t} = {x}\nlet b: {ft} = {y}\nreturn f64(a) {op} f64(b) }}"
                        ));
                        srcs.push(format!(
                            "fn main() -> bool {{ let a: {t} = {x}\nlet b: {ft} = {y}\nreturn f64(b) {op} f64(a) }}"
                        ));
                    }
                }
            }
            for (t2, ys) in &ints {
                if t2 == t {
                    continue;
                }
                for y in ys {
                    for op in ["<", "<=", "==", "!=", ">", ">="] {
                        srcs.push(format!(
                            "fn main() -> bool {{ let a: {t} = {x}\nlet b: {t2} = {y}\nreturn f64(a) {op} f64(b) }}"
                        ));
                    }
                }
            }
        }
    }
    report("converted comparisons", sweep(srcs));
}

#[test]
fn entry_defaults_that_call_functions_under_every_small_budget() {
    let srcs = [
        "fn g() -> int { return 4 }\nfn main(a: int = g()) -> int { return a }",
        "fn g(k: int) -> int { if k == 0 { return 0 }\nreturn 1 + g(k - 1) }\nfn main(a: int = g(3), b: int = g(2)) -> int { return a + b }",
        "let K: int = 5\nfn g() -> int { return K * 2 }\nfn main(a: int = g(), b: f64 = 1.5 + f64(K)) -> f64 { return f64(a) + b }",
        "fn main(a: int, b: int = a) -> int { return b }",
    ];
    let mut bad = Vec::new();
    let mut n = 0;
    for src in srcs {
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        if !c.ok() {
            println!(
                "does not check: {src} {:?}",
                c.diagnostics.first().map(|d| d.diagnostic.message.clone())
            );
            continue;
        }
        let p = lowered(&c, "main").expect("lowers");
        for args in [vec![], vec![bench_rt::Val::Int(9)]] {
            for steps in 0..8u64 {
                for depth in 0..5u32 {
                    let b = Budget {
                        steps,
                        depth,
                        cells: 100,
                    };
                    let t = tree(&c, "main", args.clone(), b);
                    let Ok(r) = lir_run(&c, &p, "main", args.clone(), b) else {
                        bad.push(format!("refused: {src}"));
                        continue;
                    };
                    n += 1;
                    if !agree_n(&t, &r) {
                        bad.push(format!(
                            "{src} {args:?} {b:?}\n  tree {}\n  lir  {}",
                            account_n(&t),
                            account_n(&r)
                        ));
                    }
                }
            }
        }
    }
    println!("ran {n}");
    assert!(
        bad.is_empty(),
        "{}",
        bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// `asin`, `acos` and `cbrt` lower to imports and the IR interpreter gives the tree walker's bits.
#[test]
fn asin_acos_cbrt_agree_with_the_tree_walker() {
    for t in ["f64", "f32"] {
        for x in [
            "0.0", "-0.0", "0.5", "-0.5", "1.0", "-1.0", "0.3", "1.5", "-2.0", "8.0", "-27.0", "1e30", "1e-30",
        ] {
            for f in ["asin", "acos", "cbrt"] {
                let src = format!("fn main() -> {t} {{ let a: {t} = {x}\nreturn {f}(a) }}");
                assert_eq!(compare(&src), Ok(true), "{src}");
            }
        }
    }
}
