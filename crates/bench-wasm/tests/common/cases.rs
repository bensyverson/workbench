//! Hand-built LIR programs that between them use every node kind, with the calls the node test
//! makes of their encoded modules. The expected values are not written here: `fixture_json` runs
//! the bench-lir interpreter over each call and writes what it returned, so the node test holds
//! the encoder to the interpreter.

use bench_ir::{SrcSpan, TypeId, TypeTable};
use bench_lir::*;
use bench_rt::{Budget, TrapKind};

use super::{F32, F64, I32, I64, l};

pub struct CallSpec {
    pub func: &'static str,
    pub args: Vec<Const>,
    pub budget: Budget,
}

pub struct Case {
    pub name: &'static str,
    pub prog: Program,
    pub calls: Vec<CallSpec>,
}

fn big() -> Budget {
    Budget {
        steps: 1_000_000,
        depth: 100,
        cells: 1_000_000,
    }
}

fn call(func: &'static str, args: &[Const]) -> CallSpec {
    CallSpec {
        func,
        args: args.to_vec(),
        budget: big(),
    }
}

fn call_at(func: &'static str, args: &[Const], steps: u64, depth: u32, cells: u64) -> CallSpec {
    CallSpec {
        func,
        args: args.to_vec(),
        budget: Budget { steps, depth, cells },
    }
}

fn i(n: i32) -> Const {
    Const::I32(n)
}

fn c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

fn site(p: &mut Program, kinds: &[TrapKind]) -> SiteId {
    p.add_site(Site {
        kinds: kinds.to_vec(),
        at: SrcSpan::new(0, 3, 9),
        function: "f".into(),
    })
}

/// The host functions the node test provides under `env`, and the interpreter's copies of them.
pub struct Host;

impl Imports for Host {
    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String> {
        match (import.name.as_str(), args) {
            ("host_mix", [Const::F64(a), Const::F64(b)]) => Ok(vec![Const::F64(a * 2.0 + b)]),
            ("host_pair", [Const::I32(x)]) => Ok(vec![Const::I32(x.wrapping_add(1)), Const::I32(x.wrapping_mul(2))]),
            (name, _) => Err(format!("no host function {name}")),
        }
    }
}

fn host_imports(p: &mut Program) -> (ImportId, ImportId) {
    let mix = p.add_import(Import {
        module: "env".into(),
        name: "host_mix".into(),
        params: vec![F64, F64],
        results: vec![F64],
        status: false,
    });
    let pair = p.add_import(Import {
        module: "env".into(),
        name: "host_pair".into(),
        params: vec![I32],
        results: vec![I32, I32],
        status: false,
    });
    (mix, pair)
}

const INT_BINS: [BinKind; 25] = {
    use BinKind::*;
    [
        Add, Sub, Mul, DivS, DivU, RemS, RemU, And, Or, Xor, Shl, ShrS, ShrU, Rotl, Rotr, Eq, Ne, LtS, LtU, GtS, GtU,
        LeS, LeU, GeS, GeU,
    ]
};

const FLOAT_BINS: [BinKind; 13] = {
    use BinKind::*;
    [Add, Sub, Mul, Div, Min, Max, Copysign, Eq, Ne, Lt, Gt, Le, Ge]
};

const FLOAT_UNS: [UnKind; 7] = {
    use UnKind::*;
    [Neg, Abs, Sqrt, Floor, Ceil, Trunc, Nearest]
};

/// A function applying each of `kinds` at `ty` to its two parameters, returning every result.
fn bins(name: &str, ty: ScalarTy, kinds: &[BinKind]) -> Func {
    let results: Vec<ScalarTy> = kinds.iter().map(|k| if k.is_compare() { I32 } else { ty }).collect();
    let mut b = FuncBuilder::new(name, &[ty, ty], &results, false);
    let out: Vec<Operand> = kinds
        .iter()
        .zip(&results)
        .map(|(k, r)| b.let_(*r, Op::Bin(*k, ty, l(0), l(1))).into())
        .collect();
    b.emit(Stmt::Return(out));
    b.finish()
}

fn uns(name: &str, ty: ScalarTy, kinds: &[UnKind]) -> Func {
    let mut b = FuncBuilder::new(name, &[ty], &vec![ty; kinds.len()], false);
    let out: Vec<Operand> = kinds.iter().map(|k| b.let_(ty, Op::Un(*k, ty, l(0))).into()).collect();
    b.emit(Stmt::Return(out));
    b.finish()
}

fn arithmetic() -> Case {
    let mut p = Program::default();
    p.add_func(bins("i32_ops", I32, &INT_BINS));
    p.add_func(bins("i64_ops", I64, &INT_BINS));
    p.add_func(bins("f64_ops", F64, &FLOAT_BINS));
    p.add_func(bins("f32_ops", F32, &FLOAT_BINS));
    for (name, ty) in [("i32_bits", I32), ("i64_bits", I64)] {
        let mut b = FuncBuilder::new(name, &[ty], &[ty, ty, ty, I32], false);
        let mut out: Vec<Operand> = [UnKind::Clz, UnKind::Ctz, UnKind::Popcnt]
            .iter()
            .map(|k| b.let_(ty, Op::Un(*k, ty, l(0))).into())
            .collect();
        out.push(b.let_(I32, Op::Un(UnKind::Eqz, ty, l(0))).into());
        b.emit(Stmt::Return(out));
        p.add_func(b.finish());
    }
    p.add_func(uns("f64_un", F64, &FLOAT_UNS));
    p.add_func(uns("f32_un", F32, &FLOAT_UNS));
    let mut calls = Vec::new();
    for (a, b) in [
        (7, 3),
        (-7, 2),
        (i32::MAX, 1),
        (i32::MIN, 31),
        (-1, -1),
        (i32::MIN, 2),
        (123456789, -35),
    ] {
        calls.push(call("i32_ops", &[i(a), i(b)]));
    }
    for (a, b) in [
        (1i64 << 40, 3),
        (-9, 4),
        (i64::MIN, 63),
        (i64::MAX, -2),
        (-1, -1),
        (5, 70),
    ] {
        calls.push(call("i64_ops", &[Const::I64(a), Const::I64(b)]));
    }
    for v in [0, 1, -1, 0x00f0_0000, i32::MIN] {
        calls.push(call("i32_bits", &[i(v)]));
    }
    for v in [0i64, 1, -1, 1 << 33, i64::MIN] {
        calls.push(call("i64_bits", &[Const::I64(v)]));
    }
    for (a, b) in [
        (1.5, -2.25),
        (0.0, -0.0),
        (f64::INFINITY, 1.0),
        (f64::NAN, 1.0),
        (3.0, 0.0),
        (-0.0, 0.0),
    ] {
        calls.push(call("f64_ops", &[Const::F64(a), Const::F64(b)]));
        calls.push(call("f32_ops", &[Const::F32(a as f32), Const::F32(b as f32)]));
    }
    for v in [2.5, -2.5, 3.5, -0.0, 0.4999, 1e300, -7.25, f64::NAN] {
        calls.push(call("f64_un", &[Const::F64(v)]));
        calls.push(call("f32_un", &[Const::F32(v as f32)]));
    }
    Case {
        name: "arithmetic",
        prog: p,
        calls,
    }
}

fn conversions() -> Case {
    let mut p = Program::default();
    let conv = |from, to, signed| Op::Convert {
        from,
        to,
        signed,
        a: l(0),
    };
    type Row = (&'static str, ScalarTy, Vec<(ScalarTy, bool)>);
    let table: [Row; 4] = [
        (
            "from_f64",
            F64,
            vec![(I32, true), (I32, false), (I64, true), (I64, false), (F32, true)],
        ),
        (
            "from_f32",
            F32,
            vec![(I32, true), (I32, false), (I64, true), (I64, false), (F64, true)],
        ),
        (
            "from_i32",
            I32,
            vec![
                (I64, true),
                (I64, false),
                (F32, true),
                (F32, false),
                (F64, true),
                (F64, false),
            ],
        ),
        (
            "from_i64",
            I64,
            vec![(I32, true), (F32, true), (F32, false), (F64, true), (F64, false)],
        ),
    ];
    for (name, from, targets) in &table {
        let results: Vec<ScalarTy> = targets.iter().map(|t| t.0).collect();
        let mut b = FuncBuilder::new(name, &[*from], &results, false);
        let out: Vec<Operand> = targets
            .iter()
            .map(|(to, s)| b.let_(*to, conv(*from, *to, *s)).into())
            .collect();
        b.emit(Stmt::Return(out));
        p.add_func(b.finish());
    }
    for (name, from, to) in [
        ("i2f", I32, F32),
        ("f2i", F32, I32),
        ("l2d", I64, F64),
        ("d2l", F64, I64),
    ] {
        let mut b = FuncBuilder::new(name, &[from], &[to], false);
        let r = b.let_(to, Op::Reinterpret { from, a: l(0) });
        b.emit(Stmt::Return(vec![r.into()]));
        p.add_func(b.finish());
    }
    let mut b = FuncBuilder::new("sel", &[I32, F64, F64], &[F64, I32], false);
    let r = b.let_(
        F64,
        Op::Select {
            cond: l(0),
            a: l(1),
            b: l(2),
        },
    );
    let k = b.let_(
        I32,
        Op::Select {
            cond: l(0),
            a: c(11),
            b: c(22),
        },
    );
    b.emit(Stmt::Return(vec![r.into(), k.into()]));
    p.add_func(b.finish());
    let mut calls = Vec::new();
    for v in [
        3.99,
        -3.99,
        1e20,
        -1e20,
        f64::NAN,
        4294967295.5,
        -0.5,
        2147483647.9,
        9.3e18,
        f64::INFINITY,
    ] {
        calls.push(call("from_f64", &[Const::F64(v)]));
        calls.push(call("from_f32", &[Const::F32(v as f32)]));
    }
    for v in [0, 1, -1, 16777217, i32::MIN, i32::MAX] {
        calls.push(call("from_i32", &[i(v)]));
    }
    for v in [0i64, -1, 16777217, (1 << 53) + 1, i64::MIN, i64::MAX, 0x1_0000_0001] {
        calls.push(call("from_i64", &[Const::I64(v)]));
    }
    calls.push(call("i2f", &[i(0x3fc0_0000)]));
    calls.push(call("f2i", &[Const::F32(-2.0)]));
    calls.push(call("l2d", &[Const::I64(0x4004_0000_0000_0000)]));
    calls.push(call("d2l", &[Const::F64(1.0)]));
    for cond in [0, 1, -5] {
        calls.push(call("sel", &[i(cond), Const::F64(1.5), Const::F64(-8.0)]));
    }
    Case {
        name: "conversions",
        prog: p,
        calls,
    }
}

fn memory() -> Case {
    let mut p = Program::default();
    let chunk = p.add_import(Import {
        module: "env".into(),
        name: "rt_chunk".into(),
        params: vec![I32],
        results: vec![I32],
        status: false,
    });
    let mut b = FuncBuilder::new(
        "mem",
        &[],
        &[I32, I32, I32, I32, I32, I64, I32, F32, F64, I64, I32, I32, I32, I32],
        false,
    );
    let base = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![base],
        callee: Callee::Import(chunk),
        args: vec![c(64)],
    });
    let st = |b: &mut FuncBuilder, mem, off, v: Const| {
        b.emit(Stmt::Store {
            mem,
            addr: base.into(),
            offset: off,
            value: v.into(),
        });
    };
    st(&mut b, Mem::I8U, 0, Const::I32(-2));
    st(&mut b, Mem::I16S, 2, Const::I32(0x8001));
    st(&mut b, Mem::I32, 4, Const::I32(-5));
    st(&mut b, Mem::I64, 8, Const::I64(0x0102_0304_0506_0708));
    st(&mut b, Mem::F32, 16, Const::F32(1.5));
    st(&mut b, Mem::F64, 24, Const::F64(-2.25));
    let ld = |b: &mut FuncBuilder, mem: Mem, off| -> Operand {
        b.let_(
            mem.ty(),
            Op::Load {
                mem,
                addr: base.into(),
                offset: off,
            },
        )
        .into()
    };
    let mut out = vec![
        ld(&mut b, Mem::I8S, 0),
        ld(&mut b, Mem::I8U, 0),
        ld(&mut b, Mem::I16S, 2),
        ld(&mut b, Mem::I16U, 2),
        ld(&mut b, Mem::I32, 4),
        ld(&mut b, Mem::I64, 8),
        ld(&mut b, Mem::I8U, 8),
        ld(&mut b, Mem::F32, 16),
        ld(&mut b, Mem::F64, 24),
    ];
    // Overlapping copy (forward), then a fill.
    let dst = b.let_(I32, Op::Bin(BinKind::Add, I32, base.into(), c(4)));
    b.emit(Stmt::Copy {
        dst: dst.into(),
        src: base.into(),
        len: c(8),
    });
    out.push(ld(&mut b, Mem::I64, 8));
    let at32 = b.let_(I32, Op::Bin(BinKind::Add, I32, base.into(), c(32)));
    b.emit(Stmt::Fill {
        dst: at32.into(),
        byte: c(0x1ab),
        len: c(5),
    });
    out.extend([
        ld(&mut b, Mem::I32, 32),
        ld(&mut b, Mem::I8U, 36),
        ld(&mut b, Mem::I8U, 37),
    ]);
    let rb = b.let_(I32, Op::RunBlock);
    out.push(rb.into());
    b.emit(Stmt::Return(out));
    p.add_func(b.finish());
    Case {
        name: "memory",
        prog: p,
        calls: vec![call("mem", &[])],
    }
}

fn control() -> Case {
    let mut p = Program::default();
    let mut b = FuncBuilder::new("sum", &[I32], &[I32], false);
    let (acc, ix) = (b.local(I32), b.local(I32));
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, ix.into(), l(0)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            b.set(acc, Op::Bin(BinKind::Add, I32, acc.into(), ix.into()));
            b.set(ix, Op::Bin(BinKind::Add, I32, ix.into(), c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Return(vec![acc.into()]));
    p.add_func(b.finish());

    let mut b = FuncBuilder::new("dispatch", &[I32], &[I32], false);
    let r = b.local(I32);
    b.block(|b, a| {
        b.block(|b, bb| {
            b.block(|b, cc| {
                b.emit(Stmt::BrTable {
                    index: l(0),
                    labels: vec![cc, bb],
                    default: a,
                });
            });
            b.set(r, Op::Move(c(100)));
            b.emit(Stmt::Return(vec![r.into()]));
        });
        b.set(r, Op::Move(c(200)));
        b.emit(Stmt::Return(vec![r.into()]));
    });
    b.set(r, Op::Move(c(300)));
    b.emit(Stmt::Return(vec![r.into()]));
    p.add_func(b.finish());

    let mut b = FuncBuilder::new("ifs", &[I32, I32], &[I32], false);
    let r = b.local(I32);
    b.if_else(
        l(0),
        |b| b.if_else(l(1), |b| b.set(r, Op::Move(c(1))), |b| b.set(r, Op::Move(c(2)))),
        |b| b.set(r, Op::Move(c(3))),
    );
    b.emit(Stmt::Return(vec![r.into()]));
    p.add_func(b.finish());

    // Pairs i < j < n: an inner loop that leaves the outer one by label.
    let mut b = FuncBuilder::new("pairs", &[I32], &[I32], false);
    let (n, ix, jx) = (b.local(I32), b.local(I32), b.local(I32));
    b.block(|b, out| {
        b.loop_(|b, outer| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, ix.into(), l(0)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            b.set(jx, Op::Move(c(0)));
            b.loop_(|b, inner| {
                let end = b.let_(I32, Op::Bin(BinKind::GeS, I32, jx.into(), ix.into()));
                b.if_(end, |b| {
                    b.set(ix, Op::Bin(BinKind::Add, I32, ix.into(), c(1)));
                    b.emit(Stmt::Br(outer));
                });
                b.set(n, Op::Bin(BinKind::Add, I32, n.into(), c(1)));
                b.set(jx, Op::Bin(BinKind::Add, I32, jx.into(), c(1)));
                b.emit(Stmt::Br(inner));
            });
        });
    });
    b.emit(Stmt::Return(vec![n.into()]));
    p.add_func(b.finish());

    let fib = FuncId(p.funcs.len() as u32);
    let mut b = FuncBuilder::new("fib", &[I32], &[I32], false);
    let small = b.let_(I32, Op::Bin(BinKind::LtS, I32, l(0), c(2)));
    b.if_(small, |b| b.emit(Stmt::Return(vec![l(0)])));
    let (x, y) = (b.local(I32), b.local(I32));
    let (n1, n2) = (
        b.let_(I32, Op::Bin(BinKind::Sub, I32, l(0), c(1))),
        b.let_(I32, Op::Bin(BinKind::Sub, I32, l(0), c(2))),
    );
    b.emit(Stmt::Call {
        dsts: vec![x],
        callee: Callee::Func(fib),
        args: vec![n1.into()],
    });
    b.emit(Stmt::Call {
        dsts: vec![y],
        callee: Callee::Func(fib),
        args: vec![n2.into()],
    });
    let s = b.let_(I32, Op::Bin(BinKind::Add, I32, x.into(), y.into()));
    b.emit(Stmt::Return(vec![s.into()]));
    p.add_func(b.finish());

    let (mix, pair) = host_imports(&mut p);
    let mut b = FuncBuilder::new("host", &[F64, F64, I32], &[F64, I32, I32, I32, I32], false);
    let (m, a, bb) = (b.local(F64), b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![m],
        callee: Callee::Import(mix),
        args: vec![l(0), l(1)],
    });
    b.emit(Stmt::Call {
        dsts: vec![a, bb],
        callee: Callee::Import(pair),
        args: vec![l(2)],
    });
    let swapped = FuncId(p.funcs.len() as u32 + 1);
    let (s1, s2) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![s1, s2],
        callee: Callee::Func(swapped),
        args: vec![a.into(), bb.into()],
    });
    b.emit(Stmt::Return(vec![m.into(), a.into(), bb.into(), s1.into(), s2.into()]));
    p.add_func(b.finish());
    let mut b = FuncBuilder::new("swap", &[I32, I32], &[I32, I32], false);
    b.emit(Stmt::Return(vec![l(1), l(0)]));
    p.add_func(b.finish());

    let mut calls = Vec::new();
    for n in [0, 1, 10, 1000] {
        calls.push(call("sum", &[i(n)]));
    }
    for n in [0, 1, 2, 3, 99, -1] {
        calls.push(call("dispatch", &[i(n)]));
    }
    for (a, b) in [(1, 1), (1, 0), (0, 1), (0, 0)] {
        calls.push(call("ifs", &[i(a), i(b)]));
    }
    for n in [0, 1, 5, 12] {
        calls.push(call("pairs", &[i(n)]));
    }
    calls.push(call("fib", &[i(15)]));
    calls.push(call("host", &[Const::F64(1.25), Const::F64(-4.0), i(20)]));
    Case {
        name: "control_and_calls",
        prog: p,
        calls,
    }
}

fn status() -> Case {
    let mut p = Program::default();
    let zero = site(&mut p, &[TrapKind::DivisionByZero]);
    let over = site(&mut p, &[TrapKind::Overflow]);
    let mut b = FuncBuilder::new("checked_div", &[I32, I32], &[I32], true);
    let by0 = b.let_(I32, Op::Bin(BinKind::Eq, I32, l(1), c(0)));
    b.emit(Stmt::TrapIf {
        cond: by0.into(),
        kind: TrapKind::DivisionByZero,
        site: zero,
    });
    let (lo, m1) = (
        b.let_(I32, Op::Bin(BinKind::Eq, I32, l(0), c(i32::MIN))),
        b.let_(I32, Op::Bin(BinKind::Eq, I32, l(1), c(-1))),
    );
    let both = b.let_(I32, Op::Bin(BinKind::And, I32, lo.into(), m1.into()));
    b.emit(Stmt::TrapIf {
        cond: both.into(),
        kind: TrapKind::Overflow,
        site: over,
    });
    let neg = b.let_(I32, Op::Bin(BinKind::LtS, I32, l(0), c(0)));
    b.if_(neg, |b| b.emit(Stmt::Fail(vec![l(0)])));
    let q = b.let_(I32, Op::Bin(BinKind::DivS, I32, l(0), l(1)));
    b.emit(Stmt::Return(vec![q.into()]));
    let div = p.add_func(b.finish());
    let mut b = FuncBuilder::new("via", &[I32, I32], &[I32], true);
    let (st, v) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![st, v],
        callee: Callee::Func(div),
        args: vec![l(0), l(1)],
    });
    b.if_(st, |b| b.emit(Stmt::Fail(vec![v.into()])));
    let r = b.let_(I32, Op::Bin(BinKind::Add, I32, v.into(), c(1)));
    b.emit(Stmt::Return(vec![r.into()]));
    p.add_func(b.finish());
    let mut calls = Vec::new();
    for f in ["checked_div", "via"] {
        for (a, b) in [(7, 2), (-4, 2), (1, 0), (i32::MIN, -1)] {
            calls.push(call(f, &[i(a), i(b)]));
        }
    }
    Case {
        name: "status",
        prog: p,
        calls,
    }
}

fn budgets() -> Case {
    let mut p = Program::default();
    let all = site(&mut p, &[TrapKind::Steps, TrapKind::Depth, TrapKind::Cells]);
    let mut b = FuncBuilder::new("count", &[I32], &[I32], true);
    let ix = b.local(I32);
    b.emit(Stmt::Enter(all));
    b.emit(Stmt::Tick(all));
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, ix.into(), l(0)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            b.emit(Stmt::Tick(all));
            b.emit(Stmt::Charge { n: c(3), site: all });
            b.set(ix, Op::Bin(BinKind::Add, I32, ix.into(), c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Leave);
    b.emit(Stmt::Return(vec![ix.into()]));
    p.add_func(b.finish());

    let recur = FuncId(1);
    let mut b = FuncBuilder::new("recur", &[I32], &[], true);
    let st = b.local(I32);
    b.emit(Stmt::Enter(all));
    let more = b.let_(I32, Op::Bin(BinKind::GtS, I32, l(0), c(0)));
    b.if_(more, |b| {
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, l(0), c(1)));
        b.emit(Stmt::Call {
            dsts: vec![st],
            callee: Callee::Func(recur),
            args: vec![m.into()],
        });
    });
    b.emit(Stmt::Leave);
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());

    let mut b = FuncBuilder::new("held", &[I32], &[], true);
    b.emit(Stmt::Hold);
    b.emit(Stmt::Charge { n: c(5), site: all });
    b.emit(Stmt::Charge { n: l(0), site: all });
    b.emit(Stmt::Settle(all));
    b.emit(Stmt::Reserve { n: l(0), site: all });
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());

    let mut b = FuncBuilder::new("trap_if", &[I32], &[I32], true);
    b.emit(Stmt::TrapIf {
        cond: l(0),
        kind: TrapKind::Steps,
        site: all,
    });
    b.emit(Stmt::Return(vec![c(9)]));
    p.add_func(b.finish());

    let calls = vec![
        call("count", &[i(5)]),
        call_at("count", &[i(5)], 6, 1, 15),
        call_at("count", &[i(5)], 5, 1, 15),
        call_at("count", &[i(5)], 6, 1, 14),
        call_at("count", &[i(5)], 6, 0, 15),
        call_at("count", &[i(0)], 1, 1, 0),
        call("recur", &[i(4)]),
        call_at("recur", &[i(4)], 100, 5, 100),
        call_at("recur", &[i(4)], 100, 4, 100),
        call_at("recur", &[i(0)], 100, 1, 100),
        call("held", &[i(7)]),
        call_at("held", &[i(7)], 10, 10, 12),
        call_at("held", &[i(7)], 10, 10, 11),
        call_at("held", &[i(10)], 10, 10, 20),
        call_at("held", &[i(0)], 10, 10, 0),
        call_at("held", &[i(-1)], 10, 10, 1000),
        call("trap_if", &[i(0)]),
        call("trap_if", &[i(3)]),
        // past several heartbeats (`bench_rt::BEAT_STEPS`): the node test counts the module's `rt_beat` calls
        call_at("count", &[i(3 << 16)], 1 << 20, 100, 1 << 21),
        call_at("count", &[i(3 << 16)], (1 << 20) + 12_345, 100, 1 << 21),
        call_at("count", &[i(3 << 16)], 3 << 15, 100, 1 << 21),
    ];
    Case {
        name: "budgets",
        prog: p,
        calls,
    }
}

fn names_heap() -> (TypeTable, TypeId) {
    let mut t = TypeTable::new();
    let s = t.str_();
    let names = t.list(s, None);
    (t, names)
}

fn list_of_strings(b: &mut FuncBuilder, n: i32, cap: i32) -> LocalId {
    let list = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: list,
        size: c(12 + 4 * cap),
    });
    for (off, v) in [(4, n), (8, cap)] {
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: list.into(),
            offset: off,
            value: c(v),
        });
    }
    for k in 0..n {
        let s = b.local(I32);
        b.emit(Stmt::Alloc { dst: s, size: c(16) });
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: s.into(),
            offset: 4,
            value: c(4),
        });
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: list.into(),
            offset: 12 + 4 * k as u32,
            value: s.into(),
        });
    }
    list
}

fn load(b: &mut FuncBuilder, addr: LocalId, off: u32) -> LocalId {
    b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: addr.into(),
            offset: off,
        },
    )
}

fn heap() -> Case {
    let (t, names) = names_heap();
    let mut p = Program {
        heaps: heap_table(&t, &[names]).unwrap(),
        ..Program::default()
    };

    let mut b = FuncBuilder::new("unique_list", &[], &[I32, I32, I32, I32], false);
    let list = list_of_strings(&mut b, 2, 2);
    let same = b.local(I32);
    b.emit(Stmt::Unique {
        dst: same,
        value: list.into(),
        heap: HeapId(0),
    });
    let kept = b.let_(I32, Op::Bin(BinKind::Eq, I32, same.into(), list.into()));
    b.emit(Stmt::Dup(list.into()));
    let copy = b.local(I32);
    b.emit(Stmt::Unique {
        dst: copy,
        value: list.into(),
        heap: HeapId(0),
    });
    let moved = b.let_(I32, Op::Bin(BinKind::Ne, I32, copy.into(), list.into()));
    let item = load(&mut b, copy, 12);
    let item_count = load(&mut b, item, 0);
    let list_count = load(&mut b, list, 0);
    for v in [list, copy] {
        b.emit(Stmt::Drop {
            value: v.into(),
            heap: HeapId(0),
        });
    }
    b.emit(Stmt::Return(vec![
        kept.into(),
        moved.into(),
        item_count.into(),
        list_count.into(),
    ]));
    p.add_func(b.finish());

    let mut b = FuncBuilder::new("grow_list", &[], &[I32, I32, I32], false);
    let list = list_of_strings(&mut b, 1, 1);
    let first = load(&mut b, list, 12);
    let grown = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![grown],
        callee: Callee::Func(FuncId(0)),
        args: vec![list.into(), c(10), c(12), c(4)],
    });
    let cap = load(&mut b, grown, 8);
    let again = load(&mut b, grown, 12);
    let same = b.let_(I32, Op::Bin(BinKind::Eq, I32, again.into(), first.into()));
    let len = load(&mut b, grown, 4);
    b.emit(Stmt::Drop {
        value: grown.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![cap.into(), same.into(), len.into()]));
    p.add_func(b.finish());

    let mut b = FuncBuilder::new("churn", &[I32], &[I32], false);
    let (ix, last) = (b.local(I32), b.local(I32));
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, ix.into(), l(0)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            let list = list_of_strings(b, 1, 1);
            b.set(last, Op::Move(list.into()));
            b.emit(Stmt::Drop {
                value: list.into(),
                heap: HeapId(0),
            });
            b.set(ix, Op::Bin(BinKind::Add, I32, ix.into(), c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Return(vec![ix.into()]));
    p.add_func(b.finish());

    add_prelude(&mut p).unwrap();
    let grow = p.runtime.as_ref().unwrap().grow;
    let at = p.find_func("grow_list").unwrap().0 as usize;
    for stmt in p.funcs[at].blocks.iter_mut().flatten() {
        if let Stmt::Call { callee, .. } = stmt {
            *callee = Callee::Func(grow);
        }
    }
    let calls = vec![
        call("unique_list", &[]),
        call("grow_list", &[]),
        call("churn", &[i(50)]),
    ];
    Case {
        name: "heap",
        prog: p,
        calls,
    }
}

pub fn all() -> Vec<Case> {
    vec![
        arithmetic(),
        conversions(),
        memory(),
        control(),
        status(),
        budgets(),
        heap(),
    ]
}

// ---- the fixture ----

fn konst(c: Const) -> String {
    match c {
        Const::I32(v) => format!("[\"i32\",\"{v}\"]"),
        Const::I64(v) => format!("[\"i64\",\"{v}\"]"),
        Const::F32(v) => format!("[\"f32\",\"{:08x}\"]", v.to_bits()),
        Const::F64(v) => format!("[\"f64\",\"{:016x}\"]", v.to_bits()),
    }
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn call_json(case: &Case, spec: &CallSpec) -> String {
    let prog = &case.prog;
    let f = prog.find_func(spec.func).expect("the function");
    let status = prog.func(f).is_some_and(|f| f.status);
    let mut m = Machine::new(prog);
    let run = m.run(f, &spec.args, spec.budget, &mut Host);
    let (code, values, trap) = match &run.result {
        Ok(Returned::Value(v)) => (0, v.clone(), "null".to_string()),
        Ok(Returned::Failed(v)) => (1, v.clone(), "null".to_string()),
        Err(LirError::Trap(_)) => {
            let (kind, site) = m.region().trap().expect("a trap in the run block");
            (2, vec![], format!("[{},{}]", run_block::trap_code(kind), site.0))
        }
        Err(e) => panic!("{}: {}: {e:?}", case.name, spec.func),
    };
    let counts = run.counts;
    format!(
        "{{\"func\":\"{}\",\"status\":{status},\"args\":{},\"budget\":{{\"steps\":\"{}\",\"depth\":{},\"cells\":\"{}\"}},\
         \"expect\":{{\"code\":{code},\"values\":{},\"trap\":{trap},\"steps\":\"{}\",\"cells\":\"{}\",\"peak\":{},\"live\":{},\"copies\":{}}}}}",
        spec.func,
        list(spec.args.iter().map(|a| konst(*a))),
        spec.budget.steps,
        spec.budget.depth,
        spec.budget.cells,
        list(values.into_iter().map(konst)),
        counts.steps,
        counts.cells,
        counts.depth,
        m.region().live_blocks(),
        m.region().copies(),
    )
}

/// What the node test reads: each case's module (every function exported) and its calls with the
/// interpreter's answers.
pub fn fixture_json(encode: impl Fn(&Program, &[FuncId]) -> Vec<u8>) -> String {
    let cases = all().into_iter().map(|case| {
        let entries: Vec<FuncId> = (0..case.prog.funcs.len() as u32).map(FuncId).collect();
        let bytes = encode(&case.prog, &entries);
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let calls = list(case.calls.iter().map(|c| call_json(&case, c)));
        format!("{{\"name\":\"{}\",\"hex\":\"{hex}\",\"calls\":{calls}}}", case.name)
    });
    format!("{{\"format\":1,\"cases\":{}}}\n", list(cases))
}
