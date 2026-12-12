//! The emitted C of small programs against text goldens read by hand (`BLESS_GOLDEN=1` rewrites them, then
//! read the diff): a change in the output is a reviewed change. Only the Program's part is compared; the
//! runtime is `c/runtime.c`, a file of its own.

use crate::forms::{budget_program, conv_program, ctl_program, math_program, mem_program};
use bench_c::{Budgets, Options, emit};
use bench_lir::*;

use ScalarTy::I32;

const MARK: &str = "/* ---- the Program ---- */";

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        text, want,
        "{name} differs; read the new text by hand, then BLESS_GOLDEN=1"
    );
}

fn program_part(p: &Program, opts: &Options<'_>) -> String {
    let em = emit(p, opts).unwrap();
    em.c.split_once(MARK).expect("the Program's part").1.to_string()
}

#[test]
fn control_flow_goldens() {
    golden("ctl.c", &program_part(&ctl_program(), &Options::default()));
}

#[test]
fn memory_goldens() {
    golden("mem.c", &program_part(&mem_program(), &Options::default()));
}

#[test]
fn conversion_goldens() {
    golden("conv.c", &program_part(&conv_program(), &Options::default()));
}

#[test]
fn budget_goldens_with_lines() {
    // a line for every byte offset: the comment says `line` where the span starts
    let line_of = |_file: u32, at: usize| Some(at / 4 + 1);
    let opts = Options {
        line_of: Some(&line_of),
        ..Default::default()
    };
    golden("budgets.c", &program_part(&budget_program(), &opts));
}

#[test]
fn math_goldens() {
    golden("math.c", &program_part(&math_program(), &Options::default()));
}

/// The unit's text after `bench_begin`, which writes the run block's budgets in both builds (a
/// stripped build's run block keeps the budgets it was begun with, untouched): the Program's functions.
fn after_begin(c: &str) -> &str {
    let at = c.find("memcpy(x->mem + BENCH_DATA_BASE").expect("bench_begin") + "memcpy(x->mem + BENCH_DATA_BASE".len();
    let end = at + c[at..].find("}\n").expect("bench_begin's end") + 2;
    &c[end..]
}

/// The budget program as a stripped build: a golden of its own, beside the kept one.
#[test]
fn budget_golden_stripped() {
    let line_of = |_file: u32, at: usize| Some(at / 4 + 1);
    let opts = Options {
        line_of: Some(&line_of),
        budgets: Budgets::Strip,
    };
    golden("budgets_strip.c", &program_part(&budget_program(), &opts));
}

/// What a stripped build holds and what it leaves out: no steps or cells accounting in the Program's
/// functions (`bench_begin` lays the run block out in both builds), the charge helpers left out of
/// the stripped unit's compile (the emitter defines the guard that skips them), the depth count and
/// the frame ceiling kept, the trap-if statements kept, and the record's `budgets` field saying which
/// was built.
#[test]
fn a_stripped_build_leaves_out_the_accounting_and_keeps_the_meaning() {
    let p = budget_program();
    let keep_em = emit(&p, &Options::default()).unwrap();
    let strip_em = emit(
        &p,
        &Options {
            budgets: Budgets::Strip,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(keep_em.budgets, Budgets::Keep);
    assert_eq!(strip_em.budgets, Budgets::Strip);
    let keep = after_begin(&keep_em.c);
    let strip = after_begin(&strip_em.c);
    // The kept build counts steps, charges and reserves cells through the runtime's helpers, reads
    // the depth limit and holds. (The cells left are counted in the runtime's `rb_charge_now`, not
    // here, so `RB_CELLS_LEFT` names no kept function either.)
    for held in [
        "RB_STEPS_LEFT",
        "rb_charge(",
        "rb_reserve(",
        "rb_settle(",
        "RB_HELD",
        "RB_DEPTH_LIMIT",
    ] {
        assert!(keep.contains(held), "the kept build lost {held}");
    }
    // The stripped build holds none of it: not the counter, not the calls of the charge helpers, not
    // the depth limit check, not the held.
    for gone in [
        "RB_STEPS_LEFT",
        "rb_charge",
        "rb_reserve",
        "rb_settle",
        "RB_HELD",
        "RB_DEPTH_LIMIT",
    ] {
        assert!(!strip.contains(gone), "the stripped build still holds {gone}");
    }
    // What the language means stays: the depth count and the sites the frame ceiling traps at, the
    // frame ceiling itself in every function, and the trap-if statements.
    for kept in ["x->last_enter", "RB_DEPTH", "bench_push", "rb_trap"] {
        assert!(strip.contains(kept), "the stripped build lost {kept}");
    }
    // The runtime's charge helpers are left out of the stripped unit's compile: the guard is defined.
    assert!(strip_em.c.contains("#define BENCH_BUDGETS_STRIPPED"));
    assert!(strip_em.c.contains("#ifndef BENCH_BUDGETS_STRIPPED"));
    // The kept unit holds the guarded runtime text but never defines the guard.
    assert!(!keep_em.c.contains("#define BENCH_BUDGETS_STRIPPED"));
}

/// The heap statements as calls of the prelude's functions, which are stubs here so the text stays short.
#[test]
fn heap_statement_goldens() {
    let mut p = Program::default();
    let stub = |name: &str, params: usize, results: usize| {
        let mut b = FuncBuilder::new(name, &vec![I32; params], &vec![I32; results], false);
        let r: Vec<Operand> = (0..results).map(|_| i32c(0)).collect();
        b.emit(Stmt::Return(r));
        b.finish()
    };
    let chunk = p.add_import(Import {
        module: "env".into(),
        name: "rt_chunk".into(),
        params: vec![I32],
        results: vec![I32],
    });
    let alloc = p.add_func(stub("rt_alloc", 1, 1));
    let free = p.add_func(stub("rt_free", 1, 0));
    let dup = p.add_func(stub("rt_dup", 1, 0));
    let drop = p.add_func(stub("rt_drop", 2, 0));
    let grow = p.add_func(stub("rt_grow", 4, 1));
    let walk_push = p.add_func(stub("rt_walk_push", 4, 0));
    let alloc_raw = p.add_func(stub("rt_alloc_raw", 1, 1));
    let free_raw = p.add_func(stub("rt_free_raw", 2, 0));
    let unique = p.add_func(stub("rt_unique_0", 1, 1));
    p.runtime = Some(Runtime {
        chunk,
        alloc,
        free,
        dup,
        drop,
        grow,
        walk_push,
        alloc_raw,
        free_raw,
        unique: vec![unique],
    });
    p.data = vec![1, 2, 3, 250];
    p.data_base = region::DATA_BASE;
    let mut b = FuncBuilder::new("heap", &[], &[I32], false);
    let (a, u) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc { dst: a, size: i32c(24) });
    b.emit(Stmt::Dup(a.into()));
    b.emit(Stmt::Unique {
        dst: u,
        value: a.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Drop {
        value: a.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![u.into()]));
    p.add_func(b.finish());
    golden("heap.c", &program_part(&p, &Options::default()));
}
