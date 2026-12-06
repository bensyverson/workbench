//! Small functions the lowering writes in LIR once per program and calls: string equality and
//! string concatenation. They have no status (nothing in them traps or fails) and take counted
//! string pointers they do not keep.

use super::Lowerer;
use crate::lir::{BinKind, Const, FuncBuilder, FuncId, LocalId, Mem, Op, Operand, ScalarTy, Stmt};

const I32: ScalarTy = ScalarTy::I32;

fn c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

fn bin(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    b.let_(I32, Op::Bin(k, I32, x.into(), y.into()))
}

fn load(b: &mut FuncBuilder, mem: Mem, addr: LocalId, offset: u32) -> LocalId {
    b.let_(
        I32,
        Op::Load {
            mem,
            addr: addr.into(),
            offset,
        },
    )
}

impl Lowerer<'_> {
    /// `str_eq(a, b) -> i32`: whether two strings hold the same bytes.
    pub fn str_eq_func(&mut self) -> FuncId {
        if let Some(f) = self.str_eq {
            return f;
        }
        let mut b = FuncBuilder::new("str_eq", &[I32, I32], &[I32], false);
        let (x, y) = (b.param(0), b.param(1));
        let same = bin(&mut b, BinKind::Eq, x, y);
        b.if_(same, |b| b.emit(Stmt::Return(vec![c(1)])));
        let (lx, ly) = (load(&mut b, Mem::I32, x, 4), load(&mut b, Mem::I32, y, 4));
        let diff = bin(&mut b, BinKind::Ne, lx, ly);
        b.if_(diff, |b| b.emit(Stmt::Return(vec![c(0)])));
        let i = b.local(I32);
        b.loop_(|b, top| {
            let done = bin(b, BinKind::GeU, i, lx);
            b.if_(done, |b| b.emit(Stmt::Return(vec![c(1)])));
            let (ax, ay) = (bin(b, BinKind::Add, x, i), bin(b, BinKind::Add, y, i));
            let (cx, cy) = (load(b, Mem::I8U, ax, 12), load(b, Mem::I8U, ay, 12));
            let ne = bin(b, BinKind::Ne, cx, cy);
            b.if_(ne, |b| b.emit(Stmt::Return(vec![c(0)])));
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c(1)));
            b.emit(Stmt::Br(top));
        });
        b.emit(Stmt::Return(vec![c(1)]));
        let id = self.out.add_func(b.finish());
        self.str_eq = Some(id);
        id
    }

    /// `str_cmp(a, b) -> i32`: -1, 0 or 1 as `a` is before, the same as or after `b` by bytes (UTF-8
    /// byte order is code point order, `[str.order]`).
    pub fn str_cmp_func(&mut self) -> FuncId {
        if let Some(f) = self.str_cmp {
            return f;
        }
        let mut b = FuncBuilder::new("str_cmp", &[I32, I32], &[I32], false);
        let (x, y) = (b.param(0), b.param(1));
        let (lx, ly) = (load(&mut b, Mem::I32, x, 4), load(&mut b, Mem::I32, y, 4));
        let shorter = bin(&mut b, BinKind::LtU, lx, ly);
        let n = b.let_(
            I32,
            Op::Select {
                cond: shorter.into(),
                a: lx.into(),
                b: ly.into(),
            },
        );
        let i = b.local(I32);
        b.loop_(|b, top| {
            let done = bin(b, BinKind::GeU, i, n);
            b.if_(done, |b| {
                let gt = bin(b, BinKind::GtU, lx, ly);
                let r = bin(b, BinKind::Sub, gt, shorter);
                b.emit(Stmt::Return(vec![r.into()]));
            });
            let (ax, ay) = (bin(b, BinKind::Add, x, i), bin(b, BinKind::Add, y, i));
            let (cx, cy) = (load(b, Mem::I8U, ax, 12), load(b, Mem::I8U, ay, 12));
            let ne = bin(b, BinKind::Ne, cx, cy);
            b.if_(ne, |b| {
                let before = bin(b, BinKind::LtU, cx, cy);
                let r = b.let_(
                    I32,
                    Op::Select {
                        cond: before.into(),
                        a: c(-1),
                        b: c(1),
                    },
                );
                b.emit(Stmt::Return(vec![r.into()]));
            });
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c(1)));
            b.emit(Stmt::Br(top));
        });
        b.emit(Stmt::Return(vec![c(0)]));
        let id = self.out.add_func(b.finish());
        self.str_cmp = Some(id);
        id
    }

    /// `str_cat(a, b) -> s`: a new string (count 1) of `a` then `b`.
    pub fn str_cat_func(&mut self) -> FuncId {
        if let Some(f) = self.str_cat {
            return f;
        }
        let mut b = FuncBuilder::new("str_cat", &[I32, I32], &[I32], false);
        let (x, y) = (b.param(0), b.param(1));
        let (lx, ly) = (load(&mut b, Mem::I32, x, 4), load(&mut b, Mem::I32, y, 4));
        let (cx, cy) = (load(&mut b, Mem::I32, x, 8), load(&mut b, Mem::I32, y, 8));
        let n = bin(&mut b, BinKind::Add, lx, ly);
        let size = bin(&mut b, BinKind::Add, n, c(12));
        let p = b.local(I32);
        b.emit(Stmt::Alloc {
            dst: p,
            size: size.into(),
        });
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: p.into(),
            offset: 4,
            value: n.into(),
        });
        let chars = bin(&mut b, BinKind::Add, cx, cy);
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: p.into(),
            offset: 8,
            value: chars.into(),
        });
        let (to_a, from_a) = (bin(&mut b, BinKind::Add, p, c(12)), bin(&mut b, BinKind::Add, x, c(12)));
        b.emit(Stmt::Copy {
            dst: to_a.into(),
            src: from_a.into(),
            len: lx.into(),
        });
        let to_b = bin(&mut b, BinKind::Add, to_a, lx);
        let from_b = bin(&mut b, BinKind::Add, y, c(12));
        b.emit(Stmt::Copy {
            dst: to_b.into(),
            src: from_b.into(),
            len: ly.into(),
        });
        b.emit(Stmt::Return(vec![p.into()]));
        let id = self.out.add_func(b.finish());
        self.str_cat = Some(id);
        id
    }
}
