//! The random-program sweep: programs from the seeded generator (`tests/progen/`) through both
//! engines, under a sweep budget and with each budget cut to one short of what the run used. Every
//! program must check and lower (a failure is the generator's bug, or lowering's) and the engines
//! must agree exactly: the value to the bit, the failure, the trap (kind, file, span, function) and
//! the step, depth and cell counts. A short sweep is in the fast suite, the long one is prerelease.

use crate::progen;
use crate::run_common;

use bench_rt::{Budget, Execution, RunError, TrapKind};
use run_common::*;
use std::collections::BTreeMap;
use wb_sweep::Sweep;

/// The default depth, so `deep(400)` runs out of it; steps and cells small enough that a loop of
/// 100,000 passes or a list grown in one runs out quickly.
const SWEEP: Budget = Budget {
    steps: 20_000,
    depth: 372,
    cells: 20_000,
};

/// How each run ended, by kind, over a sweep.
#[derive(Default, Debug)]
struct Tally {
    /// Every run.
    ends: BTreeMap<String, usize>,
    /// The runs under the sweep budget, before any cut.
    first: BTreeMap<String, usize>,
}

impl Tally {
    fn add(&mut self, e: &Execution, first: bool) {
        let k = match &e.result {
            Ok(bench_rt::Outcome::Value(_)) => "value".to_string(),
            Ok(bench_rt::Outcome::Failed(_)) => "failed".to_string(),
            Err(RunError::Trap(t)) => t.kind.code().to_string(),
            Err(_) => "error".to_string(),
        };
        if first {
            *self.first.entry(k.clone()).or_default() += 1;
        }
        *self.ends.entry(k).or_default() += 1;
    }
    fn of(&self, k: TrapKind) -> usize {
        self.ends.get(k.code()).copied().unwrap_or(0)
    }
}

/// Runs seeds `from..to`; every difference, with its seed and program, fails.
fn sweep(from: u64, to: u64) -> Tally {
    sweep_seeds((from..to).collect())
}

/// Runs each of `seeds`.
fn sweep_seeds(seeds: Vec<u64>) -> Tally {
    let mut tally = Tally::default();
    let mut bad = Vec::new();
    for seed in seeds {
        let src = progen::program(seed, progen::SIZE);
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        assert!(c.ok(), "seed {seed} does not check: {:?}\n{full}", c.diagnostics);
        let p = match lowered(&c, "main") {
            Ok(p) => p,
            Err(e) => panic!("seed {seed} does not lower: {e}\n{full}"),
        };
        let mut run = |b: Budget, what: &str| -> Execution {
            let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
            tally.add(&t, what == "sweep budget");
            if !agree(&t, &i) {
                bad.push(format!(
                    "seed {seed} ({what})\n  tree {}\n  ir   {}\n{full}",
                    account(&t),
                    account(&i)
                ));
            }
            t
        };
        let n = run(SWEEP, "sweep budget").counts;
        if n.steps > 0 {
            run(
                Budget {
                    steps: n.steps - 1,
                    ..SWEEP
                },
                "steps cut",
            );
        }
        if n.depth > 0 {
            run(
                Budget {
                    depth: n.depth - 1,
                    ..SWEEP
                },
                "depth cut",
            );
        }
        if n.cells > 0 {
            run(
                Budget {
                    cells: n.cells - 1,
                    ..SWEEP
                },
                "cells cut",
            );
        }
    }
    println!(
        "first runs {:?}
all runs {:?}",
        tally.first, tally.ends
    );
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n\n"));
    tally
}

#[test]
fn the_generator_is_deterministic() {
    assert_eq!(progen::program(7, progen::SIZE), progen::program(7, progen::SIZE));
    assert_ne!(progen::program(7, progen::SIZE), progen::program(8, progen::SIZE));
}

#[test]
fn a_short_sweep_agrees() {
    let t = sweep(0, 200);
    // Each budget runs out somewhere, and some runs end with a value.
    for k in [TrapKind::Steps, TrapKind::Depth, TrapKind::Cells] {
        assert!(t.of(k) > 0, "{k:?}: {:?}", t.ends);
    }
    assert!(t.ends.get("value").copied().unwrap_or(0) > 0, "{:?}", t.ends);
}

#[test]
#[ignore = "prerelease"]
fn a_long_sweep_agrees() {
    // Seeds 1000..6000 in full; else both ends and 300 seeded ones (a seed is a program).
    let draw = Sweep::new();
    let t = sweep_seeds(
        draw.ints(1_000, 5_999, &[], 298)
            .into_iter()
            .map(|s| s as u64)
            .collect(),
    );
    for k in [TrapKind::Steps, TrapKind::Depth, TrapKind::Cells] {
        assert!(t.of(k) > 0, "{k:?}: {:?}", t.ends);
    }
}
