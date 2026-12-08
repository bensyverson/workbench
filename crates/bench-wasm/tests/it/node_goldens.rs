//! Byte goldens per LIR node kind, written by hand from the wasm binary format: each test builds
//! a one-function program and compares the function's locals and code to the bytes spelled out
//! here. Opcode tables are checked entry by entry, so a wrong opcode names itself.

use crate::common;

use bench_ir::SrcSpan;
use bench_lir::*;
use bench_rt::TrapKind;
use common::*;

const G: [u8; 2] = [0x23, 0x00]; // global.get 0: the run block's address
const END: u8 = 0x0b;
const RET: u8 = 0x0f;
const UNREACHABLE: u8 = 0x00;

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// The sequence a trap at `site` of `kind` (its run-block code) writes, then returns 2 with
/// `zeros` standing for the results.
fn trap(kind: u8, site: u8, zeros: &[u8]) -> Vec<u8> {
    cat(&[
        &G,
        &[0x41, kind, 0x36, 0x02, 0x20],
        &G,
        &[0x41, site, 0x36, 0x02, 0x24],
        &[0x41, 0x02],
        zeros,
        &[RET],
    ])
}

fn site(p: &mut Program) -> SiteId {
    p.add_site(Site {
        kinds: vec![
            TrapKind::Steps,
            TrapKind::Depth,
            TrapKind::Cells,
            TrapKind::Index,
            TrapKind::DivisionByZero,
        ],
        at: SrcSpan::new(0, 0, 1),
        function: "f".into(),
    })
}

/// A status function with `params` and no results holding `stmts`; its program has one site.
fn status_prog(params: &[ScalarTy], stmts: impl FnOnce(&mut FuncBuilder, SiteId)) -> Program {
    let mut p = Program::default();
    let s = site(&mut p);
    let mut b = FuncBuilder::new("f", params, &[], true);
    stmts(&mut b, s);
    p.add_func(b.finish());
    p
}

fn code_of(p: &Program) -> Vec<u8> {
    body(p, 0).code
}

fn one(params: &[ScalarTy], results: &[ScalarTy], op: Op, dst: ScalarTy) -> Program {
    let mut b = FuncBuilder::new("f", params, results, false);
    let d = b.let_(dst, op);
    b.emit(Stmt::Return(vec![d.into()]));
    single(b.finish())
}

/// The bytes of `local.set` of the one local after the parameters: operands, opcode bytes, set.
fn check_op(params: &[ScalarTy], dst: ScalarTy, op: Op, operands: &[u8], opcode: &[u8]) {
    let p = one(params, &[dst], op.clone(), dst);
    let n = params.len() as u8;
    let want = cat(&[operands, opcode, &[0x21, n, 0x20, n, RET, UNREACHABLE, END]]);
    assert_eq!(hex(&code_of(&p)), hex(&want), "{op:?}");
}

fn gets(n: u8) -> Vec<u8> {
    (0..n).flat_map(|i| [0x20, i]).collect()
}

#[test]
fn move_and_constants() {
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    let a = b.let_(I32, Op::Move(l(0)));
    let c0 = b.let_(I32, Op::Move(Const::I32(-1).into()));
    let c1 = b.let_(I64, Op::Move(Const::I64(300).into()));
    let c2 = b.let_(F32, Op::Move(Const::F32(1.5).into()));
    let c3 = b.let_(F64, Op::Move(Const::F64(-2.0).into()));
    let _ = (a, c0, c1, c2, c3);
    let p = single(b.finish());
    let body = body(&p, 0);
    assert_eq!(body.locals, vec![(2, 0x7f), (1, 0x7e), (1, 0x7d), (1, 0x7c)]);
    let want = cat(&[
        &[0x20, 0x00, 0x21, 0x01],
        &[0x41, 0x7f, 0x21, 0x02],
        &[0x42, 0xac, 0x02, 0x21, 0x03],
        &[0x43, 0x00, 0x00, 0xc0, 0x3f, 0x21, 0x04],
        &[0x44, 0, 0, 0, 0, 0, 0, 0, 0xc0, 0x21, 0x05],
        &[END],
    ]);
    assert_eq!(hex(&body.code), hex(&want));
}

#[test]
fn locals_group_by_run_and_params_are_not_locals() {
    let mut b = FuncBuilder::new("f", &[F64, I32], &[], false);
    for t in [I32, I32, I32, F32, I32] {
        b.local(t);
    }
    let body = body(&single(b.finish()), 0);
    assert_eq!(body.locals, vec![(3, 0x7f), (1, 0x7d), (1, 0x7f)]);
    assert_eq!(body.code, [END]);
}

#[test]
fn unary_opcodes() {
    use UnKind::*;
    let table: &[(UnKind, ScalarTy, u8)] = &[
        (Eqz, I32, 0x45),
        (Eqz, I64, 0x50),
        (Clz, I32, 0x67),
        (Ctz, I32, 0x68),
        (Popcnt, I32, 0x69),
        (Clz, I64, 0x79),
        (Ctz, I64, 0x7a),
        (Popcnt, I64, 0x7b),
        (Abs, F32, 0x8b),
        (Neg, F32, 0x8c),
        (Ceil, F32, 0x8d),
        (Floor, F32, 0x8e),
        (Trunc, F32, 0x8f),
        (Nearest, F32, 0x90),
        (Sqrt, F32, 0x91),
        (Abs, F64, 0x99),
        (Neg, F64, 0x9a),
        (Ceil, F64, 0x9b),
        (Floor, F64, 0x9c),
        (Trunc, F64, 0x9d),
        (Nearest, F64, 0x9e),
        (Sqrt, F64, 0x9f),
    ];
    for (k, t, opcode) in table {
        let dst = if *k == Eqz { I32 } else { *t };
        check_op(&[*t], dst, Op::Un(*k, *t, l(0)), &gets(1), &[*opcode]);
    }
}

#[test]
fn binary_opcodes() {
    use BinKind::*;
    let ints: &[(BinKind, u8)] = &[
        (Add, 0x6a),
        (Sub, 0x6b),
        (Mul, 0x6c),
        (DivS, 0x6d),
        (DivU, 0x6e),
        (RemS, 0x6f),
        (RemU, 0x70),
        (And, 0x71),
        (Or, 0x72),
        (Xor, 0x73),
        (Shl, 0x74),
        (ShrS, 0x75),
        (ShrU, 0x76),
        (Rotl, 0x77),
        (Rotr, 0x78),
        (Eq, 0x46),
        (Ne, 0x47),
        (LtS, 0x48),
        (LtU, 0x49),
        (GtS, 0x4a),
        (GtU, 0x4b),
        (LeS, 0x4c),
        (LeU, 0x4d),
        (GeS, 0x4e),
        (GeU, 0x4f),
    ];
    for (k, opcode) in ints {
        check_op(&[I32, I32], I32, Op::Bin(*k, I32, l(0), l(1)), &gets(2), &[*opcode]);
        // The 64-bit forms: arithmetic starts at 0x7c, comparisons at 0x51 (no eqz in between).
        let wide = if k.is_compare() { opcode + 0x0b } else { opcode + 0x12 };
        let dst = if k.is_compare() { I32 } else { I64 };
        check_op(&[I64, I64], dst, Op::Bin(*k, I64, l(0), l(1)), &gets(2), &[wide]);
    }
    let floats: &[(BinKind, u8, u8)] = &[
        (Add, 0x92, 0xa0),
        (Sub, 0x93, 0xa1),
        (Mul, 0x94, 0xa2),
        (Div, 0x95, 0xa3),
        (Min, 0x96, 0xa4),
        (Max, 0x97, 0xa5),
        (Copysign, 0x98, 0xa6),
        (Eq, 0x5b, 0x61),
        (Ne, 0x5c, 0x62),
        (Lt, 0x5d, 0x63),
        (Gt, 0x5e, 0x64),
        (Le, 0x5f, 0x65),
        (Ge, 0x60, 0x66),
    ];
    for (k, o32, o64) in floats {
        let dst = |t| if k.is_compare() { I32 } else { t };
        check_op(&[F32, F32], dst(F32), Op::Bin(*k, F32, l(0), l(1)), &gets(2), &[*o32]);
        check_op(&[F64, F64], dst(F64), Op::Bin(*k, F64, l(0), l(1)), &gets(2), &[*o64]);
    }
}

#[test]
fn convert_and_reinterpret_opcodes() {
    let c = |from, to, signed| Op::Convert {
        from,
        to,
        signed,
        a: l(0),
    };
    // (from, to, signed, opcode bytes): saturating truncations are 0xfc-prefixed.
    let table: &[(ScalarTy, ScalarTy, bool, &[u8])] = &[
        (I64, I32, true, &[0xa7]),
        (I32, I64, true, &[0xac]),
        (I32, I64, false, &[0xad]),
        (F32, I32, true, &[0xfc, 0x00]),
        (F32, I32, false, &[0xfc, 0x01]),
        (F64, I32, true, &[0xfc, 0x02]),
        (F64, I32, false, &[0xfc, 0x03]),
        (F32, I64, true, &[0xfc, 0x04]),
        (F32, I64, false, &[0xfc, 0x05]),
        (F64, I64, true, &[0xfc, 0x06]),
        (F64, I64, false, &[0xfc, 0x07]),
        (I32, F32, true, &[0xb2]),
        (I32, F32, false, &[0xb3]),
        (I64, F32, true, &[0xb4]),
        (I64, F32, false, &[0xb5]),
        (F64, F32, true, &[0xb6]),
        (I32, F64, true, &[0xb7]),
        (I32, F64, false, &[0xb8]),
        (I64, F64, true, &[0xb9]),
        (I64, F64, false, &[0xba]),
        (F32, F64, true, &[0xbb]),
    ];
    for (from, to, signed, opcode) in table {
        check_op(&[*from], *to, c(*from, *to, *signed), &gets(1), opcode);
    }
    let r = |from, to, opcode: u8| {
        check_op(&[from], to, Op::Reinterpret { from, a: l(0) }, &gets(1), &[opcode]);
    };
    r(F32, I32, 0xbc);
    r(F64, I64, 0xbd);
    r(I32, F32, 0xbe);
    r(I64, F64, 0xbf);
}

#[test]
fn select_takes_its_operands_then_the_condition() {
    let op = Op::Select {
        cond: l(2),
        a: l(0),
        b: l(1),
    };
    check_op(&[F64, F64, I32], F64, op, &[0x20, 0, 0x20, 1, 0x20, 2], &[0x1b]);
}

#[test]
fn loads_and_stores_carry_natural_alignment_and_the_offset() {
    let table: &[(Mem, u8, u8, u8)] = &[
        // mem, load opcode, store opcode, log2 alignment
        (Mem::I8S, 0x2c, 0x3a, 0),
        (Mem::I8U, 0x2d, 0x3a, 0),
        (Mem::I16S, 0x2e, 0x3b, 1),
        (Mem::I16U, 0x2f, 0x3b, 1),
        (Mem::I32, 0x28, 0x36, 2),
        (Mem::I64, 0x29, 0x37, 3),
        (Mem::F32, 0x2a, 0x38, 2),
        (Mem::F64, 0x2b, 0x39, 3),
    ];
    for (mem, load, store, align) in table {
        let op = Op::Load {
            mem: *mem,
            addr: l(0),
            offset: 300,
        };
        check_op(&[I32], mem.ty(), op, &gets(1), &[*load, *align, 0xac, 0x02]);
        let mut b = FuncBuilder::new("f", &[I32, mem.ty()], &[], false);
        b.emit(Stmt::Store {
            mem: *mem,
            addr: l(0),
            offset: 4,
            value: l(1),
        });
        let want = [0x20, 0, 0x20, 1, *store, *align, 4, END];
        assert_eq!(code_of(&single(b.finish())), want, "{mem:?}");
    }
}

#[test]
fn copy_and_fill_are_the_bulk_memory_instructions() {
    let mut b = FuncBuilder::new("f", &[I32, I32, I32], &[], false);
    b.emit(Stmt::Copy {
        dst: l(0),
        src: l(1),
        len: l(2),
    });
    b.emit(Stmt::Fill {
        dst: l(0),
        byte: Const::I32(7).into(),
        len: l(2),
    });
    let want = [
        &[0x20, 0, 0x20, 1, 0x20, 2, 0xfc, 0x0a, 0x00, 0x00][..],
        &[0x20, 0, 0x41, 7, 0x20, 2, 0xfc, 0x0b, 0x00],
        &[END],
    ]
    .concat();
    assert_eq!(code_of(&single(b.finish())), want);
}

#[test]
fn run_block_is_a_global_get() {
    let mut b = FuncBuilder::new("f", &[], &[], false);
    b.let_(I32, Op::RunBlock);
    assert_eq!(code_of(&single(b.finish())), [0x23, 0x00, 0x21, 0x00, END]);
}

#[test]
fn block_loop_and_branches_become_relative_depths() {
    // block L0 { loop L1 { br_if L0 (l0); br L1 } }
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    b.block(|b, l0| {
        b.loop_(|b, l1| {
            b.emit(Stmt::BrIf { cond: l(0), label: l0 });
            b.emit(Stmt::Br(l1));
        });
    });
    let want = [0x02, 0x40, 0x03, 0x40, 0x20, 0, 0x0d, 1, 0x0c, 0, END, END, END];
    assert_eq!(code_of(&single(b.finish())), want);
}

#[test]
fn an_if_counts_as_a_level_and_an_empty_else_is_kept() {
    // block L0 { if l0 { br L0 } else { } ; if l0 { } }
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    b.block(|b, l0| {
        b.if_else(l(0), |b| b.emit(Stmt::Br(l0)), |_| {});
        b.if_(l(0), |_| {});
    });
    let want = [
        0x02, 0x40, // block
        0x20, 0, 0x04, 0x40, 0x0c, 1, 0x05, END, // if (br 1) else end
        0x20, 0, 0x04, 0x40, END, // if end
        END, END,
    ];
    assert_eq!(code_of(&single(b.finish())), want);
}

#[test]
fn br_table_lists_depths_and_a_default() {
    // block L0 { block L1 { br_table [L1, L0] default L0 on l0 } }
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    b.block(|b, l0| {
        b.block(|b, l1| {
            b.emit(Stmt::BrTable {
                index: l(0),
                labels: vec![l1, l0],
                default: l0,
            });
        });
    });
    let want = [0x02, 0x40, 0x02, 0x40, 0x20, 0, 0x0e, 2, 0, 1, 1, END, END, END];
    assert_eq!(code_of(&single(b.finish())), want);
}

#[test]
fn return_and_fail_put_the_status_first() {
    let mut p = Program::default();
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    b.if_(l(0), |b| b.emit(Stmt::Fail(vec![l(0)])));
    b.emit(Stmt::Return(vec![Const::I32(5).into()]));
    p.add_func(b.finish());
    let want = [
        &[0x20, 0, 0x04, 0x40, 0x41, 1, 0x20, 0, RET, END][..],
        &[0x41, 0, 0x41, 5, RET],
        &[UNREACHABLE, END],
    ]
    .concat();
    assert_eq!(code_of(&p), want);
}

#[test]
fn a_function_with_results_ends_in_unreachable_and_a_status_function_without_returns_ok() {
    // An if whose arms both return: the body cannot fall off, but wasm needs the unreachable.
    let mut b = FuncBuilder::new("f", &[I32], &[I32], false);
    b.if_else(
        l(0),
        |b| b.emit(Stmt::Return(vec![l(0)])),
        |b| b.emit(Stmt::Return(vec![Const::I32(0).into()])),
    );
    let want = [
        0x20,
        0,
        0x04,
        0x40,
        0x20,
        0,
        RET,
        0x05,
        0x41,
        0,
        RET,
        END,
        UNREACHABLE,
        END,
    ];
    assert_eq!(code_of(&single(b.finish())), want);
    // A status function with no results that falls off its end returns status 0.
    let b = FuncBuilder::new("g", &[], &[], true);
    assert_eq!(code_of(&single(b.finish())), [0x41, 0x00, END]);
}

#[test]
fn calls_set_their_results_last_to_first_and_offset_by_the_imports() {
    let mut p = Program::default();
    let imp = p.add_import(Import {
        module: "env".into(),
        name: "bm_pair".into(),
        params: vec![I32],
        results: vec![I32, F64],
        status: false,
    });
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    let (x, y, z) = (b.local(I32), b.local(I32), b.local(F64));
    b.emit(Stmt::Call {
        dsts: vec![x, y],
        callee: Callee::Func(FuncId(1)),
        args: vec![l(0), Const::I32(9).into()],
    });
    b.emit(Stmt::Call {
        dsts: vec![y, z],
        callee: Callee::Import(imp),
        args: vec![l(0)],
    });
    p.add_func(b.finish());
    let mut b = FuncBuilder::new("callee", &[I32, I32], &[I32, I32], false);
    b.emit(Stmt::Return(vec![l(1), l(0)]));
    p.add_func(b.finish());
    let want = [
        &[0x20, 0, 0x41, 9, 0x10, 2, 0x21, 2, 0x21, 1][..], // function 1 is index 2 after the import
        &[0x20, 0, 0x10, 0, 0x21, 3, 0x21, 2],              // import 0 is index 0
        &[END],
    ]
    .concat();
    assert_eq!(code_of(&p), want);
}

#[test]
fn a_status_callee_that_trapped_returns_2_at_once() {
    let mut p = Program::default();
    let mut b = FuncBuilder::new("callee", &[], &[F64], true);
    b.emit(Stmt::Return(vec![Const::F64(1.0).into()]));
    p.add_func(b.finish());
    // The caller has results (i32, f64): the early return gives status 2 and two zeros.
    let mut b = FuncBuilder::new("f", &[], &[I32, F64], true);
    let (st, r) = (b.local(I32), b.local(F64));
    b.emit(Stmt::Call {
        dsts: vec![st, r],
        callee: Callee::Func(FuncId(0)),
        args: vec![],
    });
    b.emit(Stmt::Return(vec![l(0), l(1)]));
    p.add_func(b.finish());
    let want = [
        &[0x10, 0, 0x21, 1, 0x21, 0][..],
        &[0x20, 0, 0x41, 2, 0x46, 0x04, 0x40],
        &[0x41, 2, 0x41, 0, 0x44, 0, 0, 0, 0, 0, 0, 0, 0, RET, END],
        &[0x41, 0, 0x20, 0, 0x20, 1, RET, UNREACHABLE, END],
    ]
    .concat();
    assert_eq!(code_of_n(&p, 1), want);
}

fn code_of_n(p: &Program, i: usize) -> Vec<u8> {
    body(p, i).code
}

#[test]
fn tick_decrements_the_steps_traps_when_it_was_zero_and_beats_on_a_multiple() {
    let p = status_prog(&[], |b, s| b.emit(Stmt::Tick(s)));
    let b = body(&p, 0);
    // Scratch locals after the (zero) LIR ones: two i64 and one i32.
    assert_eq!(b.locals, vec![(2, 0x7e), (1, 0x7f)]);
    let want = cat(&[
        &G,
        &[0x29, 3, 0, 0x21, 0], // a = i64.load 0
        &G,
        &[0x20, 0, 0x42, 1, 0x7d, 0x37, 3, 0], // store a - 1
        &[0x20, 0, 0x50, 0x04, 0x40],          // if a == 0
        &trap(7, 0, &[]),
        &[END],
        // if a & (BEAT_STEPS - 1) == 0, call the heartbeat (the program's one function import, index 0)
        &[0x20, 0, 0x42, 0xff, 0xff, 0x03, 0x83, 0x50, 0x04, 0x40, 0x10, 0, END],
        &[0x41, 0, END],
    ]);
    assert_eq!(hex(&b.code), hex(&want));
}

#[test]
fn enter_traps_at_the_limit_raises_the_depth_and_keeps_the_peak_and_leave_lowers_it() {
    let p = status_prog(&[I32], |b, s| {
        b.emit(Stmt::Enter(s));
        b.emit(Stmt::Leave);
    });
    // One LIR local, so the scratch ones are l1 (i64), l2 (i64), l3 (i32).
    let want = cat(&[
        &G,
        &[0x28, 2, 0x10, 0x21, 3], // c = depth
        &[0x20, 3],
        &G,
        &[0x28, 2, 0x18, 0x4f, 0x04, 0x40], // if depth >=u limit
        &trap(8, 0, &[]),
        &[END],
        &G,
        &[0x20, 3, 0x41, 1, 0x6a, 0x36, 2, 0x10], // depth = c + 1
        &[0x20, 3, 0x41, 1, 0x6a],
        &G,
        &[0x28, 2, 0x14, 0x4b, 0x04, 0x40], // if c + 1 >u peak
        &G,
        &[0x20, 3, 0x41, 1, 0x6a, 0x36, 2, 0x14],
        &[END],
        &G,
        &G,
        &[0x28, 2, 0x10, 0x41, 1, 0x6b, 0x36, 2, 0x10], // leave: depth = depth - 1
        &[0x41, 0, END],
    ]);
    assert_eq!(hex(&code_of(&p)), hex(&want));
}

/// `charge_now`: the cells counted from `B` (local 1) then compared, as one block of bytes.
fn charge_now(site_kind: u8, site: u8) -> Vec<u8> {
    cat(&[
        &G,
        &[0x29, 3, 8, 0x21, 0], // a = cells left
        &G,
        &[0x20, 0, 0x20, 1, 0x7d, 0x37, 3, 8], // cells left = a - b
        &[0x20, 1, 0x20, 0, 0x56, 0x04, 0x40], // if b >u a
        &trap(site_kind, site, &[]),
        &[END],
    ])
}

#[test]
fn charge_adds_to_an_open_hold_else_counts_now() {
    let p = status_prog(&[I32], |b, s| b.emit(Stmt::Charge { n: l(0), site: s }));
    // Scratch: a = l1, b = l2 (i64), c = l3 (i32).
    let counted = cat(&[
        &[0x20, 0, 0xad, 0x21, 2], // b = n (unsigned)
        &[0x23, 0, 0x29, 3, 8, 0x21, 1],
        &[0x23, 0, 0x20, 1, 0x20, 2, 0x7d, 0x37, 3, 8],
        &[0x20, 2, 0x20, 1, 0x56, 0x04, 0x40],
        &trap(9, 0, &[]),
        &[END],
    ]);
    let held = cat(&[
        &G,
        &[0x20, 3, 0xad, 0x20, 0, 0xad, 0x7c, 0x21, 1], // a = held + n
        &[0x42, 0xff, 0xff, 0xff, 0xff, 0x07, 0x20, 1, 0x20, 1],
        &[0x42, 0xff, 0xff, 0xff, 0xff, 0x07, 0x56, 0x1b, 0xa7, 0x36, 2, 0x1c],
    ]);
    // The store address (the run block) is pushed before the sum: the sequence above starts with G.
    let want = cat(&[
        &G,
        &[0x28, 2, 0x1c, 0x21, 3, 0x20, 3, 0x41, 0, 0x4e, 0x04, 0x40],
        &held,
        &[0x05],
        &counted,
        &[END, 0x41, 0, END],
    ]);
    assert_eq!(hex(&code_of(&p)), hex(&want));
}

#[test]
fn reserve_traps_when_n_is_more_than_the_cells_left_and_counts_nothing() {
    let p = status_prog(&[I32], |b, s| b.emit(Stmt::Reserve { n: l(0), site: s }));
    let want = cat(&[
        &G,
        &[0x29, 3, 8, 0x21, 1],
        &[0x20, 0, 0xad, 0x20, 1, 0x56, 0x04, 0x40],
        &trap(9, 0, &[]),
        &[END, 0x41, 0, END],
    ]);
    assert_eq!(hex(&code_of(&p)), hex(&want));
}

#[test]
fn hold_opens_and_settle_charges_what_was_held() {
    let p = status_prog(&[], |b, _| b.emit(Stmt::Hold));
    assert_eq!(
        hex(&code_of(&p)),
        hex(&cat(&[&G, &[0x41, 0, 0x36, 2, 0x1c, 0x41, 0, END]]))
    );
    let p = status_prog(&[], |b, s| b.emit(Stmt::Settle(s)));
    // Scratch: a = l0, b = l1 (i64), c = l2 (i32).
    let want = cat(&[
        &G,
        &[0x28, 2, 0x1c, 0x21, 2], // c = held
        &G,
        &[0x41, 0x7f, 0x36, 2, 0x1c],                                     // held = -1
        &[0x20, 2, 0x41, 0, 0x20, 2, 0x41, 0, 0x4a, 0x1b, 0xad, 0x21, 1], // b = max(c, 0) unsigned
        &charge_now(9, 0),
        &[0x41, 0, END],
    ]);
    assert_eq!(hex(&code_of(&p)), hex(&want));
}

#[test]
fn trap_if_names_its_kind_and_site() {
    let p = status_prog(&[I32], |b, s| {
        b.emit(Stmt::TrapIf {
            cond: l(0),
            kind: TrapKind::DivisionByZero,
            site: s,
        });
    });
    let want = cat(&[&[0x20, 0, 0x04, 0x40], &trap(3, 0, &[]), &[END, 0x41, 0, END]]);
    assert_eq!(hex(&code_of(&p)), hex(&want));
}

#[test]
fn a_site_number_past_127_takes_two_bytes() {
    let mut p = status_prog(&[I32], |_, _| {});
    for _ in 0..200 {
        site(&mut p);
    }
    let mut b = FuncBuilder::new("g", &[I32], &[], true);
    b.emit(Stmt::TrapIf {
        cond: l(0),
        kind: TrapKind::Index,
        site: SiteId(150),
    });
    p.add_func(b.finish());
    let c = code_of_n(&p, 1);
    assert!(hex(&c).contains("41 96 01 36 02 24"), "{}", hex(&c));
}

#[test]
fn heap_statements_call_the_prelude() {
    use bench_ir::TypeId;
    let mut p = Program {
        heaps: vec![Heap {
            ty: TypeId(0),
            kind: HeapKind::Box {
                at: 8,
                size: 24,
                value: Shape::Fields(vec![]),
            },
        }],
        ..Program::default()
    };
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    let d = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: d,
        size: Const::I32(32).into(),
    });
    b.emit(Stmt::Dup(l(0)));
    b.emit(Stmt::Drop {
        value: l(0),
        heap: HeapId(0),
    });
    b.emit(Stmt::Unique {
        dst: d,
        value: l(0),
        heap: HeapId(0),
    });
    p.add_func(b.finish());
    add_prelude(&mut p).unwrap();
    let rt = p.runtime.clone().unwrap();
    // One import (rt_chunk): function index = import count + function id.
    let ix = |f: FuncId| (f.0 + 1) as u8;
    let want = [
        &[0x41, 32, 0x10, ix(rt.alloc), 0x21, 1][..],
        &[0x20, 0, 0x10, ix(rt.dup)],
        &[0x20, 0, 0x41, 0, 0x10, ix(rt.drop)],
        &[0x20, 0, 0x10, ix(rt.unique[0]), 0x21, 1],
        &[END],
    ]
    .concat();
    assert_eq!(hex(&code_of(&p)), hex(&want));
}
