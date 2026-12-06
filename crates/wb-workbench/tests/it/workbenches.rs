//! `workbenches`: which of a built file's Programs are workbenches, so `wb check`, `wb play` and
//! `wb show` can name them. A part is a Program too and is not one.

use crate::common;
use bench_check::check;
use bench_eval::{Budget, Program};
use common::*;

fn names(entry: &str) -> Vec<String> {
    let sources = packages();
    let c = check("main.bench", entry, &sources);
    assert!(c.ok(), "{:?}", c.codes());
    let built = Program::build(&c, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    wb_workbench::workbenches(&c, &built.program)
}

const HEAD: &str = "bench 1\nuse \"workbench\" { Workbench }\nuse \"hub\" { Hub }\nuse \"knob\" { Knob }\n";

#[test]
fn a_file_with_two_workbenches_lists_both_and_no_part() {
    let entry = format!(
        "{HEAD}let amount = param(1.0, in: 0.0...2.0)\nlet p = Hub()\nlet k = Knob().amount(amount)\n\
         pub let first = Workbench()\n  .part(p)\n  .show(p)\npub let second = Workbench()\n  .part(k)\n  .show(k)\n"
    );
    assert_eq!(names(&entry), ["first", "second"]);
}

#[test]
fn a_file_with_parts_and_no_workbench_lists_none() {
    assert!(names("bench 1\nuse \"hub\" { Hub }\npub let p = Hub()\n").is_empty());
}
