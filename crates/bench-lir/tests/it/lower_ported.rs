//! The ported primitives (the porting list in `crates/bench-lir/README.md`): every program of
//! `ported_cases` on bench-eval, the IR interpreter and the LIR engine, at the default budget and
//! with each of steps, depth and cells cut one short.

use crate::lir_common;
use crate::run_common;

use bench_rt::Budget;
use lir_common::*;
use run_common::*;

#[path = "../ported_cases/mod.rs"]
mod ported_cases;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

#[test]
fn every_ported_primitive_agrees_with_bench_eval() {
    let (mut seen, mut bad) = (std::collections::BTreeSet::new(), Vec::new());
    for (name, src) in ported_cases::cases() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() {
            bad.push(format!(
                "{src}: {:?}",
                c.diagnostics.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()
            ));
            continue;
        }
        let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
        let t = tree(&c, "main", Vec::new(), B);
        let i = ir(&c, &p, "main", Vec::new(), B);
        assert!(agree(&t, &i), "{src}\n  tree {}\n  ir   {}", account(&t), account(&i));
        same_program(&src, B);
        seen.extend(name.split('/'));
    }
    assert!(bad.is_empty(), "{} fail:\n{}", bad.len(), bad.join("\n"));
    for n in ported_cases::PORTED {
        assert!(seen.contains(n), "no case for {n}");
    }
}

#[test]
fn the_blob_reads_agree_with_bench_eval() {
    for (src, _) in ported_cases::blob_cases() {
        same_program(&src, B);
    }
}

/// `show` of a structure on the LIR as on the IR interpreter, at the default budget and with
/// each budget cut one short.
#[test]
fn show_of_a_structure_is_the_interpreters() {
    let mut bad = Vec::new();
    for src in ported_cases::shown_cases() {
        let c = checked(&src);
        let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
        let full = ir(&c, &p, "main", Vec::new(), B);
        let n = full.counts;
        for budget in [
            B,
            Budget {
                steps: n.steps.saturating_sub(1),
                ..B
            },
            Budget {
                depth: n.depth.saturating_sub(1),
                ..B
            },
            Budget {
                cells: n.cells.saturating_sub(1),
                ..B
            },
        ] {
            let want = ir(&c, &p, "main", Vec::new(), budget);
            let got = lir_run(&c, &p, "main", Vec::new(), budget).unwrap_or_else(|e| panic!("{src}: {e}"));
            if !agree_n(&want, &got) {
                bad.push(format!("{src}\n  ir  {}\n  lir {}", account_n(&want), account_n(&got)));
                break;
            }
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

/// `repeat` past 2^32 code points traps `cells` having counted the whole `count * k`, as
/// bench-rt's does.
#[test]
fn repeat_past_u32_counts_the_whole_product() {
    let got = same_program(
        "fn main() -> String { return \"ab c\".repeat(2147483647) }",
        Budget { cells: 1_000, ..B },
    );
    assert!(got.contains("trap cells") && got.contains("8589934588"), "{got}");
}
