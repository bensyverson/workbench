//! The LIR engine against bench-eval over every corpus and `rt!` program of bench-ir's
//! `interp_corpus` that it compiles (its heap-free forms): the value (debug form), the failure or
//! trap (kind, file, span, function) and the step, depth and cell counts, under the default
//! budget and with each budget cut one short. Programs it does not compile are counted by form.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_check::FileId;
use bench_rt::Budget;
use lir_common::*;
use run_common::*;

fn has_main(c: &bench_check::Checked) -> bool {
    c.file(FileId(0))
        .parsed
        .file
        .decls
        .iter()
        .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"))
}

#[test]
fn every_corpus_program_the_lir_compiles_runs_as_bench_eval_runs_it() {
    let (mut compiled, mut skipped, mut bad) = (0, 0, Vec::new());
    let mut refused = Refused::default();
    for Case { name, src, budget } in corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(p) = bench_ir::lower(&c, &["main"]) else {
            skipped += 1;
            continue;
        };
        let a = tree(&c, "main", Vec::new(), budget);
        match lir_run(&c, &p, "main", Vec::new(), budget) {
            Ok(b) if agree_n(&a, &b) => compiled += 1,
            Ok(b) => bad.push(format!("{name}\n  tree {}\n  lir  {}", account_n(&a), account_n(&b))),
            Err(n) => refused.add(&n),
        }
    }
    println!(
        "compiled {compiled}, not lowered to IR {skipped}\nrefused by form:\n{}",
        refused.show()
    );
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(
        compiled >= 255,
        "{compiled} (169 before the primitive bridge, 220 with it, 255 with maps, sets and Bytes)"
    );
}

#[test]
fn a_budget_one_short_traps_where_bench_eval_traps() {
    let (mut bad, mut compiled, mut trapped, mut init_traps) = (Vec::new(), 0, 0, 0);
    for Case { name, src, budget } in corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(p) = lowered(&c, "main") else { continue };
        let n = tree(&c, "main", Vec::new(), budget).counts;
        let cuts = [
            (
                n.steps,
                Budget {
                    steps: n.steps.saturating_sub(1),
                    ..budget
                },
            ),
            (
                u64::from(n.depth),
                Budget {
                    depth: n.depth.saturating_sub(1),
                    ..budget
                },
            ),
            (
                n.cells,
                Budget {
                    cells: n.cells.saturating_sub(1),
                    ..budget
                },
            ),
        ];
        for (i, (used, b)) in cuts.into_iter().enumerate() {
            if used == 0 {
                continue;
            }
            let Ok(r) = lir_run(&c, &p, "main", Vec::new(), b) else {
                continue;
            };
            let a = tree(&c, "main", Vec::new(), b);
            // A budget below what a constant's initializer costs traps in bench-eval's initializer,
            // before `main` counts anything; compiled code takes the constants as values and does
            // not run initializers (bench-lir README, "Decisions"), so such a run has no twin.
            if account(&a).starts_with("trap") && a.counts == bench_rt::Counts::default() {
                init_traps += 1;
                continue;
            }
            compiled += 1;
            if account(&a).starts_with("trap") {
                trapped += 1;
            }
            if !agree_n(&a, &r) {
                bad.push(format!(
                    "{name} cut {i}\n  tree {}\n  lir  {}",
                    account_n(&a),
                    account_n(&r)
                ));
            }
        }
    }
    println!(
        "cut runs compiled {compiled}, trapped {trapped}, skipped for a trap in a constant's initializer {init_traps}"
    );
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(trapped >= 10, "{trapped}");
}
