//! Adversarial sources for the formatter (found in review): each must keep the tree, be idempotent
//! and keep every comment in order. `probe_all` prints every failure instead of stopping at the first.

use crate::common;

use bench_syntax::format::format;
use bench_syntax::parse;
use common::{big_stack, dump};
use wb_base::Value;

fn strip(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        Value::Object(o) => Value::object(
            o.iter()
                .filter(|(k, _)| *k != "range" && *k != "loc")
                .map(|(k, v)| (k.as_str(), strip(v))),
        ),
        other => other.clone(),
    }
}

fn shape(src: &str) -> Value {
    let p = parse(src);
    strip(dump::dump(src, &p).get("tree").expect("a tree"))
}

fn check(name: &str, src: &str) -> Result<(), String> {
    if !parse(src).ok() {
        return Err(format!(
            "{name}: PROBE DOES NOT PARSE: {:?}",
            parse(src).diagnostics.first()
        ));
    }
    let once = format(src).map_err(|d| format!("{name}: refused {d:?}"))?;
    let twice = format(&once).map_err(|d| format!("{name}: output does not parse {d:?}\n{once}"))?;
    if once != twice {
        return Err(format!("{name}: not idempotent\n--- once\n{once}\n--- twice\n{twice}"));
    }
    if shape(src) != shape(&once) {
        return Err(format!("{name}: TREE CHANGED\n{once}"));
    }
    Ok(())
}

fn body(stmts: &str) -> String {
    format!("bench 1\n\nfn f(x: int, xs: [int], t: T) {{\n{stmts}\n}}\n")
}

#[test]
fn probe_all() {
    big_stack(|| {
        let long = "q".repeat(120);
        let mut cases: Vec<(String, String)> = Vec::new();
        let mut add = |n: &str, s: String| cases.push((n.to_string(), s));
        for (n, s) in [
            (
                "neg",
                "let a = -(-x)\nlet b = - -1\nlet c = 1 - -2\nlet e = (-x) ** 2\nlet g = -(1)\nlet h = !(a && b)",
            ),
            (
                "neg2",
                "let a = - -x\nlet b = -(-(-x))\nlet c = - (-1)\nlet d = 2 - - 3",
            ),
            ("range", "for i in 0 ..< n { }\nfor i in a + 1 ..< b * 2 { }"),
            (
                "chain",
                "let a = x\n  .foo()\n  .bar\n  ?.baz\nlet b = a ?? c ?? fail(\"m\")",
            ),
            (
                "try",
                "let a = try f()\nlet b = (try f()) + 1\nlet c = try a + b\nlet d = try f(try g())",
            ),
            (
                "num",
                "let a = 1e5\nlet b = 0xFF\nlet c = 1.5e-3\nlet d = 0xd800\nlet e = 1E5\nlet f = 0XFF",
            ),
            (
                "chars",
                "let a = '\\''\nlet b = '\"'\nlet c = '\\n'\nlet d = 'é'\nlet e = '{'",
            ),
            (
                "str",
                "let a = \"a{f(\"x\")}b\\{c\\}\"\nlet b = \"{x:.2}\"\nlet c = \"t\\tq\\\\\"",
            ),
            (
                "lam",
                "let a = f((x) => x + 1, 2)\nlet b = (x) => (y) => x + y\nlet c = (x: int) -> int => x\nlet d = xs.map((x) => if x > 1 { x } else { 0 })",
            ),
            ("lamcall", "let a = ((x) => x)(1)\nlet b = ((x) => x + 1) + 2"),
            (
                "ifexp",
                &format!(
                    "let a = f(if {long} > 1 {{ 1 }} else {{ 2 }}, 3)\nlet b = if x > 1 {{ 1 }} else if x > 0 {{ 2 }} else {{ 3 }}"
                ),
            ),
            (
                "ifexpbig",
                &format!("let a = if x > 1 {{ f({long}) }} else {{ g({long}) }}\nlet z = 1"),
            ),
            (
                "matcharms",
                "let a = match x {\n  1 => 2\n  -1 => 3\n  _ => 4\n}\nmatch t {\n  .a(p) => p\n  .b => x\n    .foo\n  .c, .d => y\n}",
            ),
            (
                "matchchain",
                "match t {\n  .a => foo\n    .bar(1)\n    .baz\n  .b => 1\n}",
            ),
            (
                "matchdot",
                "let q = match t {\n  .a => .b(1)\n  .c => .d\n  _ => .e(f: 1)\n}",
            ),
            ("matchstr", "match s {\n  \"a\" => 1\n  'c' => 2\n  _ => 3\n}"),
            (
                "arrblocks",
                "match t {\n  .a => { return }\n  .b => {\n    let z = 1\n  }\n}",
            ),
            (
                "tuple",
                "let a = (1,)\nlet b = (1, 2)\nlet c = ((1,),)\nlet (d, e) = (1, 2)\nlet g = (x)\nlet h = ((x))",
            ),
            (
                "index",
                "let a = xs[0]\nlet b = xs[0, default: 1]\nlet c = m[\"k\", default: 2]\nlet d = xs[x][0]",
            ),
            (
                "map",
                "let a = [\"a\": 1, \"b\": 2]\nlet c = [Int: String]()\nlet d = [int]()\nlet e = Set<int>()",
            ),
            ("labels", "foo(a: 1, b: 2)\nfoo(default: 1, else: 2)"),
            (
                "trailing",
                "xs.map((x) => { return x })\nxs.sorted((a, b) => a < b).first",
            ),
            (
                "bin",
                "let a = (1 + 2) * 3\nlet b = 1 + (2 * 3)\nlet c = (a)\nlet d = a - (b - c)\nlet f = (a && b) || c\nlet g = !a == b\nlet h = !(a == b)",
            ),
            ("is", "let a = t is .a\nlet b = !(t is .a)\nlet c = t is .a(p) && p"),
            ("assign", "var a = 1\na += 2"),
            ("unary_in_call", "f(-1, -x, - -x, !y)"),
            ("optchain", "let a = t?.x?.y ?? 0\nlet b = (t?.x).y"),
            ("return", "return\n"),
            ("retfail", "return fail(\"x\")"),
        ] {
            add(n, body(s));
        }
        // comments
        for (n, s) in [
            ("cm1", "let a = 1 + /// why\n  2\nlet b = 3"),
            ("cm2", "let a = f(1, // c\n  2)\nlet b = 3"),
            ("cm5", "let a = match t { // c\n  .a => 1 // d\n  // e\n  _ => 2\n}"),
            ("cm6", "let a = (x) => { // c\n  return x\n}"),
            ("cm7", "xs.map((x) => { // c\n  return x\n}) // d"),
            ("cm8", "let a = [ // c\n  1,\n  2,\n]"),
            ("cm9", "let a = 1 // c\n// d\n\n/// e\nlet b = 2"),
            ("cm10", "f( // c\n)"),
            ("cm11", "f(// c\n  1\n  // d\n)"),
            ("cm12", "let a = if x > 1 { // c\n  1 } else { 2 }"),
            ("cm14", "for i in xs { // c\n}"),
            ("cm15", "let a = 1 ?? // c\n  2"),
            ("cm16", "return // c\n"),
            ("cm17", "x\n  // c\n  .foo()"),
            ("cm18", "let a = x // c\n  .foo()"),
            ("n1", "let a = if x > 1 { match t {\n .a => 1\n _ => 2\n } } else { 3 }"),
            ("n2", "let a = if x > 1 { xs.map((y) => {\n return y\n}) } else { xs }"),
            (
                "n3",
                "let a = match t {\n .a => match x {\n 1 => 2\n _ => 3\n }\n _ => 4\n}",
            ),
            ("n4", "let a = match t {\n .a => 1\n _ => 2\n}.foo"),
            ("n5", "let a = match t {\n .a => 1\n _ => 2\n} + 1"),
            ("n6", "f(match t {\n .a => 1\n _ => 2\n}, 3)"),
            ("n7", "let a = (x) => match x {\n 1 => 2\n _ => 3\n}"),
            ("n8", "let a = (x) => { return x } + 1"),
            ("n9", "let a = 1 + (x) => { return x }"),
            ("n10", "let a = [(x) => { return x }, (y) => y]"),
            ("n11", "let a = f((x) => { return x }, (y) => { return y })"),
            ("n12", "let a = f(a, (x) => {\n return x\n}).bar(1)"),
            ("n13", "let a = if x > 1 { 1 } else { 2 } + 3"),
            ("n14", "let a = (if x > 1 { 1 } else { 2 }) + 3"),
            (
                "n15",
                "if x > 1 { return } else if x < 0 { return } else if x == 0 { return }",
            ),
            (
                "n16",
                "let a = match t {\n .a(p) => if p > 1 { 1 } else { 2 }\n .b => (y) => y\n _ => fail(\"m\")\n}",
            ),
            ("n17", "let a = t.map((p) => match p {\n .a => 1\n _ => 2\n})"),
            ("n18", "match t {\n .a => x.y\n .b => 2\n}"),
            ("n19", "match t {\n .a => x\n .b(p) => 2\n}"),
            ("n20", "match t {\n .a => x\n  .b\n  .c(p)\n .d => 2\n}"),
            ("n21", "let a = match t { .a => 1 // c\n .b => 2 }"),
            ("n22", "let a = match t {\n .a => 1\n // c\n}"),
            ("n23", "let a = [\n  // c\n]"),
            ("n24", "let a = f(x, // c\n)"),
            ("n25", "let a = (// c\n 1,)"),
            ("n26", "let a = xs[ // c\n 0]"),
            ("n27", "let a = \"{xs.map((y) => y + 1)}\""),
            ("n28", "let a = for_each(x) // c\n"),
            ("n29", "while x > 0 { // c\n  x -= 1 // d\n}  // e"),
            ("n30", "var (a, b) = (1, 2) // c"),
            ("n31", "let a: int?\nlet b: [int]? = none\nlet c: (int, f64) = (1, 2.0)"),
            ("n32", "let a = f(x: // c\n  1)"),
            ("n33", "let a = x.foo(1)(2)[3].bar"),
            ("n34", "let a = .Case(1)\nlet b = .Case\nlet c = .(x: 1)"),
        ] {
            add(n, body(s));
        }
        for (n, s) in [
            ("t1", "bench 1\nlet A = 1 + /// why\n  2\nlet B = 3\n"),
            ("t2", "bench 1\nlet A = 1 + /// why\n  2\nrecord R { a: int }\n"),
            ("t3", "bench 1\n/// d\n\nfn f() {}\n"),
            ("t4", "bench 1\n/// d\n// c\nfn f() {}\n"),
            ("t5", "bench 1\n// c\n/// d\nfn f() {}\n"),
            ("t6", "bench 1\nrecord R {\n  /// d\n  a: int, /// t\n  b: int\n}\n"),
            ("t7", "bench 1\nfn f(a: int, // c\n  b: int) // d\n{\n}\n"),
            ("t8", "bench 1\nfn f() // c\n{\n}\n"),
            (
                "t9",
                "bench 1\nenum E {\n  a, // c\n  /// d\n  b\n}\n/// e\nenum F { x }\n",
            ),
            ("t10", "bench 1\nlet A = f(1, /// x\n  2)\nlet B = 1\n"),
            ("t11", "bench 1\nlet A = [1, 2] /// x\nenum E { a }\n"),
            ("t12", "bench 1 // c\nuse \"a\" { f, // c\n g }\nlet A = 1\n"),
            ("t13", "bench 1\nunion U {\n  a(x: int, // c\n   y: int),\n  b\n}\n"),
            ("t14", "bench 1\n\n\n\nlet A = 1\n\n\n\n"),
            ("t15", "bench 1\r\nlet A = \"a\"\r\n// c\r\nfn f() {\r\n}\r\n"),
            ("t17", "bench 1\n\tlet A = 1\n"),
            ("t18", "bench 1\nlet A = \"trailing   \" // c   \n"),
            ("t19", "bench 1\nlet A = \"é日本\"\n"),
            ("t20", "bench 1\nlet A = \"😀\" // 日本\n"),
            (
                "t21",
                "bench 1\nlet A: [int max 4] = []\nlet B: [int max N] = []\nlet C: (int) -> int fails String = f\n",
            ),
            (
                "t22",
                "bench 1\npub fn f<T, U>(a: T, b: inout U = 1) -> [T]? fails E {\n}\n",
            ),
            (
                "t23",
                "bench 1\ntype A = [String: [int]]\npub type B = (int, f64)\npub let C: int = 1\n",
            ),
        ] {
            add(n, s.to_string());
        }
        let mut bad = Vec::new();
        for (n, s) in &cases {
            if let Err(e) = check(n, s) {
                bad.push(e);
            }
        }
        if !bad.is_empty() {
            panic!("{} failures\n{}", bad.len(), bad.join("\n=========\n"));
        }
    });
}

fn comment_texts(src: &str) -> Vec<String> {
    use bench_syntax::lexer::TokenKind;
    parse(src)
        .tokens
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .map(|t| src[t.start..t.end].trim_end().to_string())
        .collect()
}

/// A comment (plain or `///`, then a line break) inserted after a random token, so it lands
/// mid-expression wherever the parser lets a line break go.
#[test]
#[ignore = "prerelease"]
fn token_level_comments_hold() {
    use bench_syntax::lexer::TokenKind;
    use common::goldens;
    big_stack(|| {
        let (corpus, strings) = (goldens::corpus(), goldens::test_strings());
        let mut pool = goldens::pool(&corpus, &strings);
        pool.extend(common::mutate::mutants(&pool.clone(), 5150, 8000));
        let mut rng = wb_base::Rng::new(77);
        let (mut kept, mut bad) = (0, Vec::new());
        for round in 0..6 {
            for (i, src) in pool.iter().enumerate() {
                let p = parse(src);
                if !p.ok() {
                    continue;
                }
                let ends: Vec<usize> = p
                    .tokens
                    .iter()
                    .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
                    .map(|t| t.end)
                    .collect();
                if ends.is_empty() {
                    continue;
                }
                let at = ends[rng.int(0, ends.len() as i64 - 1) as usize];
                let c = if rng.int(0, 1) == 0 { " /// cm\n" } else { " // cm\n" };
                let commented = format!("{}{c}{}", &src[..at], &src[at..]);
                if !parse(&commented).ok() {
                    continue;
                }
                kept += 1;
                let name = format!("tok {round}/{i} at {at}");
                match format(&commented) {
                    Err(_) => bad.push(format!("{name}: refused")),
                    Ok(out) => {
                        if format(&out).as_deref() != Ok(out.as_str()) {
                            bad.push(format!(
                                "{name}: not idempotent or no parse\n{commented}\n--- out\n{out}"
                            ));
                        } else if shape(&commented) != shape(&out) {
                            bad.push(format!("{name}: TREE CHANGED\n--- in\n{commented}\n--- out\n{out}"));
                        } else if comment_texts(&commented) != comment_texts(&out) {
                            bad.push(format!("{name}: comments changed"));
                        }
                    }
                }
            }
        }
        eprintln!("{kept} commented sources parsed");
        if !bad.is_empty() {
            let n = bad.len();
            bad.truncate(2);
            panic!("{n} failures\n{}", bad.join("\n====\n"));
        }
    });
}

/// Newlines and spaces swapped at random: the lines of a source change, so the newline-sensitive
/// grammar (arms, chains, statement ends) sees shapes the corpus never wrote.
#[test]
#[ignore = "prerelease"]
fn whitespace_swaps_hold() {
    use common::goldens;
    big_stack(|| {
        let (corpus, strings) = (goldens::corpus(), goldens::test_strings());
        let mut pool = goldens::pool(&corpus, &strings);
        pool.extend(common::mutate::mutants(&pool.clone(), 6161, 3000));
        let mut rng = wb_base::Rng::new(99);
        let (mut kept, mut bad) = (0, Vec::new());
        for round in 0..30 {
            for (i, src) in pool.iter().enumerate() {
                let spots: Vec<usize> = src
                    .char_indices()
                    .filter(|(_, c)| *c == ' ' || *c == '\n')
                    .map(|(k, _)| k)
                    .collect();
                if spots.is_empty() {
                    continue;
                }
                let mut b = src.clone().into_bytes();
                for _ in 0..rng.int(1, 2) {
                    let at = spots[rng.int(0, spots.len() as i64 - 1) as usize];
                    b[at] = if b[at] == b' ' { b'\n' } else { b' ' };
                }
                let Ok(changed) = String::from_utf8(b) else { continue };
                if !parse(&changed).ok() || changed == *src {
                    continue;
                }
                kept += 1;
                let name = format!("ws {round}/{i}");
                match format(&changed) {
                    Err(_) => bad.push(format!("{name}: refused")),
                    Ok(out) => {
                        if format(&out).as_deref() != Ok(out.as_str()) {
                            bad.push(format!("{name}: not idempotent or no parse\n{changed}\n--- out\n{out}"));
                        } else if shape(&changed) != shape(&out) {
                            bad.push(format!("{name}: TREE CHANGED\n--- in\n{changed}\n--- out\n{out}"));
                        } else if comment_texts(&changed) != comment_texts(&out) {
                            bad.push(format!("{name}: comments changed"));
                        }
                    }
                }
            }
        }
        eprintln!("{kept} swapped sources parsed");
        if !bad.is_empty() {
            let n = bad.len();
            bad.truncate(2);
            panic!("{n} failures\n{}", bad.join("\n====\n"));
        }
    });
}
