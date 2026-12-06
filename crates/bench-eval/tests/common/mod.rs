//! The harness: `rt!(name, "rule.id", source, expected)` checks a program, runs its `main` and
//! compares the value's `show()`; a failure shows as `fail:<value>`, a trap as `trap:<code>`.
//! The rule id is what `tests/it/coverage.rs` reads.
#![allow(dead_code)]

use bench_check::{Checked, check_source};
use bench_eval::{Budget, Outcome, Program, RunError, Val};

pub fn checked(src: &str) -> Checked {
    let full = format!("bench 1\n{src}\n");
    let c = check_source(&full);
    assert!(c.ok(), "does not check: {:?}\n{full}", c.diagnostics);
    c
}

/// Runs `main` on the calling thread, whose stack is the test harness's: only for a program
/// that does not recurse deeply (`show_with` gives the stack the budget needs).
pub fn run_with(src: &str, budget: Budget) -> Result<Outcome, RunError> {
    let c = checked(src);
    let mut p = Program::new(&c, budget)?;
    p.call("main", Vec::new())
}

pub fn value(src: &str) -> Val {
    match run_with(src, Budget::default()) {
        Ok(Outcome::Value(v)) => v,
        other => panic!("not a value: {other:?}"),
    }
}

pub fn show(src: &str) -> String {
    show_with(src, Budget::default())
}

/// Like `show`, under the host's budget `b`.
pub fn show_with(src: &str, b: Budget) -> String {
    let src = src.to_string();
    bench_eval::run_on_stack(b.stack_bytes(), move || match run_with(&src, b) {
        Ok(Outcome::Value(v)) => v.show(),
        Ok(Outcome::Failed(v)) => format!("fail:{}", v.show()),
        Err(RunError::Trap(t)) => format!("trap:{}", t.kind.code()),
        Err(e) => format!("error:{e:?}"),
    })
}

#[allow(unused_macros)]
macro_rules! rt {
    ($name:ident, $id:expr, $src:expr, $want:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $id;
            assert_eq!($crate::common::show($src), $want);
        }
    };
}
