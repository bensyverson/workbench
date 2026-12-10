//! The LIR engine against bench-eval over every corpus and `rt!` program of bench-ir's
//! `interp_corpus` that it compiles (its heap-free forms): the value (debug form), the failure or
//! trap (kind, file, span, function) and the step, depth and cell counts, under the default
//! budget and with each budget cut one short. Programs it does not compile are counted by form.

use crate::lir_common;
use crate::run_common;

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
    let prims: Vec<&String> = refused.0.keys().filter(|form| form.starts_with("prim ")).collect();
    assert!(prims.is_empty(), "primitives with no lowering: {prims:?}");
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(compiled >= 255, "{compiled} compiled");
}

/// Every `stride`th corpus program, from the first, runs once with each budget one short; returns `(compiled, trapped)`.
fn budgets_one_short_over_every_nth_corpus_program(stride: usize) -> (usize, usize) {
    let (mut bad, mut compiled, mut trapped) = (Vec::new(), 0, 0);
    for Case { name, src, budget } in corpus().into_iter().step_by(stride) {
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
    println!("cut runs compiled {compiled}, trapped {trapped}");
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    (compiled, trapped)
}

/// The fast suite's sample of the sweep below: one program in eight.
#[test]
fn a_sample_of_the_budgets_one_short_traps_where_bench_eval_traps() {
    let (compiled, trapped) = budgets_one_short_over_every_nth_corpus_program(8);
    assert!(compiled >= 20 && trapped >= 3, "{compiled} {trapped}");
}

#[test]
#[ignore = "prerelease"]
fn a_budget_one_short_traps_where_bench_eval_traps() {
    let (_, trapped) = budgets_one_short_over_every_nth_corpus_program(1);
    assert!(trapped >= 10, "{trapped}");
}
