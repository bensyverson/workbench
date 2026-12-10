//! The ported primitives (the porting list in `crates/bench-lir/README.md`): every program of
//! `ported_cases` on bench-eval, the IR interpreter and the LIR engine, at the default budget and
//! with each of steps, depth and cells cut one short, and none of the primitives named in `PORTED`
//! left on the bridge.

use crate::lir_common;
use crate::run_common;

use bench_lir::lower::LirEngine;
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
fn every_ported_primitive_agrees_with_bench_eval_and_is_not_bridged() {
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
        let e = LirEngine::new(&p, &["main"]).unwrap_or_else(|e| panic!("{src}: {e}"));
        for pr in &e.lir().prims {
            assert!(
                !ported_cases::PORTED.contains(&pr.name.as_str()),
                "{name} still bridges {}: {src}",
                pr.name
            );
        }
        seen.extend(name.split('/'));
    }
    assert!(bad.is_empty(), "{} do not check:\n{}", bad.len(), bad.join("\n"));
    for n in ported_cases::PORTED {
        assert!(seen.contains(n), "no case for {n}");
    }
}
