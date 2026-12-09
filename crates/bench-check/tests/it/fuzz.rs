//! The checker never panics, whatever it is given, and never overflows a small stack.

use crate::common;

use crate::mutate;

use bench_check::*;
use bench_syntax::parse;
use wb_base::Rng;

fn pool() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for body in [
        "record P { x: int, y: int = 0, z: int? }\nenum Color { red, green }\nunion Shape { circle(r: f64), rect(w: f64, h: f64), dot }\nfn area(s: Shape) -> f64 {\nreturn match s {\n.circle(r) => r * r * 3.0\n.rect(w, h) => w * h\n.dot => 0\n}\n}\nfn f(xs: [int], m: [String: int], o: int?) -> int {\nvar t = 0\nfor v in xs { t += v }\nfor (k, n) in m { t += n + k.count }\nif o != none && o > 1 { t += o }\nlet ys = xs.map((v) => v * 2).filter((v) => v > 1)\nreturn t + ys.count + (o ?? 0)\n}",
        "fn g<T>(xs: [T], test: (T) -> bool) -> T? {\nfor x in xs {\nif test(x) { return x }\n}\nreturn none\n}\nfn h(s: String) -> int fails {\nlet n = s.toInt() ?? fail(\"no\")\nreturn n\n}\nfn k(s: String) -> int {\nreturn match h(s) {\n.ok(v) => v\n.failed(e) => e.chars.count\n}\n}\nlet K: [int] = [1, 2, 3]\nlet S: Set<String> = Set([\"a\"])",
        "record V { v: vec3, a: f64 }\nfn f(a: V, b: V) -> V {\nlet d = dot(a.v, b.v) + length(a.v - b.v)\nreturn V(v: normalize(a.v) * d, a: min(a.a, 1) + max(0, b.a))\n}\nfn r(x: f64) -> f64 { return roundHalfEven(x) + sqrt(abs(x)) + x ** 2 + pi }",
    ] {
        out.push(format!("bench 1\n{body}\n"));
    }
    let legs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/legs");
    let mut stack = vec![legs];
    while let Some(d) = stack.pop() {
        let mut es: Vec<_> = std::fs::read_dir(d)
            .expect("dir")
            .map(|e| e.expect("e").path())
            .collect();
        es.sort();
        for p in es {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "bench")
                && let Ok(s) = std::fs::read_to_string(&p)
                && parse(&s).ok()
            {
                out.push(s);
            }
        }
    }
    out
}

/// Replaces one word of a program with another from a vocabulary: most results still parse and
/// are ill-typed in some new way.
fn word_mutants(pool: &[String], seed: u32, count: usize) -> Vec<String> {
    const VOCAB: &[&str] = &[
        "int",
        "f64",
        "f32",
        "u8",
        "String",
        "Char",
        "bool",
        "[int]",
        "[String: int]",
        "Set<int>",
        "none",
        "true",
        "0",
        "1",
        "-1",
        "2.5",
        "\"x\"",
        "'c'",
        "xs",
        "m",
        "o",
        "count",
        "first",
        "map",
        "x",
        "self",
        "T",
        "fails",
        "try",
        "inout",
        "&",
        "??",
        "?.",
        "==",
        "<",
        "+",
        "**",
        "%",
        ".red",
        ".circle",
        "_",
        "vec2",
        "pi",
        "core",
        "min",
        "List",
        "unwrap",
        "else",
    ];
    let mut rng = Rng::new(seed);
    let mut rnd = |n: usize| rng.int(0, n as i64 - 1) as usize;
    (0..count)
        .map(|_| {
            let src = &pool[rnd(pool.len())];
            let mut out = String::new();
            let words: Vec<&str> = src
                .split_inclusive(|c: char| !(c.is_alphanumeric() || c == '_'))
                .collect();
            let hits = 1 + rnd(3);
            let targets: Vec<usize> = (0..hits).map(|_| rnd(words.len().max(1))).collect();
            for (i, w) in words.iter().enumerate() {
                if targets.contains(&i) {
                    let tail: String = w.chars().skip_while(|c| c.is_alphanumeric() || *c == '_').collect();
                    out.push_str(VOCAB[rnd(VOCAB.len())]);
                    out.push_str(&tail);
                } else {
                    out.push_str(w);
                }
            }
            out
        })
        .collect()
}

fn imports() -> MemorySources {
    MemorySources::new()
        .with_file(
            "lib.bench",
            "bench 1\npub fn double(x: int) -> int { return x * 2 }\npub record P { x: int }\n",
        )
        .with_package("pkg", "bench 1\nexport fn id<T>(x: T) -> T { return x }\n")
}

#[test]
#[ignore = "prerelease"]
fn character_level_mutants_never_panic() {
    let pool = pool();
    let mut checked = 0;
    for m in mutate::mutants(&pool, 12345, 4000) {
        let c = check("main.bench", &m, &imports());
        if c.diagnostics.iter().all(|d| !d.diagnostic.code.starts_with('E')) {
            checked += 1;
        }
    }
    assert!(
        checked > 100,
        "only {checked} mutants parsed: the fuzz reaches the checker too rarely"
    );
}

#[test]
#[ignore = "prerelease"]
fn word_level_mutants_reach_the_checker_and_never_panic() {
    let pool = pool();
    let mut parsed = 0;
    let mut refused = 0;
    for m in word_mutants(&pool, 777, 6000) {
        let c = check("main.bench", &m, &imports());
        if c.diagnostics.iter().all(|d| !d.diagnostic.code.starts_with('E')) {
            parsed += 1;
            if !c.ok() {
                refused += 1;
            }
        }
    }
    assert!(parsed > 800, "only {parsed} of 6000 mutants parsed");
    assert!(
        refused > 300,
        "only {refused} parsed mutants were refused by the checker"
    );
}

#[test]
fn token_soups_never_panic() {
    const TOKENS: &[&str] = &[
        "fn", "f", "(", ")", "{", "}", "let", "var", "x", "=", "1", "2.5", "\"s{x}\"", "+", "-", "*", "?", "??", "?.",
        ".", "[", "]", ",", ":", "->", "=>", "int", "[int]", "match", "if", "else", "for", "in", "while", "return",
        "try", "fail", "none", "record", "enum", "union", "use", "pub", "type", "\n", "\n", "inout", "&", "is", "_",
        "..<", "Set", "<", ">", "core", "fails", "default", "max",
    ];
    let mut rng = Rng::new(4242);
    for _ in 0..4000 {
        let n = rng.int(1, 60);
        let mut s = String::from("bench 1\n");
        for _ in 0..n {
            s.push_str(TOKENS[rng.int(0, TOKENS.len() as i64 - 1) as usize]);
            s.push(' ');
        }
        let _ = check("main.bench", &s, &imports());
    }
}

#[test]
fn programs_with_no_edition_line_and_odd_bytes_never_panic() {
    for s in [
        "",
        "\u{0}",
        "bench 1",
        "bench 1\nfn",
        "fn f() {}",
        "bench 1\nuse \"\"",
        "bench 1\nuse \".bench\"\nfn f() { .bench.x() }",
        "bench 1\nlet K: int = \u{1F600}",
    ] {
        let _ = check("main.bench", s, &imports());
    }
}

/// A deeply nested program gives a diagnostic, not a stack overflow, on a 1 MiB stack.
#[test]
fn deep_nesting_does_not_overflow_a_small_stack() {
    let long_chain = format!("bench 1\nfn f() -> int {{ return {} }}\n", vec!["1"; 5000].join(" + "));
    let deep_parens = format!(
        "bench 1\nfn f() -> int {{ return {}1{} }}\n",
        "(".repeat(140),
        ")".repeat(140)
    );
    let deep_list = format!(
        "bench 1\nfn f() {{ let a = {}1{} }}\n",
        "[".repeat(140),
        "]".repeat(140)
    );
    let deep_calls = format!(
        "bench 1\nfn g(x: int) -> int {{ return x }}\nfn f() -> int {{ return {}1{} }}\n",
        "g(".repeat(140),
        ")".repeat(140)
    );
    let deep_chain_calls = format!(
        "bench 1\nfn g(x: int) -> int {{ return x }}\nfn f() -> int {{ return 1{} }}\n",
        ".g()".repeat(5000)
    );
    let deep_if = format!(
        "bench 1\nfn f(c: bool) -> int {{ return {} 1 {} }}\n",
        "if c { 2 } else {".repeat(100),
        "}".repeat(100)
    );
    let long_coalesce = format!(
        "bench 1\nfn f(o: int?) -> int {{ return {} 0 }}\n",
        "o ?? ".repeat(3000)
    );
    let long_member_chain = format!(
        "bench 1\nrecord R {{ r: R? }}\nfn f(a: R?) -> R? {{ return a{} }}\n",
        "?.r".repeat(3000)
    );
    // The flow pass's shapes: narrowing tests, loops that change a place, `&&` chains, lambdas.
    let deep_narrowing = format!(
        "bench 1\nfn f(x: int?) -> int {{\n{} return x {}\nreturn 0\n}}\n",
        "if x != none {".repeat(140),
        "}".repeat(140)
    );
    let deep_loops = format!(
        "bench 1\nfn f(a: int?) -> int {{\nvar x = a\n{} x = none {}\nreturn 0\n}}\n",
        "while x != none {".repeat(140),
        "}".repeat(140)
    );
    let long_and = format!(
        "bench 1\nfn f(x: int?) -> bool {{ return {} x != none }}\n",
        "x != none && ".repeat(140)
    );
    let mut deep_lambdas = String::from("bench 1\nfn f(xs: [int]) { let r = ");
    for i in 0..60 {
        deep_lambdas.push_str(&format!("xs.map((a{i}) => "));
    }
    deep_lambdas.push_str("xs.count");
    deep_lambdas.push_str(&")".repeat(60));
    deep_lambdas.push_str(" }\n");
    let deep_match = format!(
        "bench 1\nenum C {{ a, b }}\nfn f(c: C) -> int {{\n{} return 1 {}\nreturn 0\n}}\n",
        "match c { .a => { return 0 } .b => {".repeat(70),
        "} }".repeat(70)
    );
    for src in [
        deep_narrowing,
        deep_loops,
        long_and,
        deep_lambdas,
        deep_match,
        long_chain,
        deep_parens,
        deep_list,
        deep_calls,
        deep_chain_calls,
        deep_if,
        long_coalesce,
        long_member_chain,
    ] {
        std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || {
                let _ = check("main.bench", &src, &imports());
            })
            .expect("spawn")
            .join()
            .expect("the checker overflowed its stack or panicked");
    }
}

/// Chains of declarations thousands long: aliases, constants, imports.
#[test]
fn long_declaration_chains_do_not_overflow_a_small_stack() {
    let mut aliases = String::from("bench 1\n");
    for i in 0..3000 {
        aliases.push_str(&format!("type A{i} = A{}\n", i + 1));
    }
    aliases.push_str("type A3000 = int\n");
    let mut consts = String::from("bench 1\n");
    for i in 0..3000 {
        consts.push_str(&format!("let C{i}: int = C{} + 1\n", i + 1));
    }
    consts.push_str("let C3000: int = 0\n");
    let mut files = MemorySources::new();
    for i in 0..300 {
        files = files.with_file(
            &format!("m{i}.bench"),
            &format!(
                "bench 1\nuse \"m{}.bench\" {{ g{} }}\npub fn g{i}() -> int {{ return g{}() }}\n",
                i + 1,
                i + 1,
                i + 1
            ),
        );
    }
    files = files.with_file("m300.bench", "bench 1\npub fn g300() -> int { return 1 }\n");
    for (src, provider) in [
        (aliases, MemorySources::new()),
        (consts, MemorySources::new()),
        (
            "bench 1\nuse \"m0.bench\" { g0 }\nfn f() -> int { return g0() }\n".to_string(),
            files,
        ),
    ] {
        std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || {
                let c = check("main.bench", &src, &provider);
                assert!(c.files.len() > 1);
            })
            .expect("spawn")
            .join()
            .expect("the checker overflowed its stack or panicked");
    }
}

/// Hundreds of declarations and a long file stay fast.
#[test]
fn timed_a_big_program_checks_quickly() {
    let mut s = String::from("bench 1\n");
    for i in 0..400 {
        s.push_str(&format!("record R{i} {{ a: int, b: [int] }}\nfn fun{i}(r: R{i}) -> int {{ var t = 0\nfor v in r.b {{ t += v * r.a }}\nreturn t + {i} }}\n"));
    }
    let start = std::time::Instant::now();
    let c = check("main.bench", &s, &MemorySources::new());
    assert!(c.ok(), "{}", common::describe(&c));
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}
