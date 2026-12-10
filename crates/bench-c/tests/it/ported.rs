//! The ported primitives (the porting list in `crates/bench-lir/README.md`) as emitted C: two
//! programs of each primitive from bench-lir's `ported_cases`, every structure its generic
//! gestures show and every blob read run in the interpreter and as C, at the default budget and
//! with steps and cells cut one short, and the two agree on value, trap, counts and memory.

use crate::harness::{Case, parity};
use crate::run_common::{checked, ir as ir_run, lowered, tree};
use bench_rt::Budget;
use std::collections::BTreeMap;

#[path = "../../../bench-lir/tests/ported_cases/mod.rs"]
mod ported_cases;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// The fast suite's sample: one program of each primitive, of the structures shown and of the
/// blob reads.
#[test]
fn a_sample_of_the_ported_primitives_runs_in_c_as_the_interpreter_runs_them() {
    run_in_c(1, 20);
}

/// Four programs of each primitive, every structure shown and every blob read.
#[test]
#[ignore = "prerelease"]
fn the_ported_primitives_run_in_c_as_the_interpreter_runs_them() {
    run_in_c(4, 150);
}

fn run_in_c(per_name: usize, at_least: usize) {
    let mut taken: BTreeMap<&str, usize> = BTreeMap::new();
    let mut run = 0;
    let programs = ported_cases::cases()
        .into_iter()
        .map(|(name, src)| (name, src, None))
        .chain(ported_cases::shown_cases().into_iter().map(|src| ("shown", src, None)))
        .chain(
            ported_cases::blob_cases()
                .into_iter()
                .map(|(src, hash)| ("blob", src, Some(hash))),
        );
    for (name, src, blob) in programs {
        let n = taken.entry(name).or_default();
        *n += 1;
        let every = per_name > 1 && (name == "shown" || name == "blob");
        if *n > per_name && !every {
            continue;
        }
        let c = checked(&src);
        let ir = lowered(&c, "main").expect("lowers");
        let lir = bench_lir::lower::lower(&ir, &["main"]).expect("compiles");
        let fid = ir.entries.iter().find(|(n, _)| n == "main").expect("main").1;
        let abi = bench_lir::lower::entry_abi(&ir, fid).expect("abi");
        let res = (abi.args_size.next_multiple_of(16), abi.result_size);
        let counts = if name == "shown" {
            ir_run(&c, &ir, "main", Vec::new(), B).counts
        } else {
            tree(&c, "main", Vec::new(), B).counts
        };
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
                case.blobs.extend(blob.clone());
                case
            })
            .collect();
        parity(&lir, &cases, &["-O0"], true);
        run += 1;
    }
    println!("{run} programs agree");
    assert!(run >= at_least, "{run}");
}
