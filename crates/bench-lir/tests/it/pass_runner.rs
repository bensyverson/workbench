//! The pass runner (`bench_lir::pass`): a pass is a name and a function over a program, a pipeline
//! is a list, a checked run names the pass that fails its check; and the parity harness
//! (`lir_common::parity_passes`) holds the program after each pass to bench-eval. A gate is trusted
//! only once it has caught a wrong pass, so the wrong passes below (test-only) must be rejected,
//! each by name, and the real passes accepted.

use crate::{lir_common, run_common};

use bench_lir::lir::*;
use bench_lir::lower::{LirEngine, lower_with};
use bench_lir::pass::{self, Pass, PassFailed};
use bench_rt::Budget;
use lir_common::*;
use run_common::*;

fn mark(p: &mut Program, name: &str) {
    let b = FuncBuilder::new(name, &[], &[], false);
    p.add_func(b.finish());
}

const A: Pass = Pass {
    name: "mark-a",
    run: |p| mark(p, "a"),
};
const B: Pass = Pass {
    name: "mark-b",
    run: |p| mark(p, "b"),
};
const C: Pass = Pass {
    name: "mark-c",
    run: |p| mark(p, "c"),
};

fn names(p: &Program) -> Vec<&str> {
    p.funcs.iter().map(|f| f.name.as_str()).collect()
}

#[test]
fn a_pipeline_runs_its_passes_in_order() {
    let mut p = Program::default();
    pass::run(&mut p, &[B, A, C]);
    assert_eq!(names(&p), ["b", "a", "c"]);
}

#[test]
fn an_empty_pipeline_changes_nothing() {
    let mut p = Program::default();
    pass::run(&mut p, &[]);
    assert_eq!(p, Program::default());
}

#[test]
fn a_checked_run_checks_after_each_pass_and_names_the_one_that_fails() {
    let mut p = Program::default();
    let mut seen = Vec::new();
    let r = pass::run_checked(&mut p, &[A, B, C], |pass, prog| {
        seen.push((pass.name, prog.funcs.len()));
        if pass.name == "mark-b" {
            Err("b is wrong".to_string())
        } else {
            Ok(())
        }
    });
    assert_eq!(
        r,
        Err(PassFailed {
            pass: "mark-b",
            index: 1,
            error: "b is wrong".to_string()
        })
    );
    // The check saw the program as each pass left it, and the third pass never ran.
    assert_eq!(seen, [("mark-a", 1), ("mark-b", 2)]);
    assert_eq!(names(&p), ["a", "b"]);
}

#[test]
fn a_checked_run_that_passes_every_check_is_ok() {
    let mut p = Program::default();
    let r: Result<(), PassFailed<String>> = pass::run_checked(&mut p, &[A, B], |_, _| Ok(()));
    assert_eq!(r, Ok(()));
    assert_eq!(names(&p), ["a", "b"]);
}

#[test]
fn the_default_pipeline_hoists_loop_tests_then_inlines_the_counts_before_reusing_locals() {
    // unique-loops reads `Unique` statements whole, so it runs before inline-rc expands them.
    let d = pass::default_pipeline();
    let names: Vec<_> = d.iter().map(|p| p.name).collect();
    assert_eq!(names, ["unique-loops", "inline-rc", "reuse-locals"]);
    assert_eq!(d[0].name, pass::UNIQUE_LOOPS.name);
    assert_eq!(d[1].name, pass::INLINE_RC.name);
    assert_eq!(d[2].name, pass::REUSE_LOCALS.name);
}

#[test]
fn size_counts_functions_locals_statements_and_the_widest_frame() {
    let mut p = Program::default();
    let mut f = FuncBuilder::new("f", &[ScalarTy::I32], &[ScalarTy::I32], false);
    let t = f.let_(ScalarTy::I32, Op::Move(i32c(1)));
    f.if_(t, |b| b.emit(Stmt::Tick(SiteId(0))));
    f.emit(Stmt::Return(vec![t.into()]));
    p.add_func(f.finish());
    let mut g = FuncBuilder::new("g", &[], &[], false);
    g.let_(ScalarTy::I64, Op::Move(Operand::Const(Const::I64(0))));
    p.add_func(g.finish());
    let s = pass::size(&p);
    assert_eq!((s.funcs, s.locals, s.stmts, s.widest), (2, 3, 5, 2));
}

const SRC: &str = "fn down(n: int) -> int { if n == 0 { return 0 }\nreturn 1 + down(n - 1) }\n\
                   fn sub(a: int, b: int) -> int { return a - b }\n\
                   fn main() -> int { return down(7) + sub(20, 3) * sub(5, 9) }";

const B_: Budget = Budget {
    steps: 100_000,
    depth: 60,
    cells: 100_000,
};

/// Swaps the operands of every subtraction.
const SWAP_SUB: Pass = Pass {
    name: "swap-sub",
    run: |p| {
        for s in p.funcs.iter_mut().flat_map(|f| f.blocks.iter_mut().flatten()) {
            if let Stmt::Set {
                op: Op::Bin(BinKind::Sub, _, a, b),
                ..
            } = s
            {
                std::mem::swap(a, b);
            }
        }
    },
};

/// Forgets the depth: removes every `Enter` and `Leave`.
const FORGET_DEPTH: Pass = Pass {
    name: "forget-depth",
    run: |p| {
        for f in &mut p.funcs {
            for b in &mut f.blocks {
                b.retain(|s| !matches!(s, Stmt::Enter(_) | Stmt::Leave));
            }
        }
    },
};

/// Writes every later local of the first local's type into that first local, whoever still needs
/// the others: reuse with no liveness at all.
const ONE_SLOT: Pass = Pass {
    name: "one-slot",
    run: |p| {
        for f in &mut p.funcs {
            let params = f.params as usize;
            let ty = f.locals.get(params).copied();
            for s in f.blocks.iter_mut().flatten() {
                if let Stmt::Set { dst, .. } = s
                    && f.locals.get(dst.0 as usize) == ty.as_ref()
                    && dst.0 as usize > params
                {
                    *dst = LocalId(params as u32);
                }
            }
        }
    },
};

/// A pass that changes nothing observable (and nothing at all).
const NOTHING: Pass = Pass {
    name: "nothing",
    run: |_| {},
};

fn rejected(pipeline: &[Pass]) -> Option<(String, String)> {
    parity_passes(SRC, B_, pipeline).err().map(|f| (f.pass, f.detail))
}

#[test]
fn a_correct_pipeline_is_accepted_after_every_pass() {
    let r = parity_passes(SRC, B_, &[NOTHING, pass::REUSE_LOCALS, NOTHING]);
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn the_default_pipeline_is_accepted() {
    let r = parity_passes(SRC, B_, &pass::default_pipeline());
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn a_pass_that_swaps_subtraction_is_rejected_by_name() {
    let (pass, detail) = rejected(&[NOTHING, SWAP_SUB, NOTHING]).expect("the parity check must fail");
    assert_eq!(pass, "swap-sub");
    assert!(detail.contains("budget"), "{detail}");
}

#[test]
fn a_pass_that_forgets_the_depth_is_rejected_by_name() {
    let (pass, _) = rejected(&[pass::REUSE_LOCALS, FORGET_DEPTH]).expect("the parity check must fail");
    assert_eq!(pass, "forget-depth");
}

#[test]
fn a_pass_that_merges_live_locals_is_rejected_by_name() {
    let (pass, _) = rejected(&[pass::REUSE_LOCALS, ONE_SLOT]).expect("the parity check must fail");
    assert_eq!(pass, "one-slot");
}

#[test]
fn the_first_failing_pass_is_the_one_named() {
    let (pass, _) = rejected(&[NOTHING, FORGET_DEPTH, SWAP_SUB]).expect("the parity check must fail");
    assert_eq!(pass, "forget-depth");
}

/// Every `stride`th corpus program, from the first, runs the parity check after each default pass.
fn corpus_programs_are_accepted_after_each_default_pass(stride: usize) -> (usize, usize) {
    let (mut held, mut skipped) = (0, 0);
    for Case { name, src, budget } in corpus().into_iter().step_by(stride) {
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        let has_main = c.ok()
            && c.file(bench_check::FileId(0))
                .parsed
                .file
                .decls
                .iter()
                .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"));
        let compiles = has_main
            && bench_ir::lower(&c, &["main"])
                .ok()
                .is_some_and(|p| lower_with(&p, &["main"], bench_lir::region::DATA_BASE, &[]).is_ok());
        if !compiles {
            skipped += 1;
            continue;
        }
        if let Err(f) = parity_passes(&src, budget, &pass::default_pipeline()) {
            panic!("{name}: after `{}`: {}", f.pass, f.detail);
        }
        held += 1;
    }
    println!("held {held}, skipped {skipped}");
    (held, skipped)
}

/// The fast suite's sample of the sweep below: one program in four.
#[test]
fn a_sample_of_the_corpus_is_accepted_after_each_default_pass() {
    let (held, _) = corpus_programs_are_accepted_after_each_default_pass(4);
    assert!(held >= 50, "{held}");
}

#[test]
#[ignore = "prerelease"]
fn every_corpus_program_the_lir_compiles_is_accepted_after_each_default_pass() {
    let (held, _) = corpus_programs_are_accepted_after_each_default_pass(1);
    assert!(held >= 255, "{held}");
}

#[test]
fn lowering_with_no_passes_has_more_locals_than_the_default() {
    let c = checked(SRC);
    let ir = lowered(&c, "main").unwrap();
    let raw = lower_with(&ir, &["main"], bench_lir::region::DATA_BASE, &[]).unwrap();
    let def = bench_lir::lower::lower(&ir, &["main"]).unwrap();
    assert!(pass::size(&raw).locals > pass::size(&def).locals);
    assert_eq!(
        def,
        lower_with(&ir, &["main"], bench_lir::region::DATA_BASE, &pass::default_pipeline()).unwrap()
    );
    // And the engine the product uses runs the default.
    let e = LirEngine::new(&ir, &["main"]).unwrap();
    assert_eq!(*e.lir(), def);
}

const RC_SRC: &str =
    "fn main() -> int { var m = [[1, 2], [3]]\nlet r = m[1]\nm[1].push(4)\nreturn r.count * 10 + m[1].count }";

const RC_B: Budget = Budget {
    steps: 100_000,
    depth: 60,
    cells: 100_000,
};

/// inline-rc, then removes its call of `rt_drop` at count 1: nothing frees a block whose last count
/// goes, so values stay right and only the live-block count shows it.
const NEVER_FREES: Pass = Pass {
    name: "never-frees",
    run: |p| {
        (pass::INLINE_RC.run)(p);
        let Some(drop) = p.runtime.as_ref().map(|r| r.drop) else {
            return;
        };
        for f in p.funcs.iter_mut().filter(|f| !f.name.starts_with("rt_")) {
            for b in &mut f.blocks {
                b.retain(|s| !matches!(s, Stmt::Call { callee: Callee::Func(c), .. } if *c == drop));
            }
        }
    },
};

#[test]
fn inline_rc_leaves_no_heap_statement_outside_the_runtime() {
    let c = checked(RC_SRC);
    let ir = lowered(&c, "main").unwrap();
    let mut p = lower_with(&ir, &["main"], bench_lir::region::DATA_BASE, &[]).unwrap();
    let heap_stmts = |p: &Program| {
        p.funcs
            .iter()
            .filter(|f| !f.name.starts_with("rt_"))
            .flat_map(|f| f.blocks.iter().flatten())
            .filter(|s| matches!(s, Stmt::Dup(_) | Stmt::Drop { .. } | Stmt::Unique { .. }))
            .count()
    };
    assert!(heap_stmts(&p) > 0);
    (pass::INLINE_RC.run)(&mut p);
    assert_eq!(heap_stmts(&p), 0);
    assert!(bench_lir::verify::verify(&p).is_empty());
}

#[test]
fn inline_rc_is_accepted_with_no_block_left_live() {
    let r = parity_passes(RC_SRC, RC_B, &[pass::INLINE_RC]);
    assert!(r.is_ok(), "{r:?}");
    let r = parity_passes(RC_SRC, RC_B, &pass::default_pipeline());
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn a_wrong_inline_rc_that_never_frees_at_count_one_is_rejected_by_name() {
    let r = parity_passes(RC_SRC, RC_B, &[NEVER_FREES, pass::REUSE_LOCALS]);
    let f = r.expect_err("the parity check must fail");
    assert_eq!(f.pass, "never-frees");
    assert!(f.detail.contains("live"), "{}", f.detail);
}
