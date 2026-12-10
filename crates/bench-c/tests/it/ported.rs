//! The ported primitives (the porting list in `crates/bench-lir/README.md`) as emitted C: two
//! programs of each primitive from bench-lir's `ported_cases` run in the interpreter and as C, at
//! the default budget and with steps and cells cut one short, and the two agree on value, trap,
//! counts and memory.

use crate::harness::{Case, parity};
use crate::run_common::{checked, lowered, tree};
use bench_rt::Budget;
use std::collections::BTreeMap;

#[path = "../../../bench-lir/tests/ported_cases/mod.rs"]
mod ported_cases;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

#[test]
fn two_programs_of_each_ported_primitive_run_in_c_as_the_interpreter_runs_them() {
    let mut taken: BTreeMap<&str, usize> = BTreeMap::new();
    let mut run = 0;
    for (name, src) in ported_cases::cases() {
        let n = taken.entry(name).or_default();
        *n += 1;
        if *n > 2 {
            continue;
        }
        let c = checked(&src);
        let ir = lowered(&c, "main").expect("lowers");
        let lir = bench_lir::lower::lower(&ir, &["main"]).expect("compiles");
        assert!(
            lir.prims
                .iter()
                .all(|p| !ported_cases::PORTED.contains(&p.name.as_str())),
            "{name}: bridged"
        );
        let fid = ir.entries.iter().find(|(n, _)| n == "main").expect("main").1;
        let abi = bench_lir::lower::entry_abi(&ir, fid).expect("abi");
        let res = (abi.args_size.next_multiple_of(16), abi.result_size);
        let counts = tree(&c, "main", Vec::new(), B).counts;
        let budgets = [
            B,
            Budget {
                steps: counts.steps.saturating_sub(1),
                ..B
            },
            Budget {
                cells: counts.cells.saturating_sub(1),
                ..B
            },
        ];
        let cases: Vec<Case> = budgets
            .iter()
            .map(|b| {
                let mut case = Case::new("entry$main", &[], *b);
                case.entry = Some(res);
                case
            })
            .collect();
        parity(&lir, &cases, &["-O0"], true);
        run += 1;
    }
    println!("{run} programs agree");
    assert!(run >= 20, "{run}");
}
