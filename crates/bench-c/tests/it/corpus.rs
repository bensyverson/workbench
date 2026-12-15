//! bench-ir's corpus (the programs of bench-eval's tests) through the lowering and the emitter. A program
//! the lowering compiles emits C that compiles under `-std=c11 -Wall
//! -Wextra -Werror`, and (a sample by default, all in the prerelease sweep) runs as the interpreter runs it.

use crate::cc::{self, Cc};
use crate::harness::{Case, interpret, parity, parity_stripped, strip_options, stripped_runs, unbounded_stripped};
use crate::run_common::{self, Case as Program, corpus, lowered};
use bench_c::{Options, emit};
use bench_check::FileId;
use bench_lir::lir;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use wb_sweep::Sweep;

struct Compiled {
    name: String,
    lir: lir::Program,
    res: (u32, u32),
    budget: bench_rt::Budget,
}

fn has_main(c: &bench_check::Checked) -> bool {
    c.file(FileId(0))
        .parsed
        .file
        .decls
        .iter()
        .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"))
}

/// The corpus programs with a `main` that lower to LIR and verify, and how many do not lower.
fn lowered_corpus() -> (Vec<Compiled>, usize) {
    let (mut out, mut not_lowered) = (Vec::new(), 0);
    for Program { name, src, budget } in corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(ir) = lowered(&c, "main") else { continue };
        let Ok(lir) = bench_lir::lower::lower(&ir, &["main"]) else {
            not_lowered += 1;
            continue;
        };
        assert!(
            bench_lir::verify::verify(&lir).is_empty(),
            "{name}: the LIR does not verify"
        );
        let fid = ir.entries.iter().find(|(n, _)| n == "main").unwrap().1;
        let abi = bench_lir::lower::entry_abi(&ir, fid).unwrap();
        let res_off = abi.args_size.next_multiple_of(16);
        match emit(&lir, &Options::default()) {
            Ok(_) => {}
            Err(e) => panic!("{name}: {e}"),
        }
        // Every program that emits at Keep also emits stripped.
        if let Err(e) = emit(&lir, &strip_options()) {
            panic!("{name}: the stripped build: {e}");
        }
        out.push(Compiled {
            name,
            lir,
            res: (res_off, abi.result_size),
            budget,
        });
    }
    (out, not_lowered)
}

/// Runs `job` over every item on as many threads as the machine has.
fn parallel<T: Sync>(items: &[T], job: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(i) else { break };
                    job(item);
                }
            });
        }
    });
}

fn syntax_check(cc: &Cc, p: &Compiled, extra: &[&str], opts: &Options<'_>) -> Result<(), String> {
    let em = emit(&p.lir, opts).map_err(|e| e.to_string())?;
    let dir = cc::scratch("corpus");
    let src = dir.join("unit.c");
    std::fs::write(&src, &em.c).unwrap();
    let mut flags = vec!["-fsyntax-only"];
    flags.extend_from_slice(extra);
    let r = cc::compile(cc, &[&src], &dir.join("unit"), &flags);
    let _ = std::fs::remove_dir_all(dir);
    r
}

/// Every program once, and one in eight with `-DBOUNDS` too: that flag changes only the runtime's
/// memory and division macros, which every unit holds alike. Each program goes through as a kept and
/// as a stripped build: the stripped one leaves the steps and cells accounting out.
#[test]
fn every_corpus_program_that_lowers_emits_c_that_compiles_without_a_warning() {
    compile_corpus(8);
}

#[test]
#[ignore = "prerelease"]
fn every_corpus_program_that_lowers_emits_c_that_compiles_without_a_warning_with_bounds() {
    compile_corpus(1);
}

/// Parses and checks every program's C, and every `bounds_stride`th one's again under `-DBOUNDS`.
fn compile_corpus(bounds_stride: usize) {
    let (progs, not_lowered) = lowered_corpus();
    println!("{} emit, {not_lowered} not lowered", progs.len());
    assert!(progs.len() >= 255, "only {} corpus programs emit C", progs.len());
    cc::gcc_missing_note();
    let ccs = cc::compilers();
    assert!(!ccs.is_empty(), "no C compiler on PATH");
    let failures = Mutex::new(Vec::new());
    for c in &ccs {
        let numbered: Vec<(usize, &Compiled)> = progs.iter().enumerate().collect();
        parallel(&numbered, |&(i, p)| {
            // the Options are made here: `Options` holds a `&dyn Fn`, which is not `Sync`
            let keep = Options::default();
            let strip = strip_options();
            let bounds = (i % bounds_stride == 0).then_some(&["-DBOUNDS"][..]);
            for extra in std::iter::once(&["-O1"][..]).chain(bounds) {
                for (tag, opts) in [("keep", &keep), ("strip", &strip)] {
                    if let Err(e) = syntax_check(c, p, extra, opts) {
                        failures
                            .lock()
                            .unwrap()
                            .push(format!("{} {} {tag} {extra:?}: {e}", c.name, p.name));
                    }
                }
            }
        });
    }
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} fail:\n{}",
        failures.len(),
        failures[..failures.len().min(3)].join("\n")
    );
}

fn entry_case(p: &Compiled) -> Case {
    let mut case = Case::new("entry$main", &[], p.budget);
    case.entry = Some(p.res);
    case
}

/// Every `stride`th program: the interpreter and C agree on value, trap, counts and memory.
fn run_parity(stride: usize, flags: &[&str], exact: bool) {
    run_parity_of(|len| (0..len).step_by(stride).collect(), flags, exact);
}

/// The programs `pick` names of the corpus's `len`: the interpreter and C agree on value, trap, counts and memory.
fn run_parity_of(pick: impl Fn(usize) -> Vec<usize>, flags: &[&str], exact: bool) {
    let (progs, _) = lowered_corpus();
    let picked: Vec<&Compiled> = pick(progs.len()).into_iter().map(|i| &progs[i]).collect();
    let failures = Mutex::new(Vec::new());
    parallel(&picked, |p| {
        let r = std::panic::catch_unwind(|| parity(&p.lir, &[entry_case(p)], flags, exact));
        if let Err(e) = r {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            failures.lock().unwrap().push(format!("{}: {msg}", p.name));
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
    println!("{} programs agree under {flags:?}", picked.len());
}

#[test]
fn a_sample_of_the_corpus_runs_in_c_as_the_interpreter_runs_it() {
    run_parity(12, &["-O0"], true);
}

#[test]
#[ignore = "prerelease"]
fn every_corpus_program_that_lowers_runs_in_c_as_the_interpreter_runs_it() {
    // The whole corpus under each flag set in full; else the first and last program and a seeded fifth of the rest,
    // drawn anew for each flag set.
    let sweep = Sweep::new();
    for (salt, flags, exact) in [
        (1, &["-O0"][..], true),
        (2, &["-O1"], false),
        (3, &["-O0", "-DBOUNDS"], true),
    ] {
        let pick = |len: usize| {
            let sample = len / 5;
            sweep
                .ints_salted(salt, 0, len as i64 - 1, &[], sample)
                .into_iter()
                .map(|i| i as usize)
                .collect()
        };
        run_parity_of(pick, flags, exact);
    }
}

/// The corpus programs whose kept run ends in a steps or depth trap, so a stripped build is not run
/// (see [`run_stripped_parity`]): three step traps (`budget::L26` is an infinite loop) and four
/// runaway recursions.
const BUDGET_TRAPPED: &[&str] = &[
    "budget::L26",
    "budget::L45",
    "budget::L54",
    "budget::L77",
    "files::L46",
    "engine::L85",
    "rev48_probes::L148",
    "stack_reuse::L87",
];

/// Every `stride`th program as a stripped build: where the kept run stayed in budget, it ends the
/// same way in the stripped build, with the same value, trap record, peak depth, live blocks and the
/// same state hash (the memory hash with the budget counters left out).
///
/// **The rule: a program whose kept run ends in a steps or depth trap is not run stripped.**
/// Removing the budget removes what stopped it: a loop never ends, and a recursion runs to the frame
/// ceiling (the one limit a stripped build keeps), which needs a host stack the plain test process
/// does not give (`stripped_runaway_recursion_traps_depth_on_a_big_stack` runs those on one). A cells
/// trap is not skipped: the allocator's limit still stops it. Those programs are named in [`BUDGET_TRAPPED`] and the test asserts
/// the skipped set is exactly that list, so a new program cannot drop out of the check unseen.
fn run_stripped_parity(stride: usize) {
    let (progs, _) = lowered_corpus();
    let mut skipped = Vec::new();
    let mut picked: Vec<&Compiled> = Vec::new();
    for p in progs.iter().step_by(stride) {
        let o = interpret(&p.lir, &entry_case(p));
        if !unbounded_stripped(&o) {
            picked.push(p);
        } else {
            skipped.push(p.name.clone());
        }
    }
    let unknown: Vec<&String> = skipped
        .iter()
        .filter(|n| !BUDGET_TRAPPED.contains(&n.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "{unknown:?} end in a budget trap and are not in BUDGET_TRAPPED (add one only after reading why its kept run traps)"
    );
    if stride == 1 {
        assert_eq!(
            skipped.len(),
            BUDGET_TRAPPED.len(),
            "a program of BUDGET_TRAPPED no longer traps a budget"
        );
    }
    let failures = Mutex::new(Vec::new());
    parallel(&picked, |p| {
        let r = std::panic::catch_unwind(|| parity_stripped(&p.lir, &[entry_case(p)], &["-O0"]));
        if let Err(e) = r {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            failures.lock().unwrap().push(format!("{}: {msg}", p.name));
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
    println!("{} programs agree stripped under [\"-O0\"]", picked.len());
}

/// The five runaway recursions of [`BUDGET_TRAPPED`], stripped on a stack that holds the frame
/// ceiling: they end in a `depth` trap (the ceiling, as design decision D4 keeps it), not a crash.
#[test]
fn stripped_runaway_recursion_traps_depth_on_a_big_stack() {
    let depth = bench_lir::run_block::trap_code(bench_rt::TrapKind::Depth);
    let (progs, _) = lowered_corpus();
    let mut n = 0;
    for p in progs.iter().filter(|p| BUDGET_TRAPPED.contains(&p.name.as_str())) {
        let kept = interpret(&p.lir, &entry_case(p));
        if kept.trap.map(|t| t.0) != Some(depth) {
            continue;
        }
        let mut case = entry_case(p);
        case.stack = Some(bench_rt::NATIVE_STACK_CAP);
        for (name, gots) in stripped_runs(&p.lir, &[case], &["-O0"]) {
            assert_eq!(gots[0].trap.map(|t| t.0), Some(depth), "{}: {name}", p.name);
        }
        n += 1;
    }
    assert_eq!(n, 5, "the five runaway recursions");
}

#[test]
fn a_sample_of_the_corpus_runs_stripped_and_agrees_with_the_kept_run() {
    run_stripped_parity(12);
}

#[test]
#[ignore = "prerelease"]
fn every_corpus_program_runs_stripped_and_agrees_with_the_kept_run() {
    run_stripped_parity(1);
}

#[test]
fn the_corpus_module_sees_run_common() {
    // the shared harness is the one bench-lir's own tests use
    assert!(!run_common::corpus().is_empty());
}

const SANITIZE: &[&str] = &[
    "-O1",
    "-fsanitize=undefined,float-cast-overflow,address",
    "-fno-sanitize-recover=all",
];

#[test]
fn a_sample_of_the_corpus_is_free_of_undefined_behavior_under_clangs_sanitizers() {
    run_parity(12, SANITIZE, false);
}

/// One program in four.
#[test]
#[ignore = "prerelease"]
fn a_wider_sample_of_the_corpus_is_free_of_undefined_behavior_under_clangs_sanitizers() {
    run_parity(4, SANITIZE, false);
}

#[test]
fn the_corpus_programs_that_emit_end_in_a_value_a_failure_or_a_trap_never_in_an_internal_error() {
    let (progs, _) = lowered_corpus();
    let mut ends = std::collections::BTreeMap::new();
    for p in &progs {
        let o = crate::harness::interpret(&p.lir, &entry_case(p));
        *ends.entry(format!("{:?}", o.end)).or_insert(0) += 1;
        assert_ne!(
            o.end,
            crate::harness::End::Internal,
            "{}: the interpreter's internal error",
            p.name
        );
    }
    println!("how the corpus ends: {ends:?}");
}

/// The budgets at the edge: exactly what a run used, and one less of each, where an off-by-one in the
/// step, cell or depth count would show as a different trap or none.
#[test]
fn budgets_at_the_exact_edge_trap_in_c_as_in_the_interpreter() {
    budgets_at_the_edge(12);
}

/// One program in three.
#[test]
#[ignore = "prerelease"]
fn budgets_at_the_exact_edge_of_a_wider_sample_trap_in_c_as_in_the_interpreter() {
    budgets_at_the_edge(3);
}

fn budgets_at_the_edge(stride: usize) {
    let (progs, _) = lowered_corpus();
    let picked: Vec<&Compiled> = progs.iter().step_by(stride).collect();
    let failures = Mutex::new(Vec::new());
    parallel(&picked, |p| {
        let used = crate::harness::interpret(&p.lir, &entry_case(p)).counts;
        let mut cases = Vec::new();
        let b = p.budget;
        for (steps, cells, depth) in [
            (used.0, b.cells, b.depth),
            (used.0.saturating_sub(1), b.cells, b.depth),
            (b.steps, used.1, b.depth),
            (b.steps, used.1.saturating_sub(1), b.depth),
            (b.steps, b.cells, used.2.max(1)),
            (b.steps, b.cells, used.2.saturating_sub(1)),
            (used.0 / 2, used.1 / 2, used.2 / 2),
        ] {
            let mut case = entry_case(p);
            case.budget = bench_rt::Budget { steps, cells, depth };
            cases.push(case);
        }
        let r = std::panic::catch_unwind(|| parity(&p.lir, &cases, &["-O0"], true));
        if let Err(e) = r {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            failures.lock().unwrap().push(format!("{}: {msg}", p.name));
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
