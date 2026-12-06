//! The interpreter: a hand-built program per node kind, run with the expected values.

use crate::common;

use bench_lir::*;
use bench_rt::{Budget, TrapKind};
use common::*;

fn bin(k: BinKind, ty: ScalarTy, a: Const, b: Const) -> Const {
    let res = if k.is_compare() { I32 } else { ty };
    let p = program(vec![unary("f", &[ty, ty], res, Op::Bin(k, ty, l(0), l(1)))]);
    values(&run(&p, "f", &[a, b]))[0]
}

fn un(k: UnKind, ty: ScalarTy, a: Const) -> Const {
    let res = if k == UnKind::Eqz { I32 } else { ty };
    let p = program(vec![unary("f", &[ty], res, Op::Un(k, ty, l(0)))]);
    values(&run(&p, "f", &[a]))[0]
}

#[test]
fn integer_arithmetic_wraps_and_compares() {
    use BinKind::*;
    assert_eq!(bin(Add, I32, c32(i32::MAX), c32(1)), c32(i32::MIN));
    assert_eq!(bin(Sub, I32, c32(3), c32(5)), c32(-2));
    assert_eq!(bin(Mul, I64, Const::I64(1 << 40), Const::I64(4)), Const::I64(1 << 42));
    assert_eq!(bin(DivS, I32, c32(-7), c32(2)), c32(-3));
    assert_eq!(bin(DivU, I32, c32(-1), c32(2)), c32(i32::MAX));
    assert_eq!(bin(RemS, I32, c32(-7), c32(2)), c32(-1));
    assert_eq!(bin(RemU, I32, c32(7), c32(4)), c32(3));
    assert_eq!(bin(And, I32, c32(6), c32(3)), c32(2));
    assert_eq!(bin(Or, I32, c32(6), c32(3)), c32(7));
    assert_eq!(bin(Xor, I32, c32(6), c32(3)), c32(5));
    assert_eq!(bin(Shl, I32, c32(1), c32(33)), c32(2));
    assert_eq!(bin(ShrS, I32, c32(-8), c32(1)), c32(-4));
    assert_eq!(bin(ShrU, I32, c32(-8), c32(28)), c32(15));
    assert_eq!(bin(Rotl, I32, c32(i32::MIN), c32(1)), c32(1));
    assert_eq!(bin(Rotr, I32, c32(1), c32(1)), c32(i32::MIN));
    assert_eq!(bin(LtS, I32, c32(-1), c32(0)), c32(1));
    assert_eq!(bin(LtU, I32, c32(-1), c32(0)), c32(0));
    assert_eq!(bin(GeU, I64, Const::I64(-1), Const::I64(0)), c32(1));
    assert_eq!(bin(Eq, I64, Const::I64(5), Const::I64(5)), c32(1));
    assert_eq!(bin(Ne, I32, c32(5), c32(5)), c32(0));
    assert_eq!(bin(GtS, I32, c32(2), c32(1)), c32(1));
    assert_eq!(bin(LeS, I32, c32(2), c32(2)), c32(1));
    assert_eq!(bin(GtU, I32, c32(1), c32(-1)), c32(0));
    assert_eq!(bin(LeU, I32, c32(1), c32(-1)), c32(1));
    assert_eq!(bin(GeS, I32, c32(1), c32(-1)), c32(1));
}

#[test]
fn float_arithmetic_is_ieee_with_wasm_min_and_max() {
    use BinKind::*;
    let f = Const::F64;
    assert_eq!(bin(Add, F64, f(0.1), f(0.2)), f(0.1 + 0.2));
    assert_eq!(bin(Div, F64, f(1.0), f(0.0)), f(f64::INFINITY));
    assert_eq!(bin(Min, F64, f(-0.0), f(0.0)), f(-0.0));
    assert_eq!(bin(Max, F64, f(-0.0), f(0.0)), f(0.0));
    let Const::F64(m) = bin(Min, F64, f(f64::NAN), f(1.0)) else {
        panic!()
    };
    assert!(m.is_nan());
    assert_eq!(bin(Copysign, F64, f(2.0), f(-1.0)), f(-2.0));
    assert_eq!(bin(Lt, F64, f(f64::NAN), f(1.0)), c32(0));
    assert_eq!(bin(Ge, F64, f(1.0), f(1.0)), c32(1));
    assert_eq!(bin(Gt, F64, f(1.0), f(1.0)), c32(0));
    assert_eq!(bin(Le, F64, f(1.0), f(1.0)), c32(1));
    assert_eq!(bin(Mul, F32, Const::F32(1.5), Const::F32(2.0)), Const::F32(3.0));
    assert_eq!(bin(Sub, F32, Const::F32(1.5), Const::F32(2.0)), Const::F32(-0.5));
}

#[test]
fn unary_operations() {
    use UnKind::*;
    assert_eq!(un(Eqz, I32, c32(0)), c32(1));
    assert_eq!(un(Eqz, I64, Const::I64(3)), c32(0));
    assert_eq!(un(Clz, I32, c32(1)), c32(31));
    assert_eq!(un(Ctz, I64, Const::I64(8)), Const::I64(3));
    assert_eq!(un(Popcnt, I32, c32(7)), c32(3));
    let f = Const::F64;
    assert_eq!(un(Neg, F64, f(1.0)), f(-1.0));
    assert_eq!(un(Abs, F64, f(-2.0)), f(2.0));
    assert_eq!(un(Sqrt, F64, f(9.0)), f(3.0));
    assert_eq!(un(Floor, F64, f(-1.5)), f(-2.0));
    assert_eq!(un(Ceil, F64, f(-1.5)), f(-1.0));
    assert_eq!(un(Trunc, F64, f(-1.5)), f(-1.0));
    assert_eq!(un(Nearest, F64, f(2.5)), f(2.0));
    assert_eq!(un(Nearest, F32, Const::F32(3.5)), Const::F32(4.0));
}

fn conv(from: ScalarTy, to: ScalarTy, signed: bool, a: Const) -> Const {
    let op = Op::Convert {
        from,
        to,
        signed,
        a: l(0),
    };
    values(&run(&program(vec![unary("f", &[from], to, op)]), "f", &[a]))[0]
}

#[test]
fn conversions_reinterpret_and_select() {
    assert_eq!(conv(I64, I32, false, Const::I64(1 << 32 | 5)), c32(5));
    assert_eq!(conv(I32, I64, true, c32(-1)), Const::I64(-1));
    assert_eq!(conv(I32, I64, false, c32(-1)), Const::I64(u32::MAX as i64));
    assert_eq!(conv(F64, I32, true, Const::F64(-2.7)), c32(-2));
    assert_eq!(conv(F64, I32, true, Const::F64(1e20)), c32(i32::MAX));
    assert_eq!(conv(F64, I32, true, Const::F64(f64::NAN)), c32(0));
    assert_eq!(conv(F64, I32, false, Const::F64(-5.0)), c32(0));
    assert_eq!(conv(I32, F64, false, c32(-1)), Const::F64(4294967295.0));
    assert_eq!(conv(I32, F64, true, c32(-1)), Const::F64(-1.0));
    assert_eq!(conv(F64, F32, true, Const::F64(1.5)), Const::F32(1.5));
    assert_eq!(conv(F32, F64, true, Const::F32(1.5)), Const::F64(1.5));
    assert_eq!(conv(F32, I64, true, Const::F32(-3.5)), Const::I64(-3));
    let re = Op::Reinterpret { from: F64, a: l(0) };
    let p = program(vec![unary("f", &[F64], I64, re)]);
    assert_eq!(
        values(&run(&p, "f", &[Const::F64(1.0)]))[0],
        Const::I64(0x3ff0_0000_0000_0000)
    );
    let sel = Op::Select {
        cond: l(0),
        a: i32c(10),
        b: i32c(20),
    };
    let p = program(vec![unary("f", &[I32], I32, sel)]);
    assert_eq!(values(&run(&p, "f", &[c32(0)]))[0], c32(20));
    assert_eq!(values(&run(&p, "f", &[c32(3)]))[0], c32(10));
}

/// sum of 1..=n by a loop with `br_if` and `br`.
fn sum_to() -> Func {
    let mut b = FuncBuilder::new("sum", &[I32], &[I32], false);
    let (n, i, s) = (b.param(0), b.local(I32), b.local(I32));
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, i.into(), n.into()));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
            b.set(s, Op::Bin(BinKind::Add, I32, s.into(), i.into()));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Return(vec![s.into()]));
    b.finish()
}

#[test]
fn block_loop_br_and_br_if() {
    let p = program(vec![sum_to()]);
    assert_eq!(values(&run(&p, "sum", &[c32(10)])), vec![c32(55)]);
    assert_eq!(values(&run(&p, "sum", &[c32(0)])), vec![c32(0)]);
}

#[test]
fn if_else_and_an_early_return() {
    let mut b = FuncBuilder::new("sign", &[I32], &[I32], false);
    let x = b.param(0);
    let neg = b.let_(I32, Op::Bin(BinKind::LtS, I32, x.into(), i32c(0)));
    b.if_(neg, |b| b.emit(Stmt::Return(vec![i32c(-1)])));
    let r = b.local(I32);
    b.if_else(x, |b| b.set(r, Op::Move(i32c(1))), |b| b.set(r, Op::Move(i32c(0))));
    b.emit(Stmt::Return(vec![r.into()]));
    let p = program(vec![b.finish()]);
    for (x, want) in [(-5, -1), (0, 0), (7, 1)] {
        assert_eq!(values(&run(&p, "sign", &[c32(x)])), vec![c32(want)]);
    }
}

#[test]
fn br_table_picks_a_label_or_the_default() {
    let mut b = FuncBuilder::new("pick", &[I32], &[I32], false);
    let x = b.param(0);
    b.block(|b, l2| {
        b.block(|b, l1| {
            b.block(|b, l0| {
                b.emit(Stmt::BrTable {
                    index: x.into(),
                    labels: vec![l0, l1],
                    default: l2,
                });
            });
            b.emit(Stmt::Return(vec![i32c(100)]));
        });
        b.emit(Stmt::Return(vec![i32c(101)]));
    });
    b.emit(Stmt::Return(vec![i32c(102)]));
    let p = program(vec![b.finish()]);
    for (x, want) in [(0, 100), (1, 101), (2, 102), (-1, 102)] {
        assert_eq!(values(&run(&p, "pick", &[c32(x)])), vec![c32(want)]);
    }
}

#[test]
fn calls_return_several_results_and_imports_are_the_hosts() {
    let mut b = FuncBuilder::new("divmod", &[I32, I32], &[I32, I32], false);
    let q = b.let_(I32, Op::Bin(BinKind::DivS, I32, l(0), l(1)));
    let r = b.let_(I32, Op::Bin(BinKind::RemS, I32, l(0), l(1)));
    b.emit(Stmt::Return(vec![q.into(), r.into()]));
    let divmod = b.finish();
    let mut b = FuncBuilder::new("main", &[], &[I32, I32, F64], false);
    let (q, r, s) = (b.local(I32), b.local(I32), b.local(F64));
    b.emit(Stmt::Call {
        dsts: vec![q, r],
        callee: Callee::Func(FuncId(0)),
        args: vec![i32c(17), i32c(5)],
    });
    b.emit(Stmt::Call {
        dsts: vec![s],
        callee: Callee::Import(ImportId(0)),
        args: vec![Operand::Const(Const::F64(2.0))],
    });
    b.emit(Stmt::Return(vec![q.into(), r.into(), s.into()]));
    let mut p = program(vec![divmod, b.finish()]);
    p.add_import(Import {
        module: "bench_math".into(),
        name: "twice".into(),
        params: vec![F64],
        results: vec![F64],
        status: false,
    });
    struct Twice;
    impl Imports for Twice {
        fn call(&mut self, i: &Import, a: &[Const]) -> Result<Vec<Const>, String> {
            match (i.name.as_str(), a) {
                ("twice", [Const::F64(x)]) => Ok(vec![Const::F64(2.0 * x)]),
                _ => Err("no".into()),
            }
        }
    }
    let r = Machine::new(&p).run(FuncId(1), &[], big(), &mut Twice);
    assert_eq!(values(&r), vec![c32(3), c32(2), Const::F64(4.0)]);
    // Without the host's import, an internal error, not a panic.
    let r = run(&p, "main", &[]);
    assert!(matches!(r.result, Err(LirError::Internal(_))));
}

#[test]
fn fail_returns_status_one_and_a_caller_sees_it() {
    let mut b = FuncBuilder::new("risky", &[I32], &[I32], true);
    let x = b.param(0);
    let neg = b.let_(I32, Op::Bin(BinKind::LtS, I32, x.into(), i32c(0)));
    b.if_(neg, |b| b.emit(Stmt::Fail(vec![i32c(-99)])));
    b.emit(Stmt::Return(vec![x.into()]));
    let risky = b.finish();
    let mut b = FuncBuilder::new("caller", &[I32], &[I32, I32], true);
    let (st, v) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![st, v],
        callee: Callee::Func(FuncId(0)),
        args: vec![l(0)],
    });
    b.emit(Stmt::Return(vec![st.into(), v.into()]));
    let p = program(vec![risky, b.finish()]);
    assert_eq!(values(&run(&p, "risky", &[c32(4)])), vec![c32(4)]);
    assert_eq!(
        run(&p, "risky", &[c32(-1)]).result,
        Ok(Returned::Failed(vec![c32(-99)]))
    );
    assert_eq!(values(&run(&p, "caller", &[c32(-1)])), vec![c32(1), c32(-99)]);
    assert_eq!(values(&run(&p, "caller", &[c32(3)])), vec![c32(0), c32(3)]);
}

/// A counted recursive function: `down(n)` ticks, enters, recurses to 0, leaves.
fn counted_down(p: &mut Program) {
    let s = site(p, &[TrapKind::Steps], 10, "down");
    let d = site(p, &[TrapKind::Depth], 20, "down");
    let mut b = FuncBuilder::new("down", &[I32], &[], true);
    let n = b.param(0);
    b.emit(Stmt::Tick(s));
    b.emit(Stmt::Enter(d));
    b.if_(n, |b| {
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, n.into(), i32c(1)));
        let st = b.local(I32);
        b.emit(Stmt::Call {
            dsts: vec![st],
            callee: Callee::Func(FuncId(0)),
            args: vec![m.into()],
        });
    });
    b.emit(Stmt::Leave);
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
}

#[test]
fn tick_enter_and_leave_count_steps_and_peak_depth() {
    let mut p = Program::default();
    counted_down(&mut p);
    let r = run(&p, "down", &[c32(4)]);
    assert_eq!(r.result, Ok(Returned::Value(vec![])));
    assert_eq!((r.counts.steps, r.counts.depth, r.counts.cells), (5, 5, 0));
}

#[test]
fn a_trap_yields_the_sites_trap_and_the_counts() {
    let mut p = Program::default();
    counted_down(&mut p);
    let budget = Budget {
        steps: 3,
        depth: 100,
        cells: 10,
    };
    let r = run_with(&p, "down", &[c32(9)], budget);
    let Err(LirError::Trap(t)) = &r.result else {
        panic!("{:?}", r.result)
    };
    assert_eq!(t.kind, TrapKind::Steps);
    assert_eq!((t.file.0, t.span.start, t.span.end), (0, 10, 13));
    assert_eq!(t.function, "down");
    // As bench-rt's meter counts: the trapping step is counted.
    assert_eq!((r.counts.steps, r.counts.depth), (4, 3));
    let budget = Budget {
        steps: 100,
        depth: 2,
        cells: 10,
    };
    let r = run_with(&p, "down", &[c32(9)], budget);
    let Err(LirError::Trap(t)) = &r.result else { panic!() };
    assert_eq!((t.kind, t.span.start), (TrapKind::Depth, 20));
    assert_eq!((r.counts.steps, r.counts.depth), (3, 2));
}

#[test]
fn trap_if_traps_with_its_kind_at_its_site() {
    let mut p = Program::default();
    let s = site(&mut p, &[TrapKind::DivisionByZero], 40, "div");
    let mut b = FuncBuilder::new("div", &[I32, I32], &[I32], true);
    let z = b.let_(I32, Op::Un(UnKind::Eqz, I32, l(1)));
    b.emit(Stmt::TrapIf {
        cond: z.into(),
        kind: TrapKind::DivisionByZero,
        site: s,
    });
    let q = b.let_(I32, Op::Bin(BinKind::DivS, I32, l(0), l(1)));
    b.emit(Stmt::Return(vec![q.into()]));
    p.add_func(b.finish());
    assert_eq!(values(&run(&p, "div", &[c32(9), c32(3)])), vec![c32(3)]);
    let r = run(&p, "div", &[c32(9), c32(0)]);
    let Err(LirError::Trap(t)) = &r.result else { panic!() };
    assert_eq!(
        (t.kind, t.span.start, t.function.as_str()),
        (TrapKind::DivisionByZero, 40, "div")
    );
}

#[test]
fn charge_reserve_hold_and_settle_count_cells() {
    let mut p = Program::default();
    let s = site(&mut p, &[TrapKind::Cells], 50, "cells");
    let mut b = FuncBuilder::new("cells", &[I32], &[], true);
    b.emit(Stmt::Charge { n: i32c(3), site: s });
    b.emit(Stmt::Reserve { n: l(0), site: s });
    b.emit(Stmt::Hold);
    b.emit(Stmt::Charge { n: i32c(2), site: s });
    b.emit(Stmt::Charge { n: i32c(2), site: s });
    b.emit(Stmt::Settle(s));
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
    let budget = Budget {
        steps: 10,
        depth: 10,
        cells: 7,
    };
    let r = run_with(&p, "cells", &[c32(4)], budget);
    assert_eq!(r.result, Ok(Returned::Value(vec![])));
    assert_eq!(r.counts.cells, 7);
    // Reserve traps without counting.
    let r = run_with(&p, "cells", &[c32(5)], budget);
    assert!(matches!(&r.result, Err(LirError::Trap(t)) if t.kind == TrapKind::Cells));
    assert_eq!(r.counts.cells, 3);
    // The held count is charged at settle, all at once.
    let budget = Budget { cells: 6, ..budget };
    let r = run_with(&p, "cells", &[c32(0)], budget);
    assert!(matches!(&r.result, Err(LirError::Trap(_))));
    assert_eq!(r.counts.cells, 7);
}

#[test]
fn a_trap_in_a_callee_passes_up_through_the_caller() {
    let mut p = Program::default();
    let s = site(&mut p, &[TrapKind::Index], 60, "inner");
    let mut b = FuncBuilder::new("inner", &[], &[I32], true);
    b.emit(Stmt::TrapIf {
        cond: i32c(1),
        kind: TrapKind::Index,
        site: s,
    });
    b.emit(Stmt::Return(vec![i32c(1)]));
    p.add_func(b.finish());
    let mut b = FuncBuilder::new("outer", &[], &[I32], true);
    let (st, v) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![st, v],
        callee: Callee::Func(FuncId(0)),
        args: vec![],
    });
    b.emit(Stmt::Return(vec![i32c(42)]));
    p.add_func(b.finish());
    let r = run(&p, "outer", &[]);
    assert!(matches!(&r.result, Err(LirError::Trap(t)) if t.kind == TrapKind::Index && t.function == "inner"));
}

#[test]
fn bad_programs_are_internal_errors_never_panics() {
    // A call of a function that is not there.
    let mut b = FuncBuilder::new("f", &[], &[], false);
    b.emit(Stmt::Call {
        dsts: vec![],
        callee: Callee::Func(FuncId(9)),
        args: vec![],
    });
    let p = program(vec![b.finish()]);
    assert!(matches!(run(&p, "f", &[]).result, Err(LirError::Internal(_))));
    // An unguarded division by zero.
    let p = program(vec![unary(
        "g",
        &[I32],
        I32,
        Op::Bin(BinKind::DivS, I32, l(0), i32c(0)),
    )]);
    assert!(matches!(run(&p, "g", &[c32(1)]).result, Err(LirError::Internal(_))));
    // A load from the null guard and past the end of memory.
    for addr in [0, i32::MAX] {
        let load = Op::Load {
            mem: Mem::I32,
            addr: i32c(addr),
            offset: 0,
        };
        let p = program(vec![unary("h", &[], I32, load)]);
        assert!(matches!(run(&p, "h", &[]).result, Err(LirError::Internal(_))));
    }
    // The wrong arguments, a heap operation with no runtime, a branch to no label.
    let p = program(vec![sum_to()]);
    assert!(matches!(run(&p, "sum", &[]).result, Err(LirError::Internal(_))));
    let mut b = FuncBuilder::new("d", &[], &[], false);
    b.emit(Stmt::Dup(i32c(64)));
    b.emit(Stmt::Br(Label(7)));
    let p = program(vec![b.finish()]);
    assert!(matches!(run(&p, "d", &[]).result, Err(LirError::Internal(_))));
    let mut b = FuncBuilder::new("e", &[], &[], false);
    b.emit(Stmt::Br(Label(7)));
    let p = program(vec![b.finish()]);
    assert!(matches!(run(&p, "e", &[]).result, Err(LirError::Internal(_))));
    // Runaway recursion of an uncounted function ends in an internal error.
    let mut b = FuncBuilder::new("r", &[], &[], false);
    b.emit(Stmt::Call {
        dsts: vec![],
        callee: Callee::Func(FuncId(0)),
        args: vec![],
    });
    let p = program(vec![b.finish()]);
    assert!(matches!(run(&p, "r", &[]).result, Err(LirError::Internal(_))));
}

#[test]
fn run_block_gives_the_run_blocks_address() {
    let mut b = FuncBuilder::new("limit", &[], &[I32], false);
    let rbk = b.let_(I32, Op::RunBlock);
    let d = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: rbk.into(),
            offset: run_block::DEPTH_LIMIT,
        },
    );
    b.emit(Stmt::Return(vec![d.into()]));
    let p = program(vec![b.finish()]);
    assert_eq!(values(&run(&p, "limit", &[])), vec![c32(100)]);
}

#[test]
fn the_run_block_lays_out_its_fields() {
    let r = Region::new(Budget {
        steps: 5,
        depth: 6,
        cells: 7,
    });
    let b = r.run_block();
    assert_eq!(r.read_u64(b + run_block::STEPS_LEFT), 5);
    assert_eq!(r.read_u64(b + run_block::CELLS_LEFT), 7);
    assert_eq!(r.read_u32(b + run_block::DEPTH_LIMIT), 6);
    assert_eq!(r.read_u32(b + run_block::HELD), u32::MAX);
    assert_eq!(r.trap(), None);
    for k in [TrapKind::Index, TrapKind::Unset, TrapKind::Cells] {
        assert_eq!(run_block::trap_kind(run_block::trap_code(k)), Some(k));
    }
    assert_eq!(run_block::trap_kind(0), None);
    assert_eq!(run_block::trap_kind(99), None);
}
