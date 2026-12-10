//! `slice` on a list or `Bytes`, natively, as bench-rt's `slice`: the bounds clamp into `0..=count`
//! (a negative one is 0; it never traps on a range), a range that ends before it starts is empty,
//! and the range's length is charged as cells before the new block is made. The items are copied
//! and each pointer in them gains a count.

use super::R;
use super::equal::c32;
use super::fx::{Fx, Vals};
use super::own::Ev;
use super::shape::load;
use crate::lir::{BinKind, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    /// `x` clamped into `0..=n`.
    pub(super) fn clamp_to(&mut self, x: Operand, n: Operand) -> Operand {
        let neg = self.bin32(BinKind::LtS, x, c32(0));
        let nonneg = self.em.tmp(
            I32,
            Op::Select {
                cond: neg,
                a: c32(0),
                b: x,
            },
        );
        let inside = self.bin32(BinKind::LtU, nonneg, n);
        self.em.tmp(
            I32,
            Op::Select {
                cond: inside,
                a: nonneg,
                b: n,
            },
        )
    }

    /// `list.slice(a)` and `list.slice(a, b)` of a list or `Bytes` (`tys[0]`): a new list.
    pub fn list_slice(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (lt, info) = (tys[0], self.list_info(tys[0], span)?);
        let list = evs[0].vals[0];
        let n = self.load_u32(list, 4);
        let a = self.clamp_to(evs[1].vals[0], n);
        let b = match evs.get(2) {
            Some(e) => self.clamp_to(e.vals[0], n),
            None => n,
        };
        let forward = self.bin32(BinKind::LtU, a, b);
        let diff = self.bin32(BinKind::Sub, b, a);
        let count = self.em.tmp(
            I32,
            Op::Select {
                cond: forward,
                a: diff,
                b: c32(0),
            },
        );
        let site = self.site(&[TrapKind::Cells], span);
        let cells = self.cells_for(lt, count);
        self.em.emit(Stmt::Charge { n: cells, site });
        let bytes = if info.stride == 1 {
            count
        } else {
            self.bin32(BinKind::Mul, count, c32(info.stride as i32))
        };
        let size = self.bin32(BinKind::Add, bytes, c32(info.items_at as i32));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, count);
        self.store_u32(q, 8, count);
        if info.item.shape.has_pointers() {
            let (shape, stride, items_at) = (info.item.shape.clone(), info.stride, info.items_at);
            self.counted_loop(count, &mut |fx, i| {
                let k = fx.bin32(BinKind::Add, a, i);
                let src = fx.item_addr(list, k, stride);
                let dst = fx.em.locals_of(&info.item.flat);
                load(&mut fx.em, &shape, &dst, src, items_at);
                let vals: Vals = dst.into_iter().map(Operand::Local).collect();
                fx.dup_vals(&shape, &vals, span);
            });
        }
        let from = {
            let at = self.item_addr(list, a, info.stride);
            self.bin32(BinKind::Add, at, c32(info.items_at as i32))
        };
        let to = self.bin32(BinKind::Add, q, c32(info.items_at as i32));
        self.em.emit(Stmt::Copy {
            dst: to,
            src: from,
            len: bytes,
        });
        self.release(&evs[0], lt, span)?;
        Ok(Ev::owned(vec![q]))
    }
}
