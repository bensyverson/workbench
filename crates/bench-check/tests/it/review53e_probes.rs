//! rev53e's probes of 6a4a03e4: the flow pass in language hooks must decide as it does in a plain
//! function, for the same body.

use crate::common;

use common::*;

const HEAD: &str = "name Op\nunion Problem { loop(at: int), empty }\npub builder B { title: String, op: [new Op] }\nrecord State { n: int, o: int?, label: String = \"\", xs: [int] = [] }\nfn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\n";

fn in_step(stmts: &str) -> String {
    format!(
        "{HEAD}pub language B {{\nfn init(p: B) -> State {{ return State(n: 0, o: none) }}\nfn step(st: inout State, p: B) {{ {stmts}\nst.n += 1 }}\nfn text(st: State, p: B) -> String {{ return p.title }}\n}}"
    )
}

fn in_text(stmts: &str) -> String {
    format!(
        "{HEAD}pub language B {{\nfn init(p: B) -> State {{ return State(n: 0, o: none) }}\nfn step(st: inout State, p: B) {{ st.n += 1 }}\nfn text(st: State, p: B) -> String {{ {stmts}\nreturn p.title }}\n}}"
    )
}

fn in_fn_inout(stmts: &str) -> String {
    format!(
        "{HEAD}fn f(st: inout State, p: B) {{ {stmts}\nst.n += 1 }}\npub language B {{\nfn init(p: B) -> State {{ return State(n: 0, o: none) }}\nfn step(st: inout State, p: B) {{ st.n += 1 }}\nfn text(st: State, p: B) -> String {{ return p.title }}\n}}"
    )
}

fn in_fn_plain(stmts: &str) -> String {
    format!(
        "{HEAD}fn f(st: State, p: B) -> String {{ {stmts}\nreturn p.title }}\npub language B {{\nfn init(p: B) -> State {{ return State(n: 0, o: none) }}\nfn step(st: inout State, p: B) {{ st.n += 1 }}\nfn text(st: State, p: B) -> String {{ return p.title }}\n}}"
    )
}

fn codes_of(src: &str) -> Vec<String> {
    let c = run(src);
    let mut v: Vec<String> = c.codes().iter().map(|s| s.to_string()).collect();
    v.sort();
    v.dedup();
    v
}

const SNIPPETS: &[&str] = &[
    // narrowing by early return, then a plain read of the path
    "if st.o == none { return }\nlet a = st.o\nlet b: int = a",
    "if st.o != none { let a: int = st.o\nst.n = a }",
    "let a = st.o\nst.n = a",
    "st.n = st.o",
    "if st.o != none { st.n = st.o }",
    "if st.o != none { st.n = st.o\nst.o = none\nst.n = st.o }",
    // a lambda inside a hook
    "let f = (q: int?) => q + 1\nst.n = f(1)",
    "let f = (q: int?) => if q != none { q + 1 } else { 0 }\nst.n = f(1)",
    "let ys = st.xs.map((x) => st.o + x)",
    "let ys = st.xs.map((x) => if st.o != none { st.o + x } else { x })",
    // nested blocks and loops
    "for i in st.xs { let z: int? = none\nif i > 0 { let w: int = z } }",
    "while st.n < 3 { var z: int\nif st.n > 1 { z = 1 }\nst.n += z }",
    "var z: int\nif st.n > 1 { z = 1 }\nst.n += z",
    "var z: int\nif st.n > 1 { z = 1 } else { z = 2 }\nst.n += z",
    // try
    "let v = risky(1)",
    "let v = try risky(1)",
    "let ys = st.xs.map((x) => risky(x))",
    // match
    "match st.o { .none => {} }",
    "let u: Problem = .empty\nmatch u { .loop(at) => { st.n = at } .empty => {} }",
];

#[test]
fn probe_hook_flow_agrees_with_plain_function() {
    let mut diffs = Vec::new();
    for s in SNIPPETS {
        let a = codes_of(&in_fn_inout(s));
        let b = codes_of(&in_step(s));
        if a != b {
            diffs.push(format!("step: {s:?}\n  fn {a:?}\n  hook {b:?}"));
        }
        let a = codes_of(&in_fn_plain(s));
        let b = codes_of(&in_text(s));
        if a != b {
            diffs.push(format!("text: {s:?}\n  fn {a:?}\n  hook {b:?}"));
        }
    }
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

fn step_ports(ports: &str) -> String {
    format!(
        "record Edit {{ at: int }}\nunion Ev {{ a(x: int), b, c }}\ntype E = Ev\nrecord St {{ n: int }}\nlet CAP: int = 3\nlet BIG: int = 9\npub builder B {{ t: [int] }}\npub language B {{\nfn init(p: B) -> St {{ return St(n: 0) }}\nfn step(st: inout St, p: B, {ports}) {{ st.n += 1 }}\n}}\n"
    )
}

#[test]
fn probe_case_max_shapes() {
    let cases: &[(&str, bool)] = &[
        ("ev: [Ev max 2, a max CAP]", false),
        ("ev: [Ev max CAP, a max CAP]", true),
        ("ev: [Ev max CAP, a max BIG]", false),
        ("ev: [E max 4, a max 2]", true),
        ("ev: [Ev max 4, a max 2, a max 3]", false),
        ("ev: [Ev max 4, a max 0]", false),
        ("ev: [Ev last 4, a max 2]", false),
        ("ev: [Edit max 4, a max 2]", false),
        ("ev: [int max 4, a max 2]", false),
        ("ev: [Ev max 4, a max 2], ed: [Edit max 3]", true),
        ("ev: [Ev max 4, a max 2]?", false),
        ("ev: [[Ev max 4, a max 2]]", false),
        ("ev: [Ev max 4, a max 2] = []", false),
    ];
    let mut bad = Vec::new();
    for (ports, ok) in cases {
        let c = run(&step_ports(ports));
        let accepted = c.ok();
        if accepted != *ok {
            bad.push(*ports);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// The unopened optional is refused in a hook at each position the flow pass must reach: a plain
/// read of `step`'s inout state, inside a lambda, inside a nested block and loop; and each narrowed
/// form beside it is accepted.
#[test]
fn an_unopened_optional_is_refused_at_every_hook_position() {
    let bad = [
        "st.n = st.o",
        "let ys = st.xs.map((x) => st.o + x)",
        "for i in st.xs { let z: int? = none\nif i > 0 { let w: int = z } }",
        "let f = (q: int?) => q + 1\nst.n = f(1)",
        "if st.o != none { st.o = none\nst.n = st.o }",
    ];
    let good = [
        "if st.o != none { st.n = st.o }",
        "let ys = st.xs.map((x) => if st.o != none { st.o + x } else { x })",
        "let f = (q: int?) => if q != none { q + 1 } else { 0 }\nst.n = f(1)",
    ];
    for s in bad {
        assert!(codes_of(&in_step(s)).contains(&"A048".to_string()), "{s}");
    }
    for s in good {
        assert!(run(&in_step(s)).ok(), "{s}");
    }
}
