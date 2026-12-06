//! The changing core operations on a list that `push` does not cover: `removeFirst`, `removeLast`
//! (the item goes to `dst`), `truncate` and `swapAt`, as bench-rt's `change_list`. The list is made
//! unique first; none of them counts a cell, and a bad index or an empty list traps `index`.

use super::R;
use super::equal::c32;
use super::fx::{Fx, Vals};
use super::shape::{load, store};
use crate::lir::{BinKind, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ChangeOp, ExprId, LocalId, Place, SrcSpan, Ty};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    pub fn list_change(
        &mut self,
        op: ChangeOp,
        place: &Place,
        args: &[ExprId],
        dst: Option<LocalId>,
        span: SrcSpan,
    ) -> R<()> {
        let evs = self.evs(args)?;
        let t = self.walk(place, span, true)?;
        let crate::layout::Shape::Pointer { ty: lt, .. } = t.shape.clone() else {
            return self.err(format!("change {}", op.name()), span);
        };
        if !matches!(self.lw.ir.types.get(lt), Some(Ty::List { .. } | Ty::Bytes)) {
            return self.err(format!("change {}", op.name()), span);
        }
        let info = self.list_info(lt, span)?;
        let ptr = self.target_ptr(&t)?;
        let q = self.unique(ptr, info.heap);
        self.target_set_ptr(&t, q);
        let len = self.load_u32(q, 4);
        let (items_at, stride) = (info.items_at, info.stride);
        let slots = |fx: &mut Self, i: Operand| {
            let addr = fx.item_addr(q, i, stride);
            let dst = fx.em.locals_of(&info.item.flat);
            load(&mut fx.em, &info.item.shape, &dst, addr, items_at);
            let ops: Vals = dst.into_iter().map(Operand::Local).collect();
            (addr, ops)
        };
        match op {
            ChangeOp::SwapAt => {
                let (i, j) = (evs[0].vals[0], evs[1].vals[0]);
                // A negative index is a huge unsigned one: one test covers both ends.
                let bad_i = self.bin32(BinKind::GeU, i, len);
                let bad_j = self.bin32(BinKind::GeU, j, len);
                let bad = self.bin32(BinKind::Or, bad_i, bad_j);
                self.trap_if(bad, TrapKind::Index, span);
                let (addr_i, a) = slots(self, i);
                let (addr_j, b) = slots(self, j);
                store(&mut self.em, &info.item.shape, &b, addr_i, items_at);
                store(&mut self.em, &info.item.shape, &a, addr_j, items_at);
            }
            ChangeOp::RemoveFirst | ChangeOp::RemoveLast => {
                let empty = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, len));
                self.trap_if(empty, TrapKind::Index, span);
                let last = self.bin32(BinKind::Sub, len, c32(1));
                let at = if op == ChangeOp::RemoveFirst { c32(0) } else { last };
                let (addr, item) = slots(self, at);
                if let Some(d) = dst {
                    // The item leaves the list for the local, which owns it.
                    self.bind(d, span)?;
                    let target = self.local_slots(d, span)?;
                    self.assign(&target, &item);
                } else {
                    self.drop_vals(&info.item.shape, &item, span);
                }
                if op == ChangeOp::RemoveFirst {
                    let from = self.bin32(BinKind::Add, addr, c32((items_at + stride) as i32));
                    let to = self.bin32(BinKind::Add, addr, c32(items_at as i32));
                    let bytes = self.bin32(BinKind::Mul, last, c32(stride as i32));
                    self.em.emit(Stmt::Copy {
                        dst: to,
                        src: from,
                        len: bytes,
                    });
                }
                self.store_u32(q, 4, last);
            }
            ChangeOp::Truncate => {
                let n = evs[0].vals[0];
                let neg = self.bin32(BinKind::LtS, n, c32(0));
                let keep = self.em.tmp(
                    I32,
                    Op::Select {
                        cond: neg,
                        a: c32(0),
                        b: n,
                    },
                );
                let shorter = self.bin32(BinKind::LtU, keep, len);
                self.em.open();
                if info.item.shape.has_pointers() {
                    let extra = self.bin32(BinKind::Sub, len, keep);
                    self.counted_loop(extra, &mut |fx, k| {
                        let at = fx.bin32(BinKind::Add, keep, k);
                        let (_, item) = slots(fx, at);
                        fx.drop_vals(&info.item.shape, &item, span);
                    });
                }
                self.store_u32(q, 4, keep);
                let then = self.em.close();
                self.em.emit(Stmt::If {
                    cond: shorter,
                    then,
                    els: None,
                });
            }
            _ => return self.err(format!("change {}", op.name()), span),
        }
        Ok(())
    }
}
