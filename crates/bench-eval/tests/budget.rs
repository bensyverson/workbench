//! Budgets, trap spans, the host API and the never-panic, never-overflow promises.

mod common;

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, RunError, Val};

fn on_small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(f)
        .expect("spawn")
        .join()
        .expect("the interpreter panicked or overflowed the stack")
}

fn trap_of(src: &str, budget: Budget) -> (String, usize, usize) {
    match common::run_with(src, budget) {
        Err(RunError::Trap(t)) => (t.kind.code().to_string(), t.span.start, t.span.end),
        other => panic!("not a trap: {other:?}"),
    }
}

#[test]
fn an_endless_loop_runs_out_of_steps() {
    let b = Budget {
        steps: 1000,
        ..Budget::default()
    };
    assert_eq!(trap_of("fn main() { while true { } }", b).0, "steps");
}

#[test]
fn a_for_loop_pass_costs_a_step() {
    let b = Budget {
        steps: 50,
        ..Budget::default()
    };
    assert_eq!(
        trap_of("fn main() { var t = 0\nfor i in 0 ..< 100 { t += 1 } }", b).0,
        "steps"
    );
}

#[test]
fn recursion_trips_the_depth_budget_on_a_1_mib_stack() {
    let (code, ..) = on_small_stack(|| {
        trap_of(
            "fn f(n: int) -> int { return f(n + 1) + 1 }\nfn main() -> int { return f(0) }",
            Budget::default(),
        )
    });
    assert_eq!(code, "depth");
}

#[test]
fn deep_recursion_through_lambdas_and_matches_trips_depth_too() {
    let src = "union U { a(n: int), b }\nfn f(u: U, n: int) -> int { return match u {\n.a(n) => [1].map((x) => f(u, n + 1)).first ?? 0\n.b => 0\n} }\nfn main() -> int { return f(.a(n: 1), 0) }";
    let (code, ..) = on_small_stack(move || trap_of(src, Budget::default()));
    assert_eq!(code, "depth");
}

#[test]
fn a_wide_budget_is_the_hosts_to_set() {
    let b = Budget {
        depth: 5,
        ..Budget::default()
    };
    let src = "fn f(n: int) -> int { if n == 0 { return 0 }\nreturn f(n - 1) }\nfn main() -> int { return f(10) }";
    assert_eq!(trap_of(src, b).0, "depth");
    assert_eq!(common::show(src), "0");
}

#[test]
fn the_cell_budget_stops_list_growth() {
    let b = Budget {
        cells: 100,
        ..Budget::default()
    };
    assert_eq!(
        trap_of("fn main() { var xs: [int] = []\nwhile true { xs.push(1) } }", b).0,
        "cells"
    );
}

#[test]
fn a_trap_names_the_span_of_what_stopped() {
    let src = "fn main() -> int { let z: int = 0\nreturn 10 / z }";
    let (code, a, b) = trap_of(src, Budget::default());
    let full = format!("bench 1\n{src}\n");
    assert_eq!(code, "division-by-zero");
    assert_eq!(&full[a..b], "10 / z");
}

#[test]
fn a_long_expression_runs() {
    // The parser refuses a tree deeper than 150, so this is the deepest chain that checks.
    let terms: Vec<String> = (0..140).map(|_| "1".to_string()).collect();
    let src = format!("fn main() -> int {{ return {} }}", terms.join(" + "));
    assert_eq!(on_small_stack(move || common::show(&src)), "140");
}

#[test]
fn a_constant_that_traps_stops_the_program_before_it_runs() {
    let c = check_source(
        "bench 1\nfn zero() -> int { return 0 }\nlet K: int = 1 / zero()\nfn main() -> int { return K }\n",
    );
    assert!(c.ok(), "{:?}", c.diagnostics);
    assert!(matches!(Program::new(&c, Budget::default()), Err(RunError::Trap(_))));
}

#[test]
fn the_host_calls_a_function_with_arguments() {
    let c = check_source(
        "bench 1\nfn add(a: int, b: int = 5) -> int { return a + b }\nfn bad() -> int fails { fail(\"no\") }\n",
    );
    assert!(c.ok());
    let mut p = Program::new(&c, Budget::default()).expect("new");
    match p.call("add", vec![Val::Int(1), Val::Int(2)]) {
        Ok(Outcome::Value(v)) => assert_eq!(v.show(), "3"),
        other => panic!("{other:?}"),
    }
    match p.call("add", vec![Val::Int(1)]) {
        Ok(Outcome::Value(v)) => assert_eq!(v.show(), "6"),
        other => panic!("{other:?}"),
    }
    match p.call("bad", vec![]) {
        Ok(Outcome::Failed(v)) => assert_eq!(v.show(), "\"no\""),
        other => panic!("{other:?}"),
    }
    assert!(matches!(p.call("nope", vec![]), Err(RunError::NoSuchFunction(_))));
    assert!(matches!(
        p.call("add", vec![]),
        Err(RunError::Arity { expected: 2, got: 0 })
    ));
}

#[test]
fn an_unchecked_program_does_not_run() {
    let c = check_source("bench 1\nfn main() -> int { return x }\n");
    assert!(!c.ok());
    assert!(matches!(Program::new(&c, Budget::default()), Err(RunError::NotChecked)));
}

#[test]
fn fat_expressions_in_a_recursion_trap_instead_of_overflowing_the_stack() {
    let terms: Vec<String> = (0..120).map(|_| "1".to_string()).collect();
    let src = format!(
        "fn f(n: int) -> int {{ return f(n + 1) + {} }}\nfn main() -> int {{ return f(0) }}",
        terms.join(" + ")
    );
    let (code, ..) = on_small_stack(move || trap_of(&src, Budget::default()));
    assert_eq!(code, "depth");
}
