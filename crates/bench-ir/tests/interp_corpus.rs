//! The IR interpreter against bench-eval over every program the lowering lowers: the `rt!`
//! programs of bench-eval's own tests, then the three ports and the trial legs (every function
//! that takes arguments a test can invent). The value, the failure or trap (kind, file, span,
//! function) and the counts must be the same, also when a budget is cut to one short of what the
//! run used.

mod run_common;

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
fn every_lowered_rt_program_runs_as_bench_eval_runs_it() {
    let (mut compared, mut skipped, mut widened_n) = (0, 0, 0);
    let mut bad = Vec::new();
    for (name, src) in corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            skipped += 1;
            continue;
        }
        match both(&src, "main", Budget::default()) {
            Some((a, b)) => match agree(&full, &a, &b) {
                Some(widened) => {
                    compared += 1;
                    widened_n += usize::from(widened);
                }
                None => bad.push(format!("{name}\n  tree {}\n  ir   {}", account(&a), account(&b))),
            },
            None => skipped += 1,
        }
    }
    println!("compared {compared}, not lowered {skipped}, place span widened {widened_n}");
    assert!(widened_n <= 3, "{widened_n}");
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(compared >= 180, "{compared}");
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
    let mut widened_cut = 0;
    for (name, src) in corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(p) = lowered(&c, "main") else { continue };
        let first = tree(&c, "main", Vec::new(), Budget::default());
        let n = first.counts;
        let cuts = [
            Budget {
                steps: n.steps.saturating_sub(1),
                ..Budget::default()
            },
            Budget {
                depth: n.depth.saturating_sub(1),
                ..Budget::default()
            },
            Budget {
                cells: n.cells.saturating_sub(1),
                ..Budget::default()
            },
        ];
        for (i, b) in cuts.into_iter().enumerate() {
            let want = (n.steps, n.depth, n.cells);
            let skip = [want.0 == 0, want.1 == 0, want.2 == 0][i];
            if skip {
                continue;
            }
            let (a, r) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
            if account(&a).starts_with("trap") {
                trapped += 1;
            }
            let widened = agree(&full, &a, &r);
            widened_cut += usize::from(widened == Some(true));
            if widened == Some(true) {
                println!("WIDENED {name} cut {i}");
            }
            if widened.is_none() {
                bad.push(format!(
                    "{name} cut {i}\n  tree {}\n  ir   {}",
                    account(&a),
                    account(&r)
                ));
            }
        }
    }
    println!("trapped {trapped}, place span widened {widened_cut}");
    // Cells traps of a store whose place has no span of its own (parity leaf 2Dcv8Q).
    assert!(widened_cut <= 5, "{widened_cut}");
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
