//! Bench views over `packages/view`, checked and run, for the tests that need a real `Val`.
#![allow(dead_code)]

use bench_check::{Checked, MemorySources, UiEntryKind, check};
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

/// Runs the `ui` block's view `name` the way a host does (`[ui.view]`): with the state a
/// zero-argument `st` gives, the file's first Program, and a `View` a zero-argument `vw` gives.
/// A gesture keeps its record raw only under a `call_ui` run, so a test that reads one goes
/// through here, not `run`.
pub fn run_view(ck: &Checked, name: &str) -> Val {
    let mut program = Program::new(ck, Budget::default()).expect("builds");
    let root = program.ui_items()[0].root;
    let zero_arg = |program: &mut Program, f: &str| match program.call(f, vec![]) {
        Ok(Outcome::Value(v)) => v,
        other => panic!("{f} gave {other:?}"),
    };
    let (st, v) = (zero_arg(&mut program, "st"), zero_arg(&mut program, "vw"));
    let p = program.program_value("cfg").cloned().expect("the Program");
    match program.call_ui(root, UiEntryKind::View, name, vec![st, p, v]) {
        Ok(Outcome::Value(v)) => v,
        other => panic!("{name} gave {other:?}"),
    }
}

pub mod page;

pub mod fixture;
pub mod golden;
