//! Review probes: operands that are constants (the other tests pass operations their operands as locals),
//! and the hand-built programs run under clang's sanitizers.

use crate::harness::*;
use ScalarTy::{F32, F64, I32, I64};
use bench_lir::*;
use bench_rt::Budget;

fn big() -> Budget {
    Budget {
        steps: 100_000,
        depth: 50,
        cells: 100_000,
    }
}

fn f64s() -> Vec<f64> {
    vec![
        0.0,
        -0.0,
        1.5,
        -1.5,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        5e-324,
        -5e-324,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0x7ff0_0000_0000_0001),
        f64::from_bits(0xfff8_0000_dead_beef),
        0.1,
        1e300,
        4294967296.5,
    ]
}

fn f32s() -> Vec<f32> {
    vec![
        0.0,
        -0.0,
        1.5,
        -1.5,
        f32::MAX,
        f32::MIN,
        f32::MIN_POSITIVE,
        1e-45,
        -1e-45,
        1.1754942e-38,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::from_bits(0x7f80_0001),
        f32::from_bits(0xffc0_beef),
        0.1,
    ]
}

/// One function per constant, each returning the constant moved, negated, absolute and subtracted from zero.
fn const_program() -> (Program, Vec<Case>) {
    let mut p = Program::default();
    let mut cases = Vec::new();
    for (k, v) in f64s().into_iter().enumerate() {
        let name = format!("d{k}");
        let c = Operand::Const(Const::F64(v));
        let mut b = FuncBuilder::new(&name, &[], &[F64, F64, F64, F64, F64], false);
        let m = b.let_(F64, Op::Move(c));
        let n = b.let_(F64, Op::Un(UnKind::Neg, F64, c));
        let a = b.let_(F64, Op::Un(UnKind::Abs, F64, c));
        let s = b.let_(F64, Op::Bin(BinKind::Sub, F64, Operand::Const(Const::F64(0.0)), c));
        let t = b.let_(F64, Op::Bin(BinKind::Sub, F64, Operand::Const(Const::F64(1.0)), c));
        b.emit(Stmt::Return(vec![m.into(), n.into(), a.into(), s.into(), t.into()]));
        p.add_func(b.finish());
        cases.push(Case::new(&name, &[], big()));
    }
    for (k, v) in f32s().into_iter().enumerate() {
        let name = format!("s{k}");
        let c = Operand::Const(Const::F32(v));
        let mut b = FuncBuilder::new(&name, &[], &[F32, F32, F32, F32], false);
        let m = b.let_(F32, Op::Move(c));
        let n = b.let_(F32, Op::Un(UnKind::Neg, F32, c));
        let a = b.let_(F32, Op::Un(UnKind::Abs, F32, c));
        let s = b.let_(F32, Op::Bin(BinKind::Sub, F32, Operand::Const(Const::F32(0.0)), c));
        b.emit(Stmt::Return(vec![m.into(), n.into(), a.into(), s.into()]));
        p.add_func(b.finish());
        cases.push(Case::new(&name, &[], big()));
    }
    for (k, v) in [i32::MIN, -1, 0, 1, i32::MAX].into_iter().enumerate() {
        let name = format!("i{k}");
        let c = Operand::Const(Const::I32(v));
        let mut b = FuncBuilder::new(&name, &[], &[I32, I32, I64, I64, F64, F32], false);
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, Operand::Const(Const::I32(0)), c));
        let r = b.let_(I32, Op::Bin(BinKind::ShrS, I32, c, Operand::Const(Const::I32(33))));
        let w = b.let_(
            I64,
            Op::Convert {
                from: I32,
                to: I64,
                signed: true,
                a: c,
            },
        );
        let u = b.let_(
            I64,
            Op::Convert {
                from: I32,
                to: I64,
                signed: false,
                a: c,
            },
        );
        let fd = b.let_(
            F64,
            Op::Convert {
                from: I32,
                to: F64,
                signed: true,
                a: c,
            },
        );
        let ff = b.let_(
            F32,
            Op::Convert {
                from: I32,
                to: F32,
                signed: false,
                a: c,
            },
        );
        b.emit(Stmt::Return(vec![
            m.into(),
            r.into(),
            w.into(),
            u.into(),
            fd.into(),
            ff.into(),
        ]));
        p.add_func(b.finish());
        cases.push(Case::new(&name, &[], big()));
    }
    for (k, v) in [i64::MIN, -1, 0, 1, i64::MAX].into_iter().enumerate() {
        let name = format!("l{k}");
        let c = Operand::Const(Const::I64(v));
        let mut b = FuncBuilder::new(&name, &[], &[I64, I64, I32, F64, F32], false);
        let m = b.let_(I64, Op::Bin(BinKind::Sub, I64, Operand::Const(Const::I64(0)), c));
        let r = b.let_(I64, Op::Bin(BinKind::ShrS, I64, c, Operand::Const(Const::I64(65))));
        let w = b.let_(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: true,
                a: c,
            },
        );
        let fd = b.let_(
            F64,
            Op::Convert {
                from: I64,
                to: F64,
                signed: false,
                a: c,
            },
        );
        let ff = b.let_(
            F32,
            Op::Convert {
                from: I64,
                to: F32,
                signed: true,
                a: c,
            },
        );
        b.emit(Stmt::Return(vec![m.into(), r.into(), w.into(), fd.into(), ff.into()]));
        p.add_func(b.finish());
        cases.push(Case::new(&name, &[], big()));
    }
    (p, cases)
}

#[test]
fn constant_operands_of_every_type_match_the_interpreter_bit_for_bit() {
    let (p, cases) = const_program();
    parity(&p, &cases, &["-O0"], true);
    parity(&p, &cases, &["-O2"], false);
}

const SANITIZE: &[&str] = &[
    "-O1",
    "-fsanitize=undefined,float-cast-overflow,address",
    "-fno-sanitize-recover=all",
];

#[test]
fn constant_operands_are_free_of_undefined_behavior() {
    let (p, cases) = const_program();
    parity(&p, &cases, SANITIZE, false);
}

#[test]
fn the_hand_built_programs_are_free_of_undefined_behavior() {
    use crate::forms::*;
    let mem = mem_program();
    parity(&mem, &[Case::new("mem", &[], big())], SANITIZE, false);
    let ctl = ctl_program();
    let cases: Vec<Case> = [0, 1, 2, 5, 9, 100]
        .map(|n| Case::new("ctl", &[Const::I32(n)], big()))
        .to_vec();
    parity(&ctl, &cases, SANITIZE, false);
}

fn counted_recursion() -> Program {
    let mut p = Program::default();
    let s = p.add_site(Site {
        kinds: vec![bench_rt::TrapKind::Depth, bench_rt::TrapKind::Steps],
        at: bench_ir::SrcSpan::new(0, 0, 1),
        function: "rec".into(),
    });
    let mut b = FuncBuilder::new("rec", &[I32], &[], true);
    let n = b.param(0);
    b.emit(Stmt::Enter(s));
    let more = b.let_(I32, Op::Bin(BinKind::GtS, I32, n.into(), i32c(0)));
    b.if_(more, |b| {
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, n.into(), i32c(1)));
        let st = b.local(I32);
        b.emit(Stmt::Call {
            dsts: vec![st],
            callee: Callee::Func(FuncId(0)),
            args: vec![m.into()],
        });
    });
    b.emit(Stmt::Leave);
    p.add_func(b.finish());
    p
}

/// The interpreter ends a recursion past `MAX_FRAMES` (262,144) frames in a depth trap however large the
/// depth budget; C has no such ceiling and recurses on the host's stack, so a 200,000-deep recursion that
/// the interpreter finishes overflows an 8 MB stack, and a 300,000-deep one that the interpreter ends in a
/// trap would need more than a depth trap to match.
#[test]
#[ignore = "C has no frame ceiling: its depth is the host's stack, a later leaf's to size or to cap"]
fn a_recursion_deep_inside_a_large_depth_budget_ends_in_c_as_the_interpreter_ends_it() {
    let p = counted_recursion();
    let budget = Budget {
        steps: 10_000_000,
        depth: 400_000,
        cells: 10,
    };
    for n in [200_000, 300_000] {
        parity(&p, &[Case::new("rec", &[Const::I32(n)], budget)], &["-O0"], true);
    }
}

/// A function with results that can fall off its end is the verifier's to rule out (the interpreter ends it
/// in an internal error; the emitted C of a status function would return status 0 with zeroed results).
#[test]
fn the_verifier_rules_out_a_function_with_results_that_falls_off_its_end() {
    for status in [false, true] {
        let mut b = FuncBuilder::new("off", &[I32], &[I32], status);
        let n = b.param(0);
        b.if_(n, |b| b.emit(Stmt::Return(vec![i32c(7)])));
        let mut p = Program::default();
        p.add_func(b.finish());
        assert!(!bench_lir::verify::verify(&p).is_empty(), "status {status}");
    }
}
