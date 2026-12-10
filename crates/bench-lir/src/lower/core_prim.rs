//! The smaller primitives: `Bytes(count:)`, the uncharged helpers of the core bodies (`rawBytes`,
//! `charsOf`, `joinChars`) and `nameType`, the check of a value written under an untyped name.

use super::R;
use super::equal::c32;
use super::fx::Fx;
use super::map_fn::entry_addr;
use super::own::Ev;
use super::shape::{load, slots_of};
use super::str_fn::StrFn;
use crate::layout::Shape;
use crate::lir::{BinKind, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, Ty, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    /// `Bytes(count: n)`: `n` zero bytes (none for a negative `n`), charged before they are made.
    pub fn bytes_zeroed(&mut self, arg: ExprId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let n = self.expr(arg)?[0];
        let n = self.clamp_negative(n);
        let info = self.list_info(ty, span)?;
        let cells = self.cells_for(ty, n);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n: cells, site });
        let size = self.bin32(BinKind::Add, n, c32(info.items_at as i32));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, n);
        self.store_u32(q, 8, n);
        let items = self.bin32(BinKind::Add, q, c32(info.items_at as i32));
        self.em.emit(Stmt::Fill {
            dst: items,
            byte: c32(0),
            len: n,
        });
        Ok(Ev::owned(vec![q]))
    }

    fn clamp_negative(&mut self, n: Operand) -> Operand {
        let negative = self.bin32(BinKind::LtS, n, c32(0));
        self.em.tmp(
            I32,
            Op::Select {
                cond: negative,
                a: c32(0),
                b: n,
            },
        )
    }

    /// `rawBytes([u8])`: the same block, as a `Bytes`; no cells.
    pub fn raw_bytes(&mut self, arg: ExprId, lt: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        Ok(Ev::owned(self.own(ev, lt, span)?))
    }

    /// `charsOf(s)`: `s.chars`, uncharged.
    pub fn chars_of(&mut self, arg: ExprId, sty: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let s = ev.vals[0];
        let n = self.load_u32(s, 8);
        let q = self.chars_list(s, n, ty, span)?;
        self.release(&ev, sty, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `joinChars(cs, from, to)`: the text of the characters from `from` to `to`, both clamped
    /// into the list; uncharged.
    pub fn join_chars(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let list = evs[0].vals[0];
        let len = self.load_u32(list, 4);
        let from = self.clamp_negative(evs[1].vals[0]);
        let to = self.clamp_negative(evs[2].vals[0]);
        let least = |fx: &mut Self, a: Operand, b: Operand| {
            let under = fx.bin32(BinKind::LtU, a, b);
            fx.em.tmp(I32, Op::Select { cond: under, a, b })
        };
        let to = least(self, to, len);
        let from = least(self, from, to);
        let out = self.str_call(StrFn::FromChars, vec![list, from, to]);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![out]))
    }

    /// `nameType(table, name, value)`: traps `name-type` when `table` lists `name` and `value` is
    /// there and of a type the name does not carry (`[decide.value-write]`).
    pub fn name_type(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let info = self.lw.map_info(tys[0], span)?;
        let table = evs[0].vals[0];
        let pos = self.map_find(tys[0], table, &evs[1].vals, span)?;
        let listed = self.bin32(BinKind::GeS, pos, c32(0));
        // The value's presence and its case: an optional's flag leads the union's tag.
        let (present, tag) = match self.lw.ir.types.get(tys[2]) {
            Some(Ty::Opt(_)) => (evs[2].vals[0], evs[2].vals[1]),
            _ => (c32(1), evs[2].vals[0]),
        };
        let bad = self.em.local(I32);
        self.em.set(bad, Op::Move(c32(0)));
        let check = self.bin32(BinKind::And, listed, present);
        self.em.open();
        let Some(vs) = info.val_shape.clone() else {
            return self.err("a name type table with no forms", span);
        };
        let addr = entry_addr(&mut self.em, table, pos, info.stride);
        let entry = self.em.locals_of(&info.entry.flat);
        load(&mut self.em, &vs, &entry, addr, info.items_at);
        let Some(&slot) = slots_of(&vs).first() else {
            return self.err("a name type table with no forms", span);
        };
        let forms = Operand::Local(entry[slot as usize]);
        let Some(Ty::Map { val: value, .. }) = self.lw.ir.types.get(tys[0]) else {
            return self.err("a name type table that is no map", span);
        };
        let forms_info = self.list_info(*value, span)?;
        if !matches!(forms_info.item.shape, Shape::Scalar { .. }) {
            return self.err("a name type table with no forms", span);
        }
        self.em.set(bad, Op::Move(c32(1)));
        let n = self.load_u32(forms, 4);
        self.counted_loop(n, &mut |fx, i| {
            let at = fx.item_addr(forms, i, forms_info.stride);
            let form = fx.load_u32(at, forms_info.items_at);
            let hit = fx.bin32(BinKind::Eq, form, tag);
            fx.em.open();
            fx.em.set(bad, Op::Move(c32(0)));
            let then = fx.em.close();
            fx.em.emit(Stmt::If {
                cond: hit,
                then,
                els: None,
            });
        });
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: check,
            then,
            els: None,
        });
        self.trap_if(Operand::Local(bad), TrapKind::NameType, span);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::borrowed(Vec::new()))
    }
}
