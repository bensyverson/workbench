//! The comparison driver's visited-pair memo, as bench-rt's `eq` keeps one: past
//! [`UNMEMOIZED`] pairs compared, the driver remembers each pair of blocks it has compared and
//! skips one it meets again, so a doubling DAG (each level shares a child twice) costs its
//! distinct pairs and not its paths. Skipping is sound as in bench-rt: the first visit either
//! found a difference (and the driver returned) or is still pending on the stack.
//!
//! The memo is a header `[table][cap][count]` and an open-addressing table of `(p, q)` pairs
//! (8 bytes a slot, a `q` of -1 marks an empty one: no block has that address), both raw blocks
//! (`rt_alloc_raw`, not counted live) that one driver call makes when it needs them and frees
//! before it returns. A short comparison pays one counter. Nothing recurses: the table grows by
//! a loop.

use super::equal::c32;
use super::map_fn::{RAW_ALLOC, RAW_FREE};
use crate::lir::{BinKind, Callee, Func, FuncBuilder, LocalId, Mem, Op, Operand, ScalarTy, Stmt, UnKind};

const I32: ScalarTy = ScalarTy::I32;

/// How many pairs the driver compares before it starts remembering them (bench-rt's
/// `EQ_UNMEMOIZED`).
pub(super) const UNMEMOIZED: i32 = 64;
/// The header's size in bytes.
pub(super) const HEADER: i32 = 12;

fn bin(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    b.let_(I32, Op::Bin(k, I32, x.into(), y.into()))
}

fn ld(b: &mut FuncBuilder, addr: impl Into<Operand>, offset: u32) -> LocalId {
    b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: addr.into(),
            offset,
        },
    )
}

fn st(b: &mut FuncBuilder, addr: impl Into<Operand>, offset: u32, v: impl Into<Operand>) {
    b.emit(Stmt::Store {
        mem: Mem::I32,
        addr: addr.into(),
        offset,
        value: v.into(),
    });
}

fn set(b: &mut FuncBuilder, dst: LocalId, op: Op) {
    b.emit(Stmt::Set { dst, op });
}

fn call(b: &mut FuncBuilder, f: crate::lir::FuncId, args: Vec<Operand>, results: usize) -> Vec<LocalId> {
    let dsts: Vec<LocalId> = (0..results).map(|_| b.local(I32)).collect();
    b.emit(Stmt::Call {
        dsts: dsts.clone(),
        callee: Callee::Func(f),
        args,
    });
    dsts
}

/// A mix of the two addresses, as a slot number once masked.
fn hash(b: &mut FuncBuilder, p: LocalId, q: LocalId) -> LocalId {
    let a = bin(b, BinKind::Mul, p, c32(0x9E37_79B1_u32 as i32));
    let c = bin(b, BinKind::Mul, q, c32(0x85EB_CA6B_u32 as i32));
    let h = bin(b, BinKind::Xor, a, c);
    let hi = bin(b, BinKind::ShrU, h, c32(15));
    bin(b, BinKind::Xor, h, hi)
}

/// The slot address of index `i` in `table`.
fn slot(b: &mut FuncBuilder, table: LocalId, i: LocalId) -> LocalId {
    let off = bin(b, BinKind::Shl, i, c32(3));
    bin(b, BinKind::Add, table, off)
}

/// `rt_memo_new() -> header`: an empty memo.
pub(super) fn memo_new() -> Func {
    let mut b = FuncBuilder::new("rt_memo_new", &[], &[I32], false);
    let hdr = call(&mut b, RAW_ALLOC, vec![c32(HEADER)], 1)[0];
    for off in [0, 4, 8] {
        st(&mut b, hdr, off, c32(0));
    }
    b.emit(Stmt::Return(vec![hdr.into()]));
    b.finish()
}

/// `rt_memo_free(header)`: the memo's table and header.
pub(super) fn memo_free() -> Func {
    let mut b = FuncBuilder::new("rt_memo_free", &[I32], &[], false);
    let hdr = b.param(0);
    let table = ld(&mut b, hdr, 0);
    b.if_(table, |b| {
        let cap = ld(b, hdr, 4);
        let bytes = bin(b, BinKind::Shl, cap, c32(3));
        call(b, RAW_FREE, vec![table.into(), bytes.into()], 0);
    });
    call(&mut b, RAW_FREE, vec![hdr.into(), c32(HEADER)], 0);
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `rt_memo_insert(header, p, q) -> i32`: 1 when the pair was new (now remembered), 0 when it was
/// there. The table doubles when it is half full.
pub(super) fn memo_insert() -> Func {
    let mut b = FuncBuilder::new("rt_memo_insert", &[I32, I32, I32], &[I32], false);
    let (hdr, p, q) = (b.param(0), b.param(1), b.param(2));
    let table = b.local(I32);
    let cap = b.local(I32);
    let count = ld(&mut b, hdr, 8);
    set(
        &mut b,
        table,
        Op::Load {
            mem: Mem::I32,
            addr: hdr.into(),
            offset: 0,
        },
    );
    set(
        &mut b,
        cap,
        Op::Load {
            mem: Mem::I32,
            addr: hdr.into(),
            offset: 4,
        },
    );
    let twice = bin(&mut b, BinKind::Shl, count, c32(1));
    let full = bin(&mut b, BinKind::GeU, twice, cap);
    b.if_(full, |b| {
        let none = b.let_(I32, Op::Un(UnKind::Eqz, I32, cap.into()));
        let doubled = bin(b, BinKind::Shl, cap, c32(1));
        let newcap = b.let_(
            I32,
            Op::Select {
                cond: none.into(),
                a: c32(64),
                b: doubled.into(),
            },
        );
        let bytes = bin(b, BinKind::Shl, newcap, c32(3));
        let fresh = call(b, RAW_ALLOC, vec![bytes.into()], 1)[0];
        b.emit(Stmt::Fill {
            dst: fresh.into(),
            byte: c32(0xFF),
            len: bytes.into(),
        });
        // Move every pair of the old table across.
        b.if_(table, |b| {
            let mask = bin(b, BinKind::Sub, newcap, c32(1));
            let i = b.let_(I32, Op::Move(c32(0)));
            b.block(|b, out| {
                b.loop_(|b, top| {
                    let done = bin(b, BinKind::GeU, i, cap);
                    b.emit(Stmt::BrIf {
                        cond: done.into(),
                        label: out,
                    });
                    let e = slot(b, table, i);
                    let eq = ld(b, e, 4);
                    let used = bin(b, BinKind::Ne, eq, c32(-1));
                    b.if_(used, |b| {
                        let ep = ld(b, e, 0);
                        let h = hash(b, ep, eq);
                        let idx = b.let_(I32, Op::Bin(BinKind::And, I32, h.into(), mask.into()));
                        b.block(|b, found| {
                            b.loop_(|b, probe| {
                                let s = slot(b, fresh, idx);
                                let sq = ld(b, s, 4);
                                let empty = bin(b, BinKind::Eq, sq, c32(-1));
                                b.if_(empty, |b| {
                                    st(b, s, 0, ep);
                                    st(b, s, 4, eq);
                                    b.emit(Stmt::Br(found));
                                });
                                let next = bin(b, BinKind::Add, idx, c32(1));
                                set(b, idx, Op::Bin(BinKind::And, I32, next.into(), mask.into()));
                                b.emit(Stmt::Br(probe));
                            });
                        });
                    });
                    set(b, i, Op::Bin(BinKind::Add, I32, i.into(), c32(1)));
                    b.emit(Stmt::Br(top));
                });
            });
            let old = bin(b, BinKind::Shl, cap, c32(3));
            call(b, RAW_FREE, vec![table.into(), old.into()], 0);
        });
        set(b, table, Op::Move(fresh.into()));
        set(b, cap, Op::Move(newcap.into()));
        st(b, hdr, 0, table);
        st(b, hdr, 4, cap);
    });
    let mask = bin(&mut b, BinKind::Sub, cap, c32(1));
    let h = hash(&mut b, p, q);
    let idx = b.let_(I32, Op::Bin(BinKind::And, I32, h.into(), mask.into()));
    b.loop_(|b, probe| {
        let s = slot(b, table, idx);
        let sq = ld(b, s, 4);
        let empty = bin(b, BinKind::Eq, sq, c32(-1));
        b.if_(empty, |b| {
            st(b, s, 0, p);
            st(b, s, 4, q);
            let n = ld(b, hdr, 8);
            let more = bin(b, BinKind::Add, n, c32(1));
            st(b, hdr, 8, more);
            b.emit(Stmt::Return(vec![c32(1)]));
        });
        let sp = ld(b, s, 0);
        let (same_p, same_q) = (bin(b, BinKind::Eq, sp, p), bin(b, BinKind::Eq, sq, q));
        let same = bin(b, BinKind::And, same_p, same_q);
        b.if_(same, |b| b.emit(Stmt::Return(vec![c32(0)])));
        let next = bin(b, BinKind::Add, idx, c32(1));
        set(b, idx, Op::Bin(BinKind::And, I32, next.into(), mask.into()));
        b.emit(Stmt::Br(probe));
    });
    b.emit(Stmt::Return(vec![c32(0)]));
    b.finish()
}
