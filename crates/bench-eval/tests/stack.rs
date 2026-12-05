//! `[decide.budgets]`: the depth budget is the same on every backend, so the interpreter holds
//! all of it. Each shape here nests as deeply as the parser allows inside every call and then
//! recurses to the depth limit, on a thread sized by `Budget::stack_bytes` and nothing more.
//! A shape that ends in a `depth` trap before the budget is spent is a bug (`NEST_CAP` once did).

mod common;

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, RunError};

/// A shape: a function `f(n)` that nests `levels` constructs and calls `f(n - 1)` innermost.
/// `cost` is how many depth units each level of recursion takes (a lambda call counts too).
struct Shape {
    name: &'static str,
    make: fn(levels: usize) -> String,
    cost: u32,
}

fn repeat(open: &str, close: &str, levels: usize, inner: &str) -> String {
    format!("{}{inner}{}", open.repeat(levels), close.repeat(levels))
}

const SHAPES: &[Shape] = &[
    Shape {
        name: "parenthesized sums",
        make: |l| {
            let e = repeat("0 + (", ")", l, "f(n - 1)");
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nreturn {e} }}")
        },
        cost: 1,
    },
    Shape {
        name: "nested calls",
        make: |l| {
            let e = repeat("id(", ")", l, "f(n - 1)");
            format!(
                "fn id(x: int) -> int {{ return x }}\nfn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nreturn {e} }}"
            )
        },
        cost: 1,
    },
    Shape {
        name: "nested if statements",
        make: |l| {
            let b = repeat("if true {\n", "}\n", l, "r = f(n - 1)\n");
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nvar r = 0\n{b}return r }}")
        },
        cost: 1,
    },
    Shape {
        name: "nested for loops",
        make: |l| {
            let open: String = (0..l).map(|i| format!("for i{i} in 0 ..< 1 {{\n")).collect();
            let b = format!("{open}r = f(n - 1)\n{}", "}\n".repeat(l));
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nvar r = 0\n{b}return r }}")
        },
        cost: 1,
    },
    Shape {
        name: "nested while loops",
        make: |l| {
            let open: String = (0..l)
                .map(|i| format!("var w{i} = true\nwhile w{i} {{\nw{i} = false\n"))
                .collect();
            let b = format!("{open}r = f(n - 1)\n{}", "}\n".repeat(l));
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nvar r = 0\n{b}return r }}")
        },
        cost: 1,
    },
    Shape {
        name: "nested match statements",
        make: |l| {
            let b = repeat("match n {\n_ => {\n", "}\n}\n", l, "r = f(n - 1)\n");
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nvar r = 0\n{b}return r }}")
        },
        cost: 1,
    },
    Shape {
        name: "nested if expressions",
        make: |l| {
            let e = repeat("if n > 0 { 0 + ", " } else { 0 }", l, "f(n - 1)");
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nreturn {e} }}")
        },
        cost: 1,
    },
    Shape {
        name: "nested coalescing",
        make: |l| {
            let e = repeat("opt(n) ?? (", ")", l, "f(n - 1)");
            format!(
                "fn opt(n: int) -> int? {{ return none }}\nfn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nreturn {e} }}"
            )
        },
        cost: 1,
    },
    Shape {
        name: "nested record construction",
        make: |l| {
            let e = repeat("first(R(v: ", "))", l, "f(n - 1)");
            format!(
                "record R {{ v: int }}\nfn first(r: R) -> int {{ return r.v }}\nfn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nreturn {e} }}"
            )
        },
        cost: 1,
    },
    Shape {
        name: "a long left-leaning sum",
        make: |l| {
            let e = format!("f(n - 1){}", " + 0".repeat(l));
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nreturn {e} }}")
        },
        cost: 1,
    },
    Shape {
        name: "recursion through a lambda in nested blocks",
        make: |l| {
            let b = repeat("if true {\n", "}\n", l, "r = [1].map((x) => f(n - 1)).count - 1\n");
            format!("fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nvar r = 0\n{b}return r }}")
        },
        cost: 2,
    },
    Shape {
        name: "a mix of every statement",
        make: |l| {
            let mut open = String::new();
            let mut close = String::new();
            for i in 0..l {
                match i % 4 {
                    0 => {
                        open += "if true {\n";
                        close = format!("}}\n{close}");
                    }
                    1 => {
                        open += &format!("for i{i} in 0 ..< 1 {{\n");
                        close = format!("}}\n{close}");
                    }
                    2 => {
                        open += &format!("var w{i} = true\nwhile w{i} {{\nw{i} = false\n");
                        close = format!("}}\n{close}");
                    }
                    _ => {
                        open += "match n {\n_ => {\n";
                        close = format!("}}\n}}\n{close}");
                    }
                }
            }
            format!(
                "fn f(n: int) -> int {{ if n <= 0 {{ return 0 }}\nvar r = 0\n{open}r = f(n - 1)\n{close}return r }}"
            )
        },
        cost: 1,
    },
];

fn program(shape: &Shape, levels: usize, calls: &str) -> String {
    format!("{}\nfn main() -> int {{ return {calls} }}", (shape.make)(levels))
}

/// The most levels the parser and checker accept for this shape.
fn max_levels(shape: &Shape) -> usize {
    (1..=200)
        .take_while(|l| check_source(&format!("bench 1\n{}\n", program(shape, *l, "f(1)"))).ok())
        .last()
        .unwrap_or(0)
}

/// Runs `src`'s `main` on a stack of `bytes`; the result is its value or trap code.
fn run_on(bytes: usize, src: String, budget: Budget) -> String {
    bench_eval::run_on_stack(bytes, move || {
        let c = common::checked(&src);
        let mut p = Program::new(&c, budget).expect("new");
        match p.call("main", Vec::new()) {
            Ok(Outcome::Value(v)) => v.show(),
            Ok(Outcome::Failed(v)) => format!("fail:{}", v.show()),
            Err(RunError::Trap(t)) => format!("trap:{}", t.kind.code()),
            Err(e) => format!("error:{e:?}"),
        }
    })
}

/// Every shape at the depth limit: it fits `Budget::stack_bytes` and does not trap early.
#[test]
fn every_shape_runs_to_the_depth_limit_on_the_budgets_stack() {
    let budget = Budget::default();
    for shape in SHAPES {
        let levels = max_levels(shape);
        assert!(levels >= 30, "{}: the parser takes only {levels} levels", shape.name);
        // `main` is one level of depth; each call of `f` is `cost`.
        let reach = (budget.depth - 1) / shape.cost;
        let src = program(shape, levels, &format!("f({})", reach - 1));
        assert_eq!(
            run_on(budget.stack_bytes(), src, budget),
            "0",
            "{} at {levels} levels per call",
            shape.name
        );
    }
}

/// Past the limit it is the `depth` trap, still on that stack.
#[test]
fn every_shape_past_the_depth_limit_traps_depth_on_the_budgets_stack() {
    let budget = Budget::default();
    for shape in SHAPES {
        let levels = max_levels(shape);
        let src = program(shape, levels, "f(1000000)");
        assert_eq!(
            run_on(budget.stack_bytes(), src, budget),
            "trap:depth",
            "{} at {levels} levels per call",
            shape.name
        );
    }
}

#[test]
fn a_small_depth_budget_needs_a_proportionally_small_stack() {
    let small = Budget {
        depth: 10,
        ..Budget::default()
    };
    assert!(small.stack_bytes() < Budget::default().stack_bytes());
    let shape = &SHAPES[0];
    let levels = max_levels(shape);
    let src = program(shape, levels, "f(1000000)");
    assert_eq!(run_on(small.stack_bytes(), src, small), "trap:depth");
}

/// A host with less stack than the budget needs says so, and a program too deep for it gets a
/// `depth` trap (or finishes) instead of overflowing.
#[test]
fn a_host_with_a_small_stack_gets_a_trap_not_an_overflow() {
    for shape in SHAPES {
        let levels = max_levels(shape);
        let src = program(shape, levels, "f(1000000)");
        let out = bench_eval::run_on_stack(1 << 20, move || {
            let c = common::checked(&src);
            let mut p = Program::new(&c, Budget::default()).expect("new");
            p.set_stack_bytes(1 << 20);
            match p.call("main", Vec::new()) {
                Err(RunError::Trap(t)) => t.kind.code().to_string(),
                other => format!("{other:?}"),
            }
        });
        assert_eq!(out, "depth", "{}", shape.name);
    }
}

/// The wasm link-time stack (`.cargo/config.toml`) is the one the interpreter assumes there.
#[test]
fn the_wasm_link_stack_is_the_one_the_interpreter_assumes() {
    let path = format!("{}/../../.cargo/config.toml", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).expect("the root .cargo/config.toml");
    let want = format!("-zstack-size={}", bench_eval::WASM_STACK_BYTES);
    assert!(text.contains(&want), "{path} must link wasm with `{want}`");
    // And no wasm host asks for more than it was linked with.
    assert!(bench_eval::WASM_STACK_BYTES <= Budget::default().stack_bytes());
}

/// Measuring, not a check: `WB_STACK_KB=<n> cargo test -p bench-eval --test stack measure --
/// --ignored --nocapture` runs every shape on an `n` KiB stack and prints how each one fared.
#[test]
#[ignore = "a measuring tool; see its doc comment"]
fn measure() {
    // `npm run test:prerelease` runs every ignored test; with no size given there is nothing to measure.
    let Some(kb) = std::env::var("WB_STACK_KB").ok().and_then(|s| s.parse::<usize>().ok()) else {
        eprintln!("measure: set WB_STACK_KB to run it");
        return;
    };
    let budget = Budget::default();
    let only = std::env::var("WB_SHAPE").ok();
    for (i, shape) in SHAPES.iter().enumerate() {
        if only.as_ref().is_some_and(|o| o != &i.to_string()) {
            continue;
        }
        let levels = max_levels(shape);
        let src = program(shape, levels, "f(1000000)");
        println!("shape {i} ({}) at {levels} levels:", shape.name);
        println!("  {}", run_on(kb * 1024, src, budget));
    }
}
