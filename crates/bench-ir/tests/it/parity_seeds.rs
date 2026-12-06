//! The seeds the 5,000-seed sweep (`parity_gen`, prerelease) caught after session 51's last
//! changes, each run as the sweep runs it: under the sweep budget and with each budget cut to one
//! short of what the run used. The engines must agree exactly on all four runs. The sweep's seeds
//! stay here so a regression fails the fast suite.

use crate::progen;
use crate::run_common;

use bench_rt::Budget;
use run_common::*;

const SWEEP: Budget = Budget {
    steps: 20_000,
    depth: 372,
    cells: 20_000,
};

/// Runs `seed` under the sweep budget and each one-short cut; every difference is listed.
fn differences(seed: u64) -> Vec<String> {
    let src = progen::program(seed, progen::SIZE);
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "seed {seed} does not check: {:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("seed {seed} does not lower: {e}"));
    let n = tree(&c, "main", Vec::new(), SWEEP).counts;
    let mut budgets = vec![("sweep budget", SWEEP)];
    if n.steps > 0 {
        budgets.push((
            "steps cut",
            Budget {
                steps: n.steps - 1,
                ..SWEEP
            },
        ));
    }
    if n.depth > 0 {
        budgets.push((
            "depth cut",
            Budget {
                depth: n.depth - 1,
                ..SWEEP
            },
        ));
    }
    if n.cells > 0 {
        budgets.push((
            "cells cut",
            Budget {
                cells: n.cells - 1,
                ..SWEEP
            },
        ));
    }
    let mut bad = Vec::new();
    for (what, b) in budgets {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        if !agree(&t, &i) {
            bad.push(format!(
                "seed {seed} ({what})\n  tree {}\n  ir   {}",
                account(&t),
                account(&i)
            ));
        }
    }
    bad
}

macro_rules! seed {
    ($name:ident, $seed:expr) => {
        #[test]
        fn $name() {
            let bad = differences($seed);
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
    };
}

seed!(seed_1658, 1658);
seed!(seed_2897, 2897);
seed!(seed_3371, 3371);
seed!(seed_3577, 3577);
seed!(seed_3795, 3795);
seed!(seed_5707, 5707);

/// A vector's lanes beyond its size are not part of its value: `with` rebuilds from the `n`
/// components in both engines, so a hidden NaN or `-0.0` lane does not survive it in one only.
#[test]
fn with_on_a_vector_drops_the_hidden_lane() {
    let src = "fn main() -> vec3 {\n    return normalize(vec3(0.0, 0.0, 0.0)).with(y: 6.0)\n}\n";
    let (t, i) = both(src, "main", SWEEP).expect("lowers");
    assert!(agree(&t, &i), "{}\n{}", account(&t), account(&i));
}

/// `[lines.eval-order]`: a record made, or changed with `with`, runs its arguments as written,
/// not in declaration order; a budget cut to one short shows which ran first.
#[test]
fn record_arguments_run_as_written_not_as_declared() {
    for body in [
        "R(xs: [0, -1].sorted((x, y) => x > y), a: deep(2), k: 0)",
        "R(a: 1, xs: [], k: 0).with(xs: [0, -1].sorted((x, y) => x > y), a: deep(2))",
    ] {
        let src = format!(
            "record R {{ a: int, xs: [int], k: int = 3 }}\n\
             fn deep(n: int) -> int {{\n  if n <= 0 {{ return 0 }}\n  return deep(n - 1) + 1\n}}\n\
             fn main() -> R {{\n  return {body}\n}}\n"
        );
        let (t, i) = both(&src, "main", SWEEP).expect("lowers");
        assert!(agree(&t, &i), "{body}\n{}\n{}", account(&t), account(&i));
        let n = t.counts;
        for b in [
            Budget {
                steps: n.steps - 1,
                ..SWEEP
            },
            Budget {
                depth: n.depth - 1,
                ..SWEEP
            },
            Budget {
                cells: n.cells - 1,
                ..SWEEP
            },
        ] {
            let (t, i) = both(&src, "main", b).expect("lowers");
            assert!(agree(&t, &i), "{body}\n{}\n{}", account(&t), account(&i));
        }
    }
}
