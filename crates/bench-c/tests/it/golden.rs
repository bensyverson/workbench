//! The emitted C of small programs against text goldens read by hand (`BLESS_GOLDEN=1` rewrites them, then
//! read the diff): a change in the output is a reviewed change. Only the Program's part is compared; the
//! runtime is `c/runtime.c`, a file of its own.

use crate::forms::{budget_program, conv_program, ctl_program, math_program, mem_program};
use bench_c::{Options, emit};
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
    };
    golden("budgets.c", &program_part(&budget_program(), &opts));
}

#[test]
fn math_goldens() {
    golden("math.c", &program_part(&math_program(), &Options::default()));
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
        status: false,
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
