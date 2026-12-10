//! The list primitives with a native lowering, each counting and trapping as bench-rt's does
//! (`core_list.rs`, `core_bytes.rs`): `get`, `first` and `last` (an optional item, no cells),
//! `reversed` and `indexed` (a new list, charged by its length before it is made) and `join` of
//! strings (reserved, then charged by the code points it makes). A `Bytes` is a list of `u8`
//! here (`list_info`), charged by `cells_for`.

use super::R;
use super::equal::c32;
use super::fx::{Fx, Vals};
use super::own::Ev;
use super::shape::{load, store};
use crate::lir::{BinKind, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

/// Which optional item a call reads.
#[derive(Clone, Copy)]
pub(super) enum At {
    /// The item at the argument's index (none when negative or past the end).
    Get,
    First,
    Last,
}

impl Fx<'_, '_> {
    /// `list.get(i)`, `list.first` and `list.last`: the item as an optional, borrowed from the
    /// list (counted when the list was a temporary).
    pub fn list_opt_item(&mut self, at: At, args: &[ExprId], tys: &[TypeId], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let info = self.list_info(tys[0], span)?;
        let p = evs[0].vals[0];
        let n = self.load_u32(p, 4);
        let (idx, found) = match at {
            At::Get => (evs[1].vals[0], self.bin32(BinKind::LtU, evs[1].vals[0], n)),
            At::First => (c32(0), self.bin32(BinKind::GtU, n, c32(0))),
            At::Last => {
                let last = self.bin32(BinKind::Sub, n, c32(1));
                (last, self.bin32(BinKind::GtU, n, c32(0)))
            }
        };
        let lay = self.lay_of(ty, span)?;
        let res = self.em.locals_of(&lay.flat);
        for (r, t) in res.iter().zip(&lay.flat) {
            self.em.set(*r, Op::Move(super::shape::zero(*t)));
        }
        if res.len() != 1 + info.item.flat.len() {
            return self.err("an optional item whose layout is not a flag and the item", span);
        }
        self.em.set(res[0], Op::Move(found));
        self.em.open();
        let addr = self.item_addr(p, idx, info.stride);
        let item = self.em.locals_of(&info.item.flat);
        load(&mut self.em, &info.item.shape, &item, addr, info.items_at);
        let vals: Vals = item.iter().map(|l| Operand::Local(*l)).collect();
        if evs[0].owned {
            self.dup_vals(&info.item.shape, &vals, span);
        }
        for (r, v) in res.iter().skip(1).zip(&vals) {
            self.em.set(*r, Op::Move(*v));
        }
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: found,
            then,
            els: None,
        });
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev {
            vals: res.into_iter().map(Operand::Local).collect(),
            owned: evs[0].owned,
        })
    }

    /// `list.reversed`: a new list of the items from the last, charged by its length first.
    pub fn list_reversed(&mut self, arg: ExprId, lt: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let info = self.list_info(ty, span)?;
        let list = ev.vals[0];
        let n = self.load_u32(list, 4);
        let site = self.site(&[TrapKind::Cells], span);
        let cells = self.cells_for(lt, n);
        self.em.emit(Stmt::Charge { n: cells, site });
        let q = self.alloc_list(n, &info);
        let (shape, flat, stride, items_at) = (
            info.item.shape.clone(),
            info.item.flat.clone(),
            info.stride,
            info.items_at,
        );
        self.counted_loop(n, &mut |fx, i| {
            let last = fx.bin32(BinKind::Sub, n, c32(1));
            let from_ix = fx.bin32(BinKind::Sub, last, i);
            let src = fx.item_addr(list, from_ix, stride);
            let vals = fx.em.locals_of(&flat);
            load(&mut fx.em, &shape, &vals, src, items_at);
            let vals: Vals = vals.into_iter().map(Operand::Local).collect();
            fx.dup_vals(&shape, &vals, span);
            let dst = fx.item_addr(q, i, stride);
            store(&mut fx.em, &shape, &vals, dst, items_at);
        });
        self.release(&ev, lt, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `list.indexed`: a list of `(index, item)` tuples, charged by the list's length first.
    pub fn list_indexed(&mut self, arg: ExprId, lt: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let src_info = self.list_info(lt, span)?;
        let info = self.list_info(ty, span)?;
        if info.item.flat.len() != 1 + src_info.item.flat.len() {
            return self.err("an indexed pair whose layout is not the index and the item", span);
        }
        let list = ev.vals[0];
        let n = self.load_u32(list, 4);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n, site });
        let q = self.alloc_list(n, &info);
        let (pair, item, flat) = (
            info.item.shape.clone(),
            src_info.item.shape.clone(),
            src_info.item.flat.clone(),
        );
        let (stride, items_at) = (info.stride, info.items_at);
        let (src_stride, src_at) = (src_info.stride, src_info.items_at);
        self.counted_loop(n, &mut |fx, i| {
            let src = fx.item_addr(list, i, src_stride);
            let vals = fx.em.locals_of(&flat);
            load(&mut fx.em, &item, &vals, src, src_at);
            let mut all: Vals = vec![i];
            all.extend(vals.into_iter().map(Operand::Local));
            fx.dup_vals(&item, &all[1..], span);
            let dst = fx.item_addr(q, i, stride);
            store(&mut fx.em, &pair, &all, dst, items_at);
        });
        self.release(&ev, lt, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `strings.join(sep)`: reserved for the code points it makes, built, then charged them (as
    /// bench-rt's `guard` and `charge`).
    pub fn list_join(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (list, sep) = (evs[0].vals[0], evs[1].vals[0]);
        let n = self.load_u32(list, 4);
        let (bytes, cps) = (self.em.local(I32), self.em.local(I32));
        self.em.set(bytes, Op::Move(c32(0)));
        self.em.set(cps, Op::Move(c32(0)));
        self.counted_loop(n, &mut |fx, i| {
            let at = fx.item_addr(list, i, 4);
            let s = fx.load_u32(at, 12);
            let (b, c) = (fx.load_u32(s, 4), fx.load_u32(s, 8));
            fx.em.set(bytes, Op::Bin(BinKind::Add, I32, Operand::Local(bytes), b));
            fx.em.set(cps, Op::Bin(BinKind::Add, I32, Operand::Local(cps), c));
        });
        let (sep_bytes, sep_cps) = (self.load_u32(sep, 4), self.load_u32(sep, 8));
        let some = self.bin32(BinKind::GtU, n, c32(0));
        let less = self.bin32(BinKind::Sub, n, c32(1));
        let gaps = self.em.tmp(
            I32,
            Op::Select {
                cond: some,
                a: less,
                b: c32(0),
            },
        );
        let sep_made = self.bin32(BinKind::Mul, sep_cps, gaps);
        let made = self.bin32(BinKind::Add, Operand::Local(cps), sep_made);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Reserve { n: made, site });
        let sep_len = self.bin32(BinKind::Mul, sep_bytes, gaps);
        let total = self.bin32(BinKind::Add, Operand::Local(bytes), sep_len);
        let size = self.bin32(BinKind::Add, total, c32(12));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, total);
        self.store_u32(q, 8, made);
        let w = self.em.local(I32);
        self.em.set(w, Op::Move(c32(0)));
        self.counted_loop(n, &mut |fx, i| {
            let later = fx.bin32(BinKind::Ne, i, c32(0));
            fx.em.open();
            let to = fx.bin32(BinKind::Add, q, Operand::Local(w));
            let to = fx.bin32(BinKind::Add, to, c32(12));
            let from = fx.bin32(BinKind::Add, sep, c32(12));
            fx.em.emit(Stmt::Copy {
                dst: to,
                src: from,
                len: sep_bytes,
            });
            fx.em.set(w, Op::Bin(BinKind::Add, I32, Operand::Local(w), sep_bytes));
            let then = fx.em.close();
            fx.em.emit(Stmt::If {
                cond: later,
                then,
                els: None,
            });
            let at = fx.item_addr(list, i, 4);
            let s = fx.load_u32(at, 12);
            let len = fx.load_u32(s, 4);
            let to = fx.bin32(BinKind::Add, q, Operand::Local(w));
            let to = fx.bin32(BinKind::Add, to, c32(12));
            let from = fx.bin32(BinKind::Add, s, c32(12));
            fx.em.emit(Stmt::Copy {
                dst: to,
                src: from,
                len,
            });
            fx.em.set(w, Op::Bin(BinKind::Add, I32, Operand::Local(w), len));
        });
        self.em.emit(Stmt::Charge { n: made, site });
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![q]))
    }

    /// A list block of `n` items with its count and capacity set and the items unwritten.
    fn alloc_list(&mut self, n: Operand, info: &super::list::ListInfo) -> Operand {
        let bytes = if info.stride == 1 {
            n
        } else {
            self.bin32(BinKind::Mul, n, c32(info.stride as i32))
        };
        let size = self.bin32(BinKind::Add, bytes, c32(info.items_at as i32));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, n);
        self.store_u32(q, 8, n);
        q
    }
}
