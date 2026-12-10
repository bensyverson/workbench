//! `startsWith`, `replace`, `units` and `show` of an integer on strings, natively (`str_fn.rs`
//! holds the loops), charging the cells bench-rt charges: `replace` reserves and then charges the
//! code points of the text it makes, `units` charges the UTF-16 units it makes, `startsWith` and
//! `show` charge nothing.

use super::R;
use super::equal::c32;
use super::fx::Fx;
use super::own::Ev;
use super::str_fn::StrFn;
use crate::lir::{BinKind, Callee, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    pub(super) fn str_call(&mut self, f: StrFn, args: Vec<Operand>) -> Operand {
        let id = self.lw.str_fn(f);
        let out = self.em.local(I32);
        self.em.emit(Stmt::Call {
            dsts: vec![out],
            callee: Callee::Func(id),
            args,
        });
        Operand::Local(out)
    }

    /// `s.startsWith(p)` (a `bool`).
    pub fn str_starts_with(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let r = self.str_call(StrFn::Starts, vec![evs[0].vals[0], evs[1].vals[0]]);
        self.release(&evs[0], tys[0], span)?;
        self.release(&evs[1], tys[1], span)?;
        Ok(Ev::borrowed(vec![r]))
    }

    /// `s.replace(old, new)`: every match of `old` replaced; an empty `old` gives `s`'s text.
    pub fn str_replace(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (s, old, new) = (evs[0].vals[0], evs[1].vals[0], evs[2].vals[0]);
        let hits = self.str_call(StrFn::Count, vec![s, old]);
        // The code points of the result: `s`'s, less the matches' and plus the replacements'.
        let (cs, co, cn) = (self.load_u32(s, 8), self.load_u32(old, 8), self.load_u32(new, 8));
        let delta = self.bin32(BinKind::Sub, cn, co);
        let grow = self.bin32(BinKind::Mul, hits, delta);
        let made = self.bin32(BinKind::Add, cs, grow);
        let site = self.site(&[TrapKind::Cells], span);
        // bench-rt makes no check for an empty `old` (the text is `s`'s, charged below).
        let lo = self.load_u32(old, 4);
        let empty = self.bin32(BinKind::Eq, lo, c32(0));
        let check = self.em.tmp(
            I32,
            Op::Select {
                cond: empty,
                a: c32(0),
                b: made,
            },
        );
        self.em.emit(Stmt::Reserve { n: check, site });
        let out = self.str_call(StrFn::Replace, vec![s, old, new, hits, made]);
        self.em.emit(Stmt::Charge { n: made, site });
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![out]))
    }

    /// `s.units` (a `[u16]`, whose type is `ty`): one item per UTF-16 code unit.
    pub fn str_units(&mut self, arg: ExprId, sty: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let info = self.list_info(ty, span)?;
        let s = ev.vals[0];
        let n = self.str_call(StrFn::UnitsCount, vec![s]);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n, site });
        let bytes = self.bin32(BinKind::Mul, n, c32(info.stride as i32));
        let size = self.bin32(BinKind::Add, bytes, c32(info.items_at as i32));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, n);
        self.store_u32(q, 8, n);
        let items = self.bin32(BinKind::Add, q, c32(info.items_at as i32));
        self.str_call(StrFn::UnitsFill, vec![s, items]);
        self.release(&ev, sty, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `show(x)` of an integer: its decimal text. `signed` is whether it reads as an `i32`.
    pub fn int_show(&mut self, arg: ExprId, signed: bool) -> R<Ev> {
        let v = self.expr(arg)?[0];
        let flag = c32(i32::from(signed));
        let f = if self.operand_ty(v) == ScalarTy::I64 {
            StrFn::IntShow64
        } else {
            StrFn::IntShow
        };
        Ok(Ev::owned(vec![self.str_call(f, vec![v, flag])]))
    }

    /// `show(x)` of a `Char`: the one-character string.
    pub fn char_show(&mut self, arg: ExprId) -> R<Ev> {
        let v = self.expr(arg)?[0];
        Ok(Ev::owned(vec![self.str_call(StrFn::CharStr, vec![v])]))
    }
}
