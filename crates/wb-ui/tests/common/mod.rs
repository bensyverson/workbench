//! Bench views over `packages/view`, checked and run, for the tests that need a real `Val`.
#![allow(dead_code)]

use bench_check::{Checked, MemorySources, check};
use bench_eval::{Budget, Outcome, Program, Val};

/// `source` checked against the kit's `view` package. Panics with the findings when it does not check.
pub fn checked(source: &str) -> Checked {
    let ck = check("views.bench", source, &MemorySources::new());
    assert!(ck.ok(), "the fixture does not check: {:?}", ck.codes());
    ck
}

/// Runs the zero-argument function `name` of a checked fixture and gives its value.
pub fn run(ck: &Checked, name: &str) -> Val {
    let mut program = Program::new(ck, Budget::default()).expect("builds");
    match program.call(name, vec![]).expect("runs") {
        Outcome::Value(v) => v,
        other => panic!("{name} gave {other:?}"),
    }
}

pub mod page;

pub mod fixture;
pub mod golden;
