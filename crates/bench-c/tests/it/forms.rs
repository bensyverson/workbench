//! Every statement and operation of the LIR as emitted C, held to the interpreter: values, how the run
//! ended, the trap record, steps, cells and depth, live blocks, and the whole memory. Hand-built programs, one
//! per family of forms, each also checked at `-O1` (and with `-DBOUNDS` where it makes sense).

use crate::harness::*;
use bench_lir::*;
use bench_rt::{Budget, TrapKind};

use ScalarTy::{F32, F64, I32, I64};

fn big() -> Budget {
    Budget {
        steps: 100_000,
        depth: 50,
        cells: 100_000,
    }
}

fn l(k: u32) -> Operand {
    Operand::Local(LocalId(k))
}

fn site(p: &mut Program, kinds: &[TrapKind], function: &str) -> SiteId {
    p.add_site(Site {
        kinds: kinds.to_vec(),
        at: bench_ir::SrcSpan::new(0, 3, 9),
        function: function.to_string(),
    })
}

fn prog(funcs: Vec<Func>) -> Program {
    let mut p = Program::default();
    for f in funcs {
        p.add_func(f);
    }
    p
}

/// Run `case` under the interpreter and C at -O0 exactly, and at -O1 and with bounds checks.
fn check(p: &Program, cases: &[Case]) {
    parity(p, cases, &["-O0"], true);
    parity(p, cases, &["-O1"], false);
    parity(p, cases, &["-O0", "-DBOUNDS"], true);
}

pub fn ctl_program() -> Program {
    // sum of 1..=n by a loop; a block leaves early past 50; br_table picks among three; select clamps
    let mut b = FuncBuilder::new("ctl", &[I32], &[I32, I32, I32], false);
    let (i, sum, cond, pick, clamp) = (b.local(I32), b.local(I32), b.local(I32), b.local(I32), b.local(I32));
    b.block(|b, out| {
        b.loop_(|b, top| {
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
            b.set(cond, Op::Bin(BinKind::GtU, I32, i.into(), l(0)));
            b.emit(Stmt::BrIf {
                cond: cond.into(),
                label: out,
            });
            b.set(sum, Op::Bin(BinKind::Add, I32, sum.into(), i.into()));
            b.set(cond, Op::Bin(BinKind::GeU, I32, sum.into(), i32c(50)));
            b.emit(Stmt::BrIf {
                cond: cond.into(),
                label: out,
            });
            b.emit(Stmt::Br(top));
        });
    });
    b.block(|b, l2| {
        b.block(|b, l1| {
            b.block(|b, l0| {
                b.emit(Stmt::BrTable {
                    index: l(0),
                    labels: vec![l0, l1],
                    default: l2,
                });
            });
            b.set(pick, Op::Move(i32c(10)));
            b.emit(Stmt::Br(l2));
        });
        b.set(pick, Op::Move(i32c(20)));
    });
    b.if_else(
        sum,
        |b| {
            b.set(
                clamp,
                Op::Select {
                    cond: l(0),
                    a: sum.into(),
                    b: i32c(7),
                },
            )
        },
        |b| b.set(clamp, Op::Move(i32c(99))),
    );
    b.emit(Stmt::Return(vec![sum.into(), pick.into(), clamp.into()]));
    prog(vec![b.finish()])
}

#[test]
fn control_flow_loops_blocks_if_select_and_br_table() {
    let p = ctl_program();
    let cases: Vec<Case> = [0, 1, 2, 5, 9, 100]
        .map(|n| Case::new("ctl", &[Const::I32(n)], big()))
        .to_vec();
    check(&p, &cases);
}

pub fn mem_program() -> Program {
    let mut p = Program::default();
    let chunk = p.add_import(Import {
        module: "env".into(),
        name: "rt_chunk".into(),
        params: vec![I32],
        results: vec![I32],
    });
    let mut b = FuncBuilder::new("mem", &[], &[I32, I32, I32, I32, I64, F64, F32, I32, I32, I32], false);
    let q = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![q],
        callee: Callee::Import(chunk),
        args: vec![i32c(100)],
    });
    let st = |b: &mut FuncBuilder, mem: Mem, off: u32, v: Const| {
        b.emit(Stmt::Store {
            mem,
            addr: q.into(),
            offset: off,
            value: v.into(),
        })
    };
    st(&mut b, Mem::I8S, 0, Const::I32(-1));
    st(&mut b, Mem::I16S, 2, Const::I32(-2));
    st(&mut b, Mem::I32, 4, Const::I32(-3));
    st(&mut b, Mem::I64, 8, Const::I64(-5));
    st(&mut b, Mem::F64, 16, Const::F64(-2.5));
    st(&mut b, Mem::F32, 24, Const::F32(1.5));
    let ld = |b: &mut FuncBuilder, mem: Mem, off: u32| {
        b.let_(
            mem.ty(),
            Op::Load {
                mem,
                addr: q.into(),
                offset: off,
            },
        )
    };
    let outs = [
        ld(&mut b, Mem::I8S, 0),
        ld(&mut b, Mem::I8U, 0),
        ld(&mut b, Mem::I16S, 2),
        ld(&mut b, Mem::I16U, 2),
        ld(&mut b, Mem::I64, 8),
        ld(&mut b, Mem::F64, 16),
        ld(&mut b, Mem::F32, 24),
    ];
    // overlapping copy forward then back, and a fill
    let (d1, s0, d2) = (
        b.let_(I32, Op::Bin(BinKind::Add, I32, q.into(), i32c(1))),
        b.let_(I32, Op::Bin(BinKind::Add, I32, q.into(), i32c(0))),
        b.let_(I32, Op::Bin(BinKind::Add, I32, q.into(), i32c(40))),
    );
    b.emit(Stmt::Copy {
        dst: d1.into(),
        src: s0.into(),
        len: i32c(8),
    });
    b.emit(Stmt::Fill {
        dst: d2.into(),
        byte: i32c(0x1ab),
        len: i32c(3),
    });
    let g = ld(&mut b, Mem::I32, 1);
    let h = ld(&mut b, Mem::I32, 5);
    let k = ld(&mut b, Mem::I32, 40);
    let mut ret: Vec<Operand> = outs.map(Operand::from).to_vec();
    ret.extend([Operand::from(g), Operand::from(h), Operand::from(k)]);
    b.emit(Stmt::Return(ret));
    p.add_func(b.finish());
    p
}

#[test]
fn memory_widths_copy_fill_and_the_chunk_import() {
    let p = mem_program();
    check(&p, &[Case::new("mem", &[], big())]);
}

fn op_values(ty: ScalarTy) -> Const {
    match ty {
        I32 => Const::I32(-7),
        I64 => Const::I64(-7),
        F32 => Const::F32(-7.5),
        F64 => Const::F64(-7.5),
    }
}

pub fn conv_program() -> Program {
    let mut b = FuncBuilder::new(
        "conv",
        &[I32, I64, F32, F64],
        &[F32, I32, F64, I64, I32, I64, F64, F32, I32, F32, I32],
        false,
    );
    let (a, c, f, d) = (b.param(0), b.param(1), b.param(2), b.param(3));
    let outs = vec![
        b.let_(F32, Op::Reinterpret { from: I32, a: a.into() }),
        b.let_(I32, Op::Reinterpret { from: F32, a: f.into() }),
        b.let_(F64, Op::Reinterpret { from: I64, a: c.into() }),
        b.let_(I64, Op::Reinterpret { from: F64, a: d.into() }),
        b.let_(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: true,
                a: c.into(),
            },
        ),
        b.let_(
            I64,
            Op::Convert {
                from: I32,
                to: I64,
                signed: true,
                a: a.into(),
            },
        ),
        b.let_(
            F64,
            Op::Convert {
                from: I32,
                to: F64,
                signed: false,
                a: a.into(),
            },
        ),
        b.let_(
            F32,
            Op::Convert {
                from: F64,
                to: F32,
                signed: true,
                a: d.into(),
            },
        ),
        b.let_(
            I32,
            Op::Convert {
                from: F32,
                to: I32,
                signed: false,
                a: f.into(),
            },
        ),
        b.let_(
            F32,
            Op::Convert {
                from: I64,
                to: F32,
                signed: false,
                a: c.into(),
            },
        ),
        b.let_(
            I32,
            Op::Select {
                cond: a.into(),
                a: a.into(),
                b: i32c(3),
            },
        ),
    ];
    b.emit(Stmt::Return(outs.into_iter().map(Operand::from).collect()));
    prog(vec![b.finish()])
}

#[test]
fn reinterpret_select_and_conversions_of_every_type() {
    let p = conv_program();
    let cases: Vec<Case> = [
        [
            Const::I32(-1),
            Const::I64(i64::MIN),
            Const::F32(f32::NAN),
            Const::F64(1e300),
        ],
        [Const::I32(0), Const::I64(5), Const::F32(-3.75), Const::F64(-0.0)],
        [
            Const::I32(0x4000_0000),
            Const::I64(-1),
            Const::F32(3e9),
            Const::F64(f64::from_bits(0x7ff0_0000_0000_0001)),
        ],
        [op_values(I32), op_values(I64), op_values(F32), op_values(F64)],
    ]
    .iter()
    .map(|args| Case::new("conv", args, big()))
    .collect();
    check(&p, &cases);
}

pub fn budget_program() -> Program {
    let mut p = Program::default();
    let s_steps = site(&mut p, &[TrapKind::Steps], "spin");
    let s_depth = site(&mut p, &[TrapKind::Depth], "down");
    let s_cells = site(&mut p, &[TrapKind::Cells], "cells");
    let s_idx = site(&mut p, &[TrapKind::Index], "idx");
    // spin(n): ticks n times
    let mut b = FuncBuilder::new("spin", &[I32], &[I32], true);
    let i = b.local(I32);
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeU, I32, i.into(), l(0)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            b.emit(Stmt::Tick(s_steps));
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Return(vec![i.into()]));
    let spin = p.add_func(b.finish());
    // down(n): Enter, recurse n times, Leave
    let mut b = FuncBuilder::new("down", &[I32], &[I32], true);
    let r = b.local(I32);
    let st = b.local(I32);
    b.emit(Stmt::Enter(s_depth));
    b.if_(l(0), |b| {
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, l(0), i32c(1)));
        b.emit(Stmt::Call {
            dsts: vec![st, r],
            callee: Callee::Func(FuncId(1)),
            args: vec![m.into()],
        });
    });
    b.emit(Stmt::Leave);
    b.emit(Stmt::Return(vec![r.into()]));
    let down = p.add_func(b.finish());
    assert_eq!(down, FuncId(1));
    // cells(n, m, k): hold, charge n, charge m, settle, reserve k, charge n
    let mut b = FuncBuilder::new("cells", &[I32, I32, I32], &[I32], true);
    b.emit(Stmt::Hold);
    b.emit(Stmt::Charge { n: l(0), site: s_cells });
    b.emit(Stmt::Charge { n: l(1), site: s_cells });
    b.emit(Stmt::Settle(s_cells));
    b.emit(Stmt::Reserve { n: l(2), site: s_cells });
    b.emit(Stmt::Charge { n: l(0), site: s_cells });
    b.emit(Stmt::Return(vec![l(0)]));
    p.add_func(b.finish());
    // idx(i, n): trap index when i >= n, else fail with i when i == 3, else return i
    let mut b = FuncBuilder::new("idx", &[I32, I32], &[I32], true);
    let over = b.let_(I32, Op::Bin(BinKind::GeU, I32, l(0), l(1)));
    b.emit(Stmt::TrapIf {
        cond: over.into(),
        kind: TrapKind::Index,
        site: s_idx,
    });
    let three = b.let_(I32, Op::Bin(BinKind::Eq, I32, l(0), i32c(3)));
    b.if_(three, |b| b.emit(Stmt::Fail(vec![l(0)])));
    b.emit(Stmt::Return(vec![l(0)]));
    p.add_func(b.finish());
    // outer(i, n): calls idx and passes a trap up, a failure into its own result
    let mut b = FuncBuilder::new("outer", &[I32, I32], &[I32], true);
    let (st, v) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![st, v],
        callee: Callee::Func(FuncId(3)),
        args: vec![l(0), l(1)],
    });
    b.emit(Stmt::Return(vec![st.into()]));
    p.add_func(b.finish());
    let _ = spin;
    p
}

#[test]
fn budgets_ticks_depth_cells_holds_reserves_and_trap_ifs() {
    let p = budget_program();

    let mut cases = Vec::new();
    for (n, budget) in [
        (10, big()),
        (10, Budget { steps: 4, ..big() }),
        (10, Budget { steps: 10, ..big() }),
    ] {
        cases.push(Case::new("spin", &[Const::I32(n)], budget));
    }
    for (n, depth) in [(0, 50), (5, 50), (5, 3), (5, 6), (5, 5)] {
        cases.push(Case::new("down", &[Const::I32(n)], Budget { depth, ..big() }));
    }
    for (a, b, k, cells) in [
        (3, 4, 5, 100),
        (3, 4, 5, 6),
        (3, 4, 5, 7),
        (3, 4, 5, 11),
        (3, 4, 200, 100),
        (3, 4, 94, 100),
    ] {
        let args = [Const::I32(a), Const::I32(b), Const::I32(k)];
        cases.push(Case::new("cells", &args, Budget { cells, ..big() }));
    }
    for i in [0, 3, 4, 9] {
        cases.push(Case::new("idx", &[Const::I32(i), Const::I32(5)], big()));
        cases.push(Case::new("outer", &[Const::I32(i), Const::I32(5)], big()));
    }
    check(&p, &cases);
}

fn plain_box() -> Heap {
    Heap {
        ty: bench_ir::TypeId(0),
        kind: HeapKind::Box {
            at: 8,
            size: 24,
            value: Shape::Fields(vec![]),
        },
    }
}

#[test]
fn heap_statements_alloc_dup_drop_unique_through_the_prelude() {
    let mut b = FuncBuilder::new("heap", &[], &[I32, I32, I32], false);
    let (p, q, count) = (b.local(I32), b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc { dst: p, size: i32c(32) });
    b.emit(Stmt::Store {
        mem: Mem::I32,
        addr: p.into(),
        offset: 8,
        value: i32c(77),
    });
    b.emit(Stmt::Dup(p.into()));
    // two holders: unique copies, p keeps one count
    b.emit(Stmt::Unique {
        dst: q,
        value: p.into(),
        heap: HeapId(0),
    });
    b.set(
        count,
        Op::Load {
            mem: Mem::I32,
            addr: p.into(),
            offset: 0,
        },
    );
    let v = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: q.into(),
            offset: 8,
        },
    );
    b.emit(Stmt::Drop {
        value: p.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Drop {
        value: q.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![count.into(), v.into(), q.into()]));
    let mut prog = prog(vec![b.finish()]);
    prog.heaps = vec![plain_box()];
    add_prelude(&mut prog).unwrap();
    check(&prog, &[Case::new("heap", &[], big())]);
    // the same, with the fast paths written in place
    let mut inlined = prog.clone();
    pass::run(&mut inlined, &[pass::INLINE_RC]);
    check(&inlined, &[Case::new("heap", &[], big())]);
}

#[test]
fn bounds_mode_turns_a_bad_access_or_division_into_an_internal_error() {
    let mut b = FuncBuilder::new("oob", &[I32], &[I32], false);
    let v = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: l(0),
            offset: 0,
        },
    );
    b.emit(Stmt::Return(vec![v.into()]));
    let mut d = FuncBuilder::new("div", &[I32, I32], &[I32], false);
    let q = d.let_(I32, Op::Bin(BinKind::DivS, I32, l(0), l(1)));
    d.emit(Stmt::Return(vec![q.into()]));
    let p = prog(vec![b.finish(), d.finish()]);
    let mut cases = Vec::new();
    for addr in [0, 8, 15, 16, 4096, 0xffff_fff0u32 as i32] {
        cases.push(Case::new("oob", &[Const::I32(addr)], big()));
    }
    for (a, b) in [(7, 2), (7, 0), (i32::MIN, -1), (-9, 4)] {
        cases.push(Case::new("div", &[Const::I32(a), Const::I32(b)], big()));
    }
    parity(&p, &cases, &["-O0", "-DBOUNDS"], true);
}

#[test]
fn a_chunk_past_the_memory_limit_is_refused_with_0_in_c_as_in_the_interpreter() {
    let mut p = Program::default();
    let chunk = p.add_import(Import {
        module: "env".into(),
        name: "rt_chunk".into(),
        params: vec![I32],
        results: vec![I32],
    });
    let mut b = FuncBuilder::new("grab", &[I32], &[I32], false);
    let q = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![q],
        callee: Callee::Import(chunk),
        args: vec![l(0)],
    });
    b.emit(Stmt::Return(vec![q.into()]));
    p.add_func(b.finish());
    let cases: Vec<Case> = [(100, 1 << 20), (2 << 20, 1 << 20)]
        .map(|(n, limit)| {
            let mut case = Case::new("grab", &[Const::I32(n)], big());
            case.limit = limit;
            case
        })
        .to_vec();
    parity(&p, &cases, &["-O0"], true);
}

pub fn math_program() -> Program {
    let mut p = Program::default();
    let names = ["sin", "pow", "hypot3", "fmod", "roundHalfEven", "atan2"];
    let arity = [1, 2, 3, 2, 1, 2];
    let ids: Vec<ImportId> = names
        .iter()
        .zip(arity)
        .map(|(n, a)| {
            p.add_import(Import {
                module: "env".into(),
                name: n.to_string(),
                params: vec![F64; a],
                results: vec![F64],
            })
        })
        .collect();
    let mut b = FuncBuilder::new("m", &[F64, F64, F64], &[F64; 6], false);
    let mut outs = Vec::new();
    for (id, a) in ids.iter().zip(arity) {
        let d = b.local(F64);
        b.emit(Stmt::Call {
            dsts: vec![d],
            callee: Callee::Import(*id),
            args: (0..a as u32).map(l).collect(),
        });
        outs.push(Operand::from(d));
    }
    b.emit(Stmt::Return(outs));
    p.add_func(b.finish());
    p
}

#[test]
fn math_imports_call_the_c_library() {
    let p = math_program();
    let em = bench_c::emit(&p, &bench_c::Options::default()).unwrap();
    assert_eq!(
        em.math,
        [
            "bm_atan2",
            "bm_fmod",
            "bm_hypot3",
            "bm_pow",
            "bm_round_half_even",
            "bm_sin"
        ]
    );
    let case = Case::new("m", &[Const::F64(0.7), Const::F64(2.5), Const::F64(-4.0)], big());
    let f = p.find_func("m").unwrap();
    let want = Machine::new(&p).run(f, &case.args, big(), &mut MathHost);
    let Ok(Returned::Value(want)) = want.result else {
        panic!("{want:?}")
    };
    for cc in crate::cc::compilers() {
        let got = run_c(&p, std::slice::from_ref(&case), &cc, &["-O1"]).unwrap();
        let want_bits: Vec<u64> = want.iter().map(|c| ops::to_bits(*c)).collect();
        assert_eq!(got[0].values, want_bits, "{}", cc.name);
    }
}

#[test]
fn an_import_with_no_c_library_is_refused_by_name() {
    let mut q = Program::default();
    q.add_import(Import {
        module: "env".into(),
        name: "mystery".into(),
        params: vec![],
        results: vec![],
    });
    assert_eq!(
        refused(&q),
        bench_c::EmitError::Import {
            module: "env".into(),
            name: "mystery".into()
        }
    );
}

/// Live params are bytes in the image (`Program::params`): the code reads the table where the host wrote
/// it, so the emitter has nothing to refuse and the C reads the same value the interpreter does.
#[test]
fn a_param_table_in_the_image_is_read_like_any_constant() {
    let at = bench_lir::region::DATA_BASE;
    let mut b = FuncBuilder::new("live", &[], &[F64, I32], false);
    let v = b.let_(
        F64,
        Op::Load {
            mem: Mem::F64,
            addr: i32c(at as i32),
            offset: 0,
        },
    );
    let w = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: i32c(at as i32),
            offset: 4,
        },
    );
    b.emit(Stmt::Return(vec![v.into(), w.into()]));
    let mut p = prog(vec![b.finish()]);
    p.data = 5.5f64.to_le_bytes().to_vec();
    p.data_base = at;
    p.params = vec![ParamSlot {
        id: bench_rt::ParamId(0),
        ty: bench_ir::TypeId(0),
        at,
        mem: Mem::F64,
        build: 5.5f64.to_bits(),
    }];
    check(&p, &[Case::new("live", &[], big())]);
}

/// A unit holds nothing mutable at file scope: every file-scope object is a constant, so the interface a
/// later stage wraps around the body needs no globals.
#[test]
fn the_emitted_unit_has_no_mutable_globals() {
    for p in [ctl_program(), mem_program(), budget_program()] {
        let em = bench_c::emit(&p, &bench_c::Options::default()).unwrap();
        for line in em.c.lines() {
            let object = !line.contains('(')
                && !line.starts_with(' ')
                && !line.starts_with("typedef")
                && !line.starts_with('#')
                && !line.starts_with("/*")
                && !line.starts_with(" *")
                && (line.starts_with("static ") || line.starts_with("extern ") || line.contains(" = "));
            assert!(!object || line.starts_with("static const "), "a mutable global: {line}");
        }
    }
}

// ---- stripped budgets: the accounting leaves out, the meaning stays ----

/// A divide by zero as the lowering writes it: a trap-if statement, which a stripped build keeps.
fn divz_program() -> Program {
    let mut p = Program::default();
    let s_div = site(&mut p, &[TrapKind::DivisionByZero], "divz");
    let mut b = FuncBuilder::new("divz", &[I32, I32], &[I32], true);
    let zero = b.let_(I32, Op::Bin(BinKind::Eq, I32, l(1), i32c(0)));
    b.emit(Stmt::TrapIf {
        cond: zero.into(),
        kind: TrapKind::DivisionByZero,
        site: s_div,
    });
    let q = b.let_(I32, Op::Bin(BinKind::DivS, I32, l(0), l(1)));
    b.emit(Stmt::Return(vec![q.into()]));
    p.add_func(b.finish());
    p
}

/// A counted recursion, one frame per level: `Enter`, recurse, `Leave`, as the lowering writes it.
fn recursion_program() -> Program {
    let mut p = Program::default();
    let s = p.add_site(Site {
        kinds: vec![TrapKind::Depth, TrapKind::Steps],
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

/// The traps the language means stay in a stripped build: a divide-by-zero trap-if fires as in the
/// interpreter and the kept build, and a division that is not by zero still returns its value.
#[test]
fn a_stripped_build_still_traps_divide_by_zero() {
    let p = divz_program();
    let cases = [
        Case::new("divz", &[Const::I32(7), Const::I32(2)], big()),
        Case::new("divz", &[Const::I32(7), Const::I32(0)], big()),
    ];
    parity(&p, &cases, &["-O0"], true);
    let wants = parity_stripped(&p, &cases, &["-O0"]);
    assert_eq!(wants[1].end, End::Trap, "the kept build traps the divide by zero");
    let (code, _) = wants[1].trap.expect("a trap record");
    assert_eq!(
        code,
        bench_lir::run_block::trap_code(TrapKind::DivisionByZero),
        "the trap's kind"
    );
    for (name, gots) in stripped_runs(&p, &cases, &["-O0"]) {
        assert_eq!(gots[1].end, End::Trap, "{name}: the stripped build traps it too");
        assert_eq!(gots[1].trap, wants[1].trap, "{name}: the trap record");
        assert_eq!(gots[0].values, wants[0].values, "{name}: the other division's value");
    }
}

/// The frame ceiling is the interpreter's, and it stays: a counted recursion past `MAX_FRAMES` frames
/// traps `depth` at the latest `Enter`'s site in the stripped build as in the kept one, and one frame
/// below finishes in both. The depth budget is far above the ceiling, so the trap is the ceiling's.
#[test]
fn a_stripped_build_still_traps_depth_at_the_interpreters_frame_counts() {
    let p = recursion_program();
    let budget = Budget {
        steps: 10_000_000,
        depth: 400_000,
        cells: 10,
    };
    let max = bench_lir::MAX_FRAMES as i32;
    // `rec(n)` stacks n + 1 frames.
    let mut cases = Vec::new();
    for n in [5, max - 1, max, 300_000] {
        let mut case = Case::new("rec", &[Const::I32(n)], budget);
        case.stack = Some(bench_rt::NATIVE_STACK_CAP);
        cases.push(case);
    }
    let wants = parity(&p, &cases, &["-O0"], true);
    let ends: Vec<End> = wants.iter().map(|o| o.end.clone()).collect();
    assert_eq!(ends, [End::Value, End::Value, End::Trap, End::Trap]);
    for (name, gots) in stripped_runs(&p, &cases, &["-O0"]) {
        for (want, got) in wants.iter().zip(&gots) {
            assert_eq!(got.end, want.end, "{name}: how it ended");
            assert_eq!(got.trap, want.trap, "{name}: the trap record");
            assert_eq!(got.counts.2, want.counts.2, "{name}: the peak depth");
            assert_eq!(got.mem_len, want.mem_len, "{name}: memory in use");
            assert_eq!(got.state, want.state, "{name}: state hash");
        }
    }
}

/// Out of memory is a trap the language means: a list that outgrows the memory limit traps `memory`
/// at its push in the stripped build as in the kept one, at the same record, with the same state
/// behind it (the budget counters left out of the hash, which the two do not share).
#[test]
fn a_stripped_build_still_traps_out_of_memory() {
    let src = "fn main() -> int {\n  var xs: [int] = []\n  for i in 0 ..< 100000 {\n    xs.push(i)\n  }\n  return xs.count\n}\n";
    let c = crate::run_common::checked(src);
    let p = crate::run_common::lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiles");
    let fid = p.entries.iter().find(|(n, _)| n == "main").expect("main").1;
    let abi = bench_lir::lower::entry_abi(&p, fid).expect("abi");
    let mut case = Case::new(
        "entry$main",
        &[],
        Budget {
            steps: 10_000_000,
            depth: 60,
            cells: 10_000_000,
        },
    );
    case.entry = Some((abi.args_size.next_multiple_of(16), abi.result_size));
    case.limit = 48 << 10;
    let want = interpret(&lir, &case);
    assert_eq!(want.end, End::Trap);
    let (kind, _) = want.trap.expect("a trap record");
    assert_eq!(
        bench_lir::run_block::trap_kind(kind),
        Some(TrapKind::Memory),
        "the interpreter's kind"
    );
    parity_stripped(&lir, &[case], &["-O0"]);
}

/// A budget that exhausts at Keep runs on to its value stripped: the steps, cells and depth budgets
/// leave no trap to stop the run, and the run reaches the value it had all along (what the same
/// program returns with room in its budget).
#[test]
fn a_stripped_build_runs_on_past_the_budget_that_exhausts_it_at_keep() {
    let p = budget_program();
    // spin(10) ticks ten times: four steps stop it at Keep.
    let spin = Case::new("spin", &[Const::I32(10)], Budget { steps: 4, ..big() });
    // cells(3, 4, 5) holds and charges 3 + 4, settles, reserves and charges 3: six cells stop it at Keep.
    let cells = Case::new(
        "cells",
        &[Const::I32(3), Const::I32(4), Const::I32(5)],
        Budget { cells: 6, ..big() },
    );
    // down(5) enters six frames: a depth budget of three stops it at Keep.
    let down = Case::new("down", &[Const::I32(5)], Budget { depth: 3, ..big() });
    let cases = [spin, cells, down];
    let kinds = [TrapKind::Steps, TrapKind::Cells, TrapKind::Depth];
    let wants: Vec<Outcome> = cases.iter().map(|c| interpret(&p, c)).collect();
    for ((case, want), kind) in cases.iter().zip(&wants).zip(&kinds) {
        assert_eq!(want.end, End::Trap, "{}: the kept build ends it", case.func);
        let (code, _) = want.trap.expect("a trap record");
        assert_eq!(
            code,
            bench_lir::run_block::trap_code(*kind),
            "{}: the trap's kind",
            case.func
        );
    }
    // The values with room in the budget are the stripped builds' values.
    let roomy = [
        Case::new("spin", &[Const::I32(10)], big()),
        Case::new("cells", &[Const::I32(3), Const::I32(4), Const::I32(5)], big()),
        Case::new("down", &[Const::I32(5)], Budget { depth: 50, ..big() }),
    ];
    let roomy_wants: Vec<Outcome> = roomy.iter().map(|c| interpret(&p, c)).collect();
    for (name, gots) in stripped_runs(&p, &cases, &["-O0"]) {
        for (got, want) in gots.iter().zip(&roomy_wants) {
            assert_eq!(got.end, want.end, "{name}: how it ended");
            assert_eq!(got.values, want.values, "{name}: the value it ran on to");
        }
    }
}
