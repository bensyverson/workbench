//! `contains`, `indexOf` and `lastIndexOf` on a list, natively: a scan with the item type's
//! SameValueZero compare (`equal.rs`). None counts a step or a cell, as in bench-rt.

use super::R;
use super::equal::{Ptrs, Z, c32};
use super::fx::Fx;
use super::own::Ev;
use super::shape::load;
use crate::lir::{BinKind, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, TypeId};

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    /// `list.contains(x)` (a `bool`), `list.indexOf(x)` and `list.lastIndexOf(x)` (an `int?`), where
    /// `x` has the list's item type.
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
            .eq_values(&mut self.em, et, &item, &evs[1].vals, Z::Zero, Ptrs::Call, span)?;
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
}
