//! `contains`, `indexOf` and `lastIndexOf` on a list, natively: a scan with the item type's
//! SameValueZero compare (`equal.rs`). None counts a step or a cell, as in bench-rt.

use super::R;
use super::equal::{Ptrs, Z, c32};
use super::fx::Fx;
use super::own::Ev;
use super::shape::load;
use crate::lir::{BinKind, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, Ty, TypeId};

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    /// `list.contains(x)` (a `bool`), `list.indexOf(x)` and `list.lastIndexOf(x)` (an `int?`), where
    /// `x` has the list's item type (a `Bytes`' is `u8`).
    pub fn list_find(&mut self, name: &str, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (lt, et) = (tys[0], tys[1]);
        let info = self.list_info(lt, span)?;
        let list = evs[0].vals[0];
        let len = self.load_u32(list, 4);
        let (found, idx, i) = (self.em.local(I32), self.em.local(I32), self.em.local(I32));
        let last = name == "lastIndexOf";
        // Locals are zero only on entry: a scan inside a loop starts over.
        self.em.set(found, Op::Move(c32(0)));
        self.em.set(idx, Op::Move(c32(0)));
        self.em.set(i, Op::Move(if last { len } else { c32(0) }));
        let (brk, top) = (self.em.label(), self.em.label());
        self.em.open();
        self.em.open();
        let iv = Operand::Local(i);
        let done = if last {
            self.bin32(BinKind::Eq, iv, c32(0))
        } else {
            self.bin32(BinKind::GeU, iv, len)
        };
        self.em.emit(Stmt::BrIf { cond: done, label: brk });
        if last {
            self.em.set(i, Op::Bin(BinKind::Sub, I32, iv, c32(1)));
        }
        let addr = self.item_addr(list, iv, info.stride);
        let dst = self.em.locals_of(&info.item.flat);
        load(&mut self.em, &info.item.shape, &dst, addr, info.items_at);
        let item: Vec<Operand> = dst.into_iter().map(Operand::Local).collect();
        let hit = self
            .lw
            .eq_copies(&mut self.em, et, &item, &evs[1].vals, Z::Zero, Ptrs::Call, span)?;
        self.em.open();
        self.em.set(found, Op::Move(c32(1)));
        self.em.set(idx, Op::Move(iv));
        self.em.emit(Stmt::Br(brk));
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: hit,
            then,
            els: None,
        });
        if !last {
            self.em.set(i, Op::Bin(BinKind::Add, I32, iv, c32(1)));
        }
        self.em.emit(Stmt::Br(top));
        let body = self.em.close();
        self.em.emit(Stmt::Loop { label: top, body });
        let outer = self.em.close();
        self.em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
        self.release(&evs[0], lt, span)?;
        self.release(&evs[1], et, span)?;
        let out = if name == "contains" {
            vec![Operand::Local(found)]
        } else {
            vec![Operand::Local(found), Operand::Local(idx)]
        };
        Ok(Ev::borrowed(out))
    }

    /// `list.startsWith(prefix)` and `list.startsWith(prefix, at)`: whether the prefix's items
    /// are the list's from `at` (a negative one is 0), by IEEE equality. No cells.
    pub fn list_starts_with(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (info, other) = (self.list_info(tys[0], span)?, self.list_info(tys[1], span)?);
        let elem = match self.lw.ir.types.get(tys[0]) {
            Some(Ty::List { elem, .. }) => Some(*elem),
            _ => None,
        };
        let (xs, ys) = (evs[0].vals[0], evs[1].vals[0]);
        let (len, n) = (self.load_u32(xs, 4), self.load_u32(ys, 4));
        let at = match evs.get(2) {
            Some(e) => {
                let v = e.vals[0];
                let negative = self.bin32(BinKind::LtS, v, c32(0));
                self.em.tmp(
                    I32,
                    Op::Select {
                        cond: negative,
                        a: c32(0),
                        b: v,
                    },
                )
            }
            None => c32(0),
        };
        let inside = self.bin32(BinKind::LeU, at, len);
        let room = self.bin32(BinKind::Sub, len, at);
        let fits = self.bin32(BinKind::GeU, room, n);
        let ok = self.em.local(I32);
        let both = self.bin32(BinKind::And, inside, fits);
        self.em.set(ok, Op::Move(both));
        let i = self.em.local(I32);
        self.em.set(i, Op::Move(c32(0)));
        let (brk, top) = (self.em.label(), self.em.label());
        self.em.open();
        self.em.open();
        let iv = Operand::Local(i);
        let past = self.bin32(BinKind::GeU, iv, n);
        let failed = self.bin32(BinKind::Eq, Operand::Local(ok), c32(0));
        let done = self.bin32(BinKind::Or, past, failed);
        self.em.emit(Stmt::BrIf { cond: done, label: brk });
        let k = self.bin32(BinKind::Add, at, iv);
        let (xa, ya) = (self.item_addr(xs, k, info.stride), self.item_addr(ys, iv, other.stride));
        let x = self.em.locals_of(&info.item.flat);
        load(&mut self.em, &info.item.shape, &x, xa, info.items_at);
        let y = self.em.locals_of(&other.item.flat);
        load(&mut self.em, &other.item.shape, &y, ya, other.items_at);
        let x: Vec<Operand> = x.into_iter().map(Operand::Local).collect();
        let y: Vec<Operand> = y.into_iter().map(Operand::Local).collect();
        // A `Bytes`' items are its bytes; a list's compare by its item type.
        let same = match elem {
            Some(et) => self.lw.eq_copies(&mut self.em, et, &x, &y, Z::Ieee, Ptrs::Call, span)?,
            None => self.bin32(BinKind::Eq, x[0], y[0]),
        };
        self.em.set(ok, Op::Move(same));
        self.em.set(i, Op::Bin(BinKind::Add, I32, iv, c32(1)));
        self.em.emit(Stmt::Br(top));
        let body = self.em.close();
        self.em.emit(Stmt::Loop { label: top, body });
        let outer = self.em.close();
        self.em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::borrowed(vec![Operand::Local(ok)]))
    }
}
