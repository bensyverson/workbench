//! The IR interpreter against bench-eval over every program the lowering lowers: the `rt!`
//! programs of bench-eval's own tests, then the three ports and the trial legs (every function
//! that takes arguments a test can invent). The value, the failure or trap (kind, file, span,
//! function) and the counts must be the same, also when a budget is cut to one short of what the
//! run used.

use crate::run_common;

use bench_check::{Checked, FileId, TyKind};
use bench_ir::interp::Interp;
use bench_rt::{Budget, Engine, Val};
use run_common::*;
use std::path::Path;

#[test]
fn the_corpus_is_read() {
    let n = corpus().len();
    assert!(n >= 200, "{n}");
}

#[test]
fn every_program_of_bench_evals_tests_runs_as_bench_eval_runs_it() {
    let (mut compared, mut unchecked) = (0, 0);
    let (mut bad, mut unlowered) = (Vec::new(), Vec::new());
    for Case { name, src, budget } in corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            unchecked += 1;
            continue;
        }
        let p = match bench_ir::lower(&c, &["main"]) {
            Ok(p) => p,
            Err(e) => {
                unlowered.push(format!("{name}: {e}"));
                continue;
            }
        };
        let (a, b) = (
            tree(&c, "main", Vec::new(), budget),
            ir(&c, &p, "main", Vec::new(), budget),
        );
        if agree(&a, &b) {
            compared += 1;
        } else {
            bad.push(format!("{name}\n  tree {}\n  ir   {}", account(&a), account(&b)));
        }
    }
    println!("compared {compared}, no main or not checked {unchecked}");
    println!("not lowered {}:\n{}", unlowered.len(), unlowered.join("\n"));
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    // Only stage 2 forms (number ranges, name kinds) are left unlowered.
    assert!(
        unlowered.iter().all(|u| u.contains("Bench stage 2")),
        "{}",
        unlowered.join("\n")
    );
    assert!(compared >= 260, "{compared}");
}

fn has_main(c: &Checked) -> bool {
    c.file(FileId(0))
        .parsed
        .file
        .decls
        .iter()
        .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"))
}

#[test]
fn a_budget_one_short_traps_where_bench_eval_traps() {
    let mut bad = Vec::new();
    let mut trapped = 0;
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
            let (a, r) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
            if account(&a).starts_with("trap") {
                trapped += 1;
            }
            if !agree(&a, &r) {
                bad.push(format!(
                    "{name} cut {i}\n  tree {}\n  ir   {}",
                    account(&a),
                    account(&r)
                ));
            }
        }
    }
    println!("trapped {trapped}");
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(trapped >= 100, "{trapped}");
}

// ---- the ports and the trial legs ----

/// A value for a parameter of this type, when a test can invent one.
fn invent(c: &Checked, t: bench_check::TyId) -> Option<Val> {
    Some(match c.types.kind(t) {
        TyKind::Int(_) => Val::Int(3),
        TyKind::Float(_) => Val::F64(1.5),
        TyKind::Bool => Val::Bool(true),
        TyKind::String => Val::str("ab"),
        TyKind::Char => Val::Char('a'),
        TyKind::List { .. } => Val::list(Vec::new()),
        TyKind::Optional(_) => Val::None,
        _ => return None,
    })
}

fn files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("e").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "bench") {
            out.push(p);
        }
    }
}

fn check_file(path: &Path) -> Checked {
    let dir = path.parent().expect("dir");
    let mut m = bench_check::MemorySources::new();
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("e").path())
        .collect();
    names.sort();
    for e in names {
        if e.extension().is_some_and(|x| x == "bench") {
            m = m.with_file(
                e.file_name().and_then(|n| n.to_str()).expect("name"),
                &std::fs::read_to_string(&e).expect("read"),
            );
        }
    }
    let name = path.file_name().and_then(|n| n.to_str()).expect("name");
    bench_check::check(name, &std::fs::read_to_string(path).expect("read"), &m)
}

#[test]
fn the_ports_and_the_trial_legs_run_as_bench_eval_runs_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = Vec::new();
    files(&root.join("../bench-eval/tests/ports"), &mut all);
    files(&root.join("../../scripts/bench-lang-trial/legs"), &mut all);
    let budget = Budget {
        steps: 300_000,
        depth: 372,
        cells: 300_000,
    };
    let (mut ran, mut bad) = (0, Vec::new());
    for path in &all {
        let c = check_file(path);
        if !c.ok() {
            continue;
        }
        for d in &c.file(FileId(0)).parsed.file.decls {
            let bench_syntax::ast::Decl::Fn(fd) = d else { continue };
            if !fd.type_params.is_empty() {
                continue;
            }
            let name = fd.head.name.as_str();
            let Ok(p) = lowered(&c, name) else { continue };
            let Ok(prog) = bench_eval::Program::new(&c, budget) else {
                continue;
            };
            let Some(sig) = prog.signature(name) else { continue };
            let args: Option<Vec<Val>> = sig.params.iter().map(|(_, t)| invent(&c, *t)).collect();
            let Some(args) = args else { continue };
            let a = account(&tree(&c, name, args.clone(), budget));
            let b = account(&ir(&c, &p, name, args, budget));
            ran += 1;
            if a != b {
                bad.push(format!("{}::{name}\n  tree {a}\n  ir   {b}", path.display()));
            }
        }
    }
    println!("ran {ran}");
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(ran >= 40, "{ran}");
}

#[test]
fn a_second_run_on_one_interpreter_starts_clean() {
    let c = checked("fn main() -> int { var t = 0\nfor i in 0 ..< 5 { t += i }\nreturn t }");
    let p = lowered(&c, "main").expect("lowers");
    let mut it = Interp::new(&p).expect("builds");
    let a = account(&it.execute("main", Vec::new(), Budget::default()));
    let b = account(&it.execute("main", Vec::new(), Budget::default()));
    assert_eq!(a, b);
    assert!(a.starts_with("value 10"), "{a}");
}
