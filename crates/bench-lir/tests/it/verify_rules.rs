//! For each verifier rule, a program that passes and the same program with one change that breaks
//! it; the prelude verifies clean; the rule table matches the README.

use crate::common;

use bench_ir::TypeTable;
use bench_lir::verify::{Rule, verify};
use bench_lir::*;
use bench_rt::TrapKind;
use common::*;

fn rules(p: &Program) -> Vec<Rule> {
    let mut r: Vec<Rule> = verify(p).into_iter().map(|f| f.rule).collect();
    r.dedup();
    r
}

fn passes(p: &Program) {
    assert_eq!(verify(p), vec![], "should pass");
}

fn breaks(p: &Program, rule: Rule) {
    assert_eq!(rules(p), vec![rule], "{:?}", verify(p));
}

/// `id(x) -> i32` and a `main` that calls it; `edit` changes main's body before finishing.
fn caller(edit: impl FnOnce(&mut FuncBuilder)) -> Program {
    let id = unary("id", &[I32], I32, Op::Move(l(0)));
    let mut b = FuncBuilder::new("main", &[], &[I32], true);
    edit(&mut b);
    program(vec![id, b.finish()])
}

fn call_id(b: &mut FuncBuilder, callee: u32, args: Vec<Operand>, ret_ty: ScalarTy) {
    let r = b.local(ret_ty);
    b.emit(Stmt::Call {
        dsts: vec![r],
        callee: Callee::Func(FuncId(callee)),
        args,
    });
    b.emit(Stmt::Return(vec![i32c(0)]));
}

#[test]
fn l101_bad_id() {
    passes(&caller(|b| call_id(b, 0, vec![i32c(1)], I32)));
    breaks(&caller(|b| call_id(b, 9, vec![i32c(1)], I32)), Rule::BadId);
}

#[test]
fn l102_type_mismatch() {
    passes(&caller(|b| call_id(b, 0, vec![i32c(1)], I32)));
    breaks(&caller(|b| call_id(b, 0, vec![i32c(1)], F64)), Rule::TypeMismatch);
}

#[test]
fn l103_bad_arity() {
    passes(&caller(|b| call_id(b, 0, vec![i32c(1)], I32)));
    breaks(&caller(|b| call_id(b, 0, vec![], I32)), Rule::BadArity);
}

#[test]
fn l104_bad_label() {
    let good = caller(|b| {
        b.block(|b, out| b.emit(Stmt::Br(out)));
        b.emit(Stmt::Return(vec![i32c(0)]));
    });
    passes(&good);
    // A branch to a block that has ended.
    let bad = caller(|b| {
        let mut gone = Label(0);
        b.block(|_, out| gone = out);
        b.block(|b, _| b.emit(Stmt::Br(gone)));
        b.emit(Stmt::Return(vec![i32c(0)]));
    });
    breaks(&bad, Rule::BadLabel);
}

#[test]
fn l105_shared_block() {
    let good = caller(|b| {
        b.if_else(i32c(1), |_| {}, |_| {});
        b.emit(Stmt::Return(vec![i32c(0)]));
    });
    passes(&good);
    let mut bad = good.clone();
    let main = &mut bad.funcs[1];
    if let Some(Stmt::If { then, els, .. }) = main.blocks[0].first_mut() {
        *els = Some(*then);
    }
    breaks(&bad, Rule::SharedBlock);
}

fn ticking(status: bool, kinds: &[TrapKind]) -> Program {
    let mut p = Program::default();
    let s = site(&mut p, kinds, 0, "t");
    let mut b = FuncBuilder::new("t", &[], &[], status);
    b.emit(Stmt::Tick(s));
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
    p
}

#[test]
fn l106_no_status() {
    passes(&ticking(true, &[TrapKind::Steps]));
    breaks(&ticking(false, &[TrapKind::Steps]), Rule::NoStatus);
}

/// A call of a status import (the primitive bridge): its status comes first, and only a status
/// function may make it.
fn calling_status_import(status: bool, dsts: usize) -> Program {
    let mut p = Program::default();
    let imp = p.add_import(Import {
        module: "env".into(),
        name: "rt_prim".into(),
        params: vec![I32],
        results: vec![],
        status: true,
    });
    let mut b = FuncBuilder::new("f", &[I32], &[], status);
    let ds = (0..dsts).map(|_| b.local(I32)).collect();
    b.emit(Stmt::Call {
        dsts: ds,
        callee: Callee::Import(imp),
        args: vec![l(0)],
    });
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
    p
}

#[test]
fn a_status_import_needs_a_status_function_and_a_status_destination() {
    passes(&calling_status_import(true, 1));
    breaks(&calling_status_import(false, 1), Rule::NoStatus);
    breaks(&calling_status_import(true, 0), Rule::BadArity);
}

#[test]
fn l107_bad_site() {
    passes(&ticking(true, &[TrapKind::Steps, TrapKind::Depth]));
    breaks(&ticking(true, &[TrapKind::Depth]), Rule::BadSite);
}

fn entering(leave: bool) -> Program {
    let mut p = Program::default();
    let s = site(&mut p, &[TrapKind::Depth], 0, "e");
    let mut b = FuncBuilder::new("e", &[I32], &[], true);
    b.emit(Stmt::Enter(s));
    b.if_(l(0), |b| {
        if leave {
            b.emit(Stmt::Leave);
        }
        b.emit(Stmt::Return(vec![]));
    });
    b.emit(Stmt::Leave);
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
    p
}

#[test]
fn l108_unbalanced() {
    passes(&entering(true));
    breaks(&entering(false), Rule::Unbalanced);
}

fn nested(n: usize) -> Program {
    fn go(b: &mut FuncBuilder, n: usize) {
        if n > 0 {
            b.block(|b, _| go(b, n - 1));
        }
    }
    let mut b = FuncBuilder::new("n", &[], &[], false);
    go(&mut b, n);
    program(vec![b.finish()])
}

#[test]
fn l109_too_deep() {
    passes(&nested(MAX_NEST));
    breaks(&nested(MAX_NEST + 2), Rule::TooDeep);
}

fn dupping(prelude: bool) -> Program {
    let mut b = FuncBuilder::new("d", &[I32], &[], false);
    b.emit(Stmt::Dup(l(0)));
    let mut p = program(vec![b.finish()]);
    if prelude {
        add_prelude(&mut p).unwrap();
    }
    p
}

#[test]
fn l110_no_runtime() {
    passes(&dupping(true));
    breaks(&dupping(false), Rule::NoRuntime);
}

#[test]
fn l111_bad_operation() {
    passes(&program(vec![unary(
        "f",
        &[I32],
        I32,
        Op::Bin(BinKind::Add, I32, l(0), l(0)),
    )]));
    breaks(
        &program(vec![unary("f", &[I32], I32, Op::Bin(BinKind::Div, I32, l(0), l(0)))]),
        Rule::BadOperation,
    );
}

#[test]
fn l112_no_return() {
    passes(&program(vec![unary("f", &[I32], I32, Op::Move(l(0)))]));
    let mut b = FuncBuilder::new("f", &[I32], &[I32], false);
    b.set(LocalId(0), Op::Move(i32c(1)));
    breaks(&program(vec![b.finish()]), Rule::NoReturn);
}

#[test]
fn the_prelude_verifies_clean() {
    let (mut t, i32_) = {
        let mut t = TypeTable::new();
        let i = t.int(bench_ir::IntTy::I32);
        (t, i)
    };
    let s = t.str_();
    let names = t.list(s, None);
    let opt = t.opt(names);
    let rows = t.list(opt, Some(8));
    let pair = t.tuple(vec![rows, i32_]);
    let mut p = Program {
        heaps: heap_table(&t, &[pair]).unwrap(),
        ..Program::default()
    };
    add_prelude(&mut p).unwrap();
    passes(&p);
}

#[test]
fn the_rule_table_matches_the_readme() {
    let readme = include_str!("../../README.md");
    for r in Rule::ALL {
        let row = format!("| {} | {} |", r.code(), r.name());
        assert!(readme.contains(&row), "README lacks {row}");
    }
}
