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

/// A C stack that holds the interpreter's frame ceiling of these small frames, even under the
/// sanitizers' red zones (bench-rt's `NATIVE_STACK_CAP`).
const DEEP_STACK: usize = bench_rt::NATIVE_STACK_CAP;

fn deep(func: &str, n: i32, budget: Budget) -> Case {
    let mut case = Case::new(func, &[Const::I32(n)], budget);
    case.stack = Some(DEEP_STACK);
    case
}

/// The interpreter ends a recursion past `MAX_FRAMES` (262,144) frames in a depth trap however large
/// the depth budget, and C traps at the same frame with the same site and counts: a 200,000-deep
/// recursion finishes, one a frame below the ceiling finishes, and one at it, past it and far past
/// it trap.
#[test]
fn a_recursion_deep_inside_a_large_depth_budget_ends_in_c_as_the_interpreter_ends_it() {
    let p = counted_recursion();
    let budget = Budget {
        steps: 10_000_000,
        depth: 400_000,
        cells: 10,
    };
    let max = bench_lir::MAX_FRAMES as i32;
    // `rec(n)` stacks n + 1 frames.
    let cases = [200_000, max - 1, max, 300_000, 5].map(|n| deep("rec", n, budget));
    let ends: Vec<End> = cases.iter().map(|c| interpret(&p, c).end).collect();
    assert_eq!(ends, [End::Value, End::Value, End::Trap, End::Trap, End::Value]);
    parity(&p, &cases, &["-O0"], true);
}

/// A recursion that never passed an `Enter` has no site: past the ceiling it is an internal error,
/// as in the interpreter.
#[test]
fn an_uncounted_recursion_past_the_frame_ceiling_is_internal() {
    let mut p = Program::default();
    let mut b = FuncBuilder::new("loose", &[I32], &[], false);
    let n = b.param(0);
    let more = b.let_(I32, Op::Bin(BinKind::GtS, I32, n.into(), i32c(0)));
    b.if_(more, |b| {
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, n.into(), i32c(1)));
        b.emit(Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(FuncId(0)),
            args: vec![m.into()],
        });
    });
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
    let case = deep("loose", 300_000, big());
    assert_eq!(interpret(&p, &case).end, End::Internal);
    parity(&p, &[case, deep("loose", 1_000, big())], &["-O0"], true);
}

/// The other half of the interpreter's ceiling, `MAX_STACK_WORDS` locals over all frames: wide
/// frames trap at the same frame in C.
#[test]
fn wide_frames_trap_at_the_interpreters_ceiling_of_local_words() {
    let mut p = counted_recursion();
    // Locals the function never uses still count.
    p.funcs[0].locals.extend(std::iter::repeat_n(I32, 4_000));
    let words = p.funcs[0].locals.len();
    let frames = (bench_lir::interp::MAX_STACK_WORDS / words) as i32;
    let budget = Budget {
        steps: 10_000_000,
        depth: 400_000,
        cells: 10,
    };
    // At -O1 the unused locals cost no C stack, so the default thread's would nearly do; -O0 needs
    // the large one and more, which is why this runs optimized.
    let cases = [frames - 1, frames].map(|n| deep("rec", n, budget));
    let ends: Vec<End> = cases.iter().map(|c| interpret(&p, c).end).collect();
    assert_eq!(ends, [End::Value, End::Trap]);
    parity(&p, &cases, &["-O1"], false);
}

/// The prelude's calls are frames too: a recursion that allocates and drops at every level traps
/// inside the same call of it in C as in the interpreter, whole memory included, for every
/// distance of the deepest level from the ceiling.
#[test]
fn the_frame_ceiling_inside_a_heap_operation_is_the_interpreters() {
    let src = "bench 1\nfn down(n: int) -> int { let s = \"{n}\"\nif n == 0 { return s.chars.count }\nreturn down(n - 1) + 1 }\nfn main(n: int) -> int { return down(n) }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let ir = crate::run_common::lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["main"]).expect("compiles");
    let budget = Budget {
        steps: 100_000_000,
        depth: 400_000,
        cells: 100_000_000,
    };
    let max = bench_lir::MAX_FRAMES as i32;
    let cases: Vec<Case> = (max - 6..=max)
        .map(|n| {
            let mut case = deep("main#1", n, budget);
            case.func = lir
                .funcs
                .iter()
                .find(|f| f.name.starts_with("main#"))
                .unwrap()
                .name
                .clone();
            case
        })
        .collect();
    let ends: Vec<End> = cases.iter().map(|c| interpret(&lir, c).end).collect();
    assert!(ends.contains(&End::Trap) && ends.contains(&End::Value), "{ends:?}");
    parity(&lir, &cases, &["-O1"], false);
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

/// `[u8] == Bytes` compares (`[decide.bytes-lists]`): the tree walker, the IR interpreter and the
/// emitted C agree on the values, at `-O0` and whole memory included.
#[test]
fn bytes_and_u8_lists_compare_in_emitted_c() {
    let src = "bench 1\nfn main() -> (bool, bool, bool) { let a: [u8] = [1, 2, 3]\nlet b = Bytes([1, 2, 3])\nlet c: [u8] = [1, 2, 4]\nreturn (a == b, b == a, a == c) }";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let ir = crate::run_common::lowered(&c, "main").expect("lowers");
    let t = crate::run_common::tree(&c, "main", Vec::new(), big());
    let i = crate::run_common::ir(&c, &ir, "main", Vec::new(), big());
    assert!(
        crate::run_common::agree(&t, &i),
        "{}\n{}",
        crate::run_common::account(&t),
        crate::run_common::account(&i)
    );
    match &t.result {
        Ok(bench_rt::Outcome::Value(bench_rt::Val::Tuple(xs))) => {
            let want: Vec<u64> = xs
                .iter()
                .map(|v| matches!(v, bench_rt::Val::Bool(true)) as u64)
                .collect();
            assert_eq!(want, vec![1, 1, 0], "{:?}", t.result);
        }
        other => panic!("{other:?}"),
    }
    let lir = bench_lir::lower::lower(&ir, &["main"]).expect("compiles");
    let fid = ir.entries.iter().find(|(n, _)| n == "main").expect("main").1;
    let abi = bench_lir::lower::entry_abi(&ir, fid).expect("abi");
    let mut case = Case::new("entry$main", &[], big());
    case.entry = Some((abi.args_size.next_multiple_of(16), abi.result_size));
    let got = interpret(&lir, &case);
    assert_eq!(got.end, End::Value, "{got:?}");
    // The entry writes its results into the result area: the three bools, 1, 1 and 0.
    assert_eq!(got.bytes, vec![1, 1, 0], "{got:?}");
    parity(&lir, &[case], &["-O0"], false);
}
