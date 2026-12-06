//! `bench_rt::Engine` as bench-eval meets it: the outcome or trap, the counts (also when a run
//! trapped), the budget given per call, the trap's function name, and a call that owns its stack.

use crate::common;

use bench_eval::{Budget, Counts, Engine, Outcome, Program, RunError, TrapKind};

const WIDE: Budget = Budget {
    steps: 10_000_000,
    depth: 372,
    cells: 10_000_000,
};

#[test]
fn an_execution_reports_the_outcome_and_what_it_counted() {
    let _rule = "decide.budgets";
    let c = common::checked("fn main() -> int { return [1, 2, 3].map((x) => x + 1).count }");
    let mut p = Program::new(&c, WIDE).unwrap();
    let run = p.execute("main", Vec::new(), WIDE);
    assert!(
        matches!(run.result, Ok(Outcome::Value(bench_eval::Val::Int(3)))),
        "{:?}",
        run.result
    );
    // main and three lambda calls are steps; main and one lambda at a time are depth 2; `map`
    // made three cells, and the core function itself is neither a step nor a depth.
    assert_eq!(
        run.counts,
        Counts {
            steps: 4,
            depth: 2,
            cells: 3
        }
    );
}

#[test]
fn the_counts_start_over_each_call_and_the_budget_is_the_calls() {
    let c = common::checked("fn main() -> int { var t = 0\nfor i in 0 ..< 5 { t += i }\nreturn t }");
    let mut p = Program::new(&c, WIDE).unwrap();
    let a = p.execute("main", Vec::new(), WIDE);
    let b = p.execute("main", Vec::new(), WIDE);
    assert_eq!(a.counts, b.counts);
    assert_eq!(a.counts.steps, 6);
    // The same program under a tighter budget on the next call stops where the budget says, and
    // the counts show where.
    let tight = Budget { steps: 3, ..WIDE };
    let run = p.execute("main", Vec::new(), tight);
    match run.result {
        Err(RunError::Trap(t)) => assert_eq!(t.kind, TrapKind::Steps),
        other => panic!("{other:?}"),
    }
    assert_eq!(run.counts.steps, 4, "the step that passed the budget is counted");
}

#[test]
fn a_trap_names_its_function() {
    let c = common::checked("fn helper(a: int) -> int { return 10 / a }\nfn main() -> int { return helper(0) }");
    let mut p = Program::new(&c, WIDE).unwrap();
    match p.execute("main", Vec::new(), WIDE).result {
        Err(RunError::Trap(t)) => {
            assert_eq!(t.kind, TrapKind::DivisionByZero);
            assert_eq!(t.function, "helper");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_trap_in_a_constant_names_it() {
    let c = common::checked("let K: int = 1 / 0\nfn main() -> int { return K }");
    match Program::new(&c, WIDE) {
        Err(RunError::Trap(t)) => assert_eq!(t.function, "K"),
        other => panic!("{:?}", other.map(|_| ())),
    }
}

/// The call owns its stack, so a caller on a stack far smaller than a test thread's gets a
/// `depth` trap from deep recursion, not an overflow.
#[test]
fn a_call_on_a_tiny_caller_stack_traps_depth_instead_of_overflowing() {
    let out = std::thread::Builder::new()
        .stack_size(64 << 10)
        .spawn(|| {
            let c = common::checked("fn f(n: int) -> int { return 1 + f(n + 1) }\nfn main() -> int { return f(0) }");
            let mut p = Program::new(&c, WIDE).unwrap();
            match p.execute("main", Vec::new(), WIDE).result {
                Err(RunError::Trap(t)) => t.kind.code().to_string(),
                other => format!("{other:?}"),
            }
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(out, "depth");
}
