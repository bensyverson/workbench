//! Probes from the rev48-rt review of commit 7751eda5.

use crate::common;

use bench_eval::{Budget, Engine, Outcome, Program, RunError, TrapKind};

const WIDE: Budget = Budget {
    steps: 10_000_000,
    depth: 372,
    cells: 10_000_000,
};

const SRC: &str = "fn main() -> int { var t = 0\nfor i in 0 ..< 5 { t += i }\nreturn t }";

/// `call` is documented to use the budget the program was built with; an `execute` under a
/// tighter budget must not change it.
#[test]
fn call_after_execute_uses_the_programs_own_budget() {
    let c = common::checked(SRC);
    let mut p = Program::new(&c, WIDE).unwrap();
    let tight = Budget { steps: 3, ..WIDE };
    let run = p.execute("main", Vec::new(), tight);
    assert!(matches!(run.result, Err(RunError::Trap(ref t)) if t.kind == TrapKind::Steps));
    assert!(
        matches!(p.call("main", Vec::new()), Ok(Outcome::Value(_))),
        "call used the tight budget"
    );
}

/// A call that never started (no such function) counted nothing.
#[test]
fn an_execution_that_never_started_reports_zero_counts() {
    let c = common::checked(SRC);
    let mut p = Program::new(&c, WIDE).unwrap();
    let ok = p.execute("main", Vec::new(), WIDE);
    assert!(ok.counts.steps > 0);
    let none = p.execute("nope", Vec::new(), WIDE);
    assert!(matches!(none.result, Err(RunError::NoSuchFunction(_))));
    assert_eq!(none.counts.steps, 0, "stale counts from the previous call");
}
