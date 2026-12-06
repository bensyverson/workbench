//! bench-ir's seeded random programs (`tests/progen/`, included by path) on the LIR engine where
//! they compile, against bench-eval: the value, the trap (kind, file, span, function) and the
//! counts, under the sweep budget and with each budget cut one short. Every program holds a map, set or
//! `Bytes`; the count that compiled and the forms that did not are printed.

mod lir_common;
#[path = "../../bench-ir/tests/progen/mod.rs"]
mod progen;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_rt::Budget;
use lir_common::*;
use run_common::*;

const SWEEP: Budget = Budget {
    steps: 20_000,
    depth: 372,
    cells: 20_000,
};

/// Runs seeds `from..to`; returns (compiled, total, refused by form).
fn sweep(from: u64, to: u64) -> (usize, usize, Refused) {
    let (mut bad, mut compiled, mut refused) = (Vec::new(), 0, Refused::default());
    for seed in from..to {
        let src = progen::program(seed, progen::SIZE);
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        assert!(c.ok(), "seed {seed} does not check");
        let p = lowered(&c, "main").unwrap_or_else(|e| panic!("seed {seed} does not lower: {e}"));
        let t0 = tree(&c, "main", Vec::new(), SWEEP);
        let n = t0.counts;
        let cuts = [
            SWEEP,
            Budget {
                steps: n.steps.saturating_sub(1),
                ..SWEEP
            },
            Budget {
                depth: n.depth.saturating_sub(1),
                ..SWEEP
            },
            Budget {
                cells: n.cells.saturating_sub(1),
                ..SWEEP
            },
        ];
        for (i, b) in cuts.into_iter().enumerate() {
            match lir_run(&c, &p, "main", Vec::new(), b) {
                Ok(r) => {
                    if i == 0 {
                        compiled += 1;
                    }
                    let t = tree(&c, "main", Vec::new(), b);
                    if !agree_n(&t, &r) {
                        bad.push(format!(
                            "seed {seed} cut {i}\n  tree {}\n  lir  {}\n{full}",
                            account_n(&t),
                            account_n(&r)
                        ));
                    }
                }
                Err(e) => {
                    if i == 0 {
                        refused.add(&e);
                    }
                    break;
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n\n"));
    (compiled, (to - from) as usize, refused)
}

#[test]
fn the_fast_seeds_agree_where_they_compile() {
    let (compiled, total, refused) = sweep(0, 200);
    println!("compiled {compiled} of {total}\nrefused by form:\n{}", refused.show());
    // Every program compiles and agrees (`sweep` fails on a difference at any budget).
    assert_eq!(compiled, total, "refused:\n{}", refused.show());
}

#[test]
#[ignore = "prerelease"]
fn a_long_sweep_agrees_where_it_compiles() {
    let (compiled, total, refused) = sweep(1_000, 6_000);
    println!("compiled {compiled} of {total}\nrefused by form:\n{}", refused.show());
    // A refusal is allowed (never an internal error, which `sweep` would not survive), but it is
    // listed in the README with its reason: none is expected.
    assert_eq!(compiled, total, "refused:\n{}", refused.show());
}
