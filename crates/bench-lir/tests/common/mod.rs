#![allow(dead_code)]

use bench_ir::SrcSpan;
use bench_lir::*;
use bench_rt::{Budget, TrapKind};

#[allow(unused_imports)]
pub use ScalarTy::{F32, F64, I32, I64};

pub fn big() -> Budget {
    Budget {
        steps: 1_000_000,
        depth: 100,
        cells: 1_000_000,
    }
}

/// A program of these functions, with the prelude when `heap` is true.
pub fn program(funcs: Vec<Func>) -> Program {
    let mut p = Program::default();
    for f in funcs {
        p.add_func(f);
    }
    p
}

pub fn site(p: &mut Program, kinds: &[TrapKind], start: usize, function: &str) -> SiteId {
    p.add_site(Site {
        kinds: kinds.to_vec(),
        at: SrcSpan::new(0, start, start + 3),
        function: function.to_string(),
    })
}

/// Runs the function named `name` under `budget` with no imports.
pub fn run_with(p: &Program, name: &str, args: &[Const], budget: Budget) -> Run {
    let f = p.find_func(name).expect("function");
    Machine::new(p).run(f, args, budget, &mut NoImports)
}

pub fn run(p: &Program, name: &str, args: &[Const]) -> Run {
    run_with(p, name, args, big())
}

/// The values a run returned; panics (in a test) on anything else.
pub fn values(r: &Run) -> Vec<Const> {
    match &r.result {
        Ok(Returned::Value(v)) => v.clone(),
        other => panic!("expected values, got {other:?}"),
    }
}

/// A function of one result computing `op` over its parameters.
pub fn unary(name: &str, params: &[ScalarTy], result: ScalarTy, op: Op) -> Func {
    let mut b = FuncBuilder::new(name, params, &[result], false);
    let r = b.let_(result, op);
    b.emit(Stmt::Return(vec![r.into()]));
    b.finish()
}

pub fn l(i: u32) -> Operand {
    Operand::Local(LocalId(i))
}

pub fn c32(n: i32) -> Const {
    Const::I32(n)
}
