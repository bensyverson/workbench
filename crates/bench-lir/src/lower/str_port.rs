//! The string primitives with a native lowering besides `str_prim.rs`'s: `chars`,
//! `String(chars:)`, `String(units:)`, `contains`, `endsWith`, `indexOf`, `trim`, `trimStart`,
//! `trimEnd`, `slice`, `split`, `words`, `repeat`, `toInt` and a `Char`'s `isSpace` and `isDigit`.
//! Each charges the cells bench-rt does (`core.rs`: a string result counts by code point, a list
//! of strings by its length and their code points; `chars` and `String(...)` by the list's
//! length; `repeat` before it makes the text). The loops are in `str_more.rs`.

use super::R;
use super::equal::c32;
use super::fx::Fx;
use super::own::Ev;
use super::str_fn::StrFn;
use crate::lir::{BinKind, Callee, Mem, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ExprId, SrcSpan, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    fn str_call2(&mut self, f: StrFn, args: Vec<Operand>) -> (Operand, Operand) {
        let id = self.lw.str_fn(f);
        let (a, b) = (self.em.local(I32), self.em.local(I32));
        self.em.emit(Stmt::Call {
            dsts: vec![a, b],
            callee: Callee::Func(id),
            args,
        });
        (Operand::Local(a), Operand::Local(b))
    }

    fn charge_cells(&mut self, n: Operand, span: SrcSpan) {
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n, site });
    }

    /// Charges a count past 32 bits, as `Charge` would: counted in the run block, then `cells`.
    /// A budget that holds it still has no room for the text it counts, which is `memory`.
    fn charge_wide(&mut self, n: Operand, span: SrcSpan) {
        let block = self.em.tmp(I32, Op::RunBlock);
        let left = self.em.tmp(
            ScalarTy::I64,
            Op::Load {
                mem: Mem::I64,
                addr: block,
                offset: crate::run_block::CELLS_LEFT,
            },
        );
        let after = self
            .em
            .tmp(ScalarTy::I64, Op::Bin(BinKind::Sub, ScalarTy::I64, left, n));
        self.em.emit(Stmt::Store {
            mem: Mem::I64,
            addr: block,
            offset: crate::run_block::CELLS_LEFT,
            value: after,
        });
        let over = self.em.tmp(I32, Op::Bin(BinKind::GtU, ScalarTy::I64, n, left));
        self.trap_if(over, TrapKind::Cells, span);
        let never = self.em.local(I32);
        self.em.emit(Stmt::Alloc {
            dst: never,
            size: c32(-1),
        });
    }

    /// A list block of `n` 32-bit items (a string list or a character list), `(block, items)`.
    fn alloc_words(&mut self, n: Operand, ty: TypeId, span: SrcSpan) -> R<(Operand, Operand)> {
        let info = self.list_info(ty, span)?;
        let bytes = self.bin32(BinKind::Mul, n, c32(info.stride as i32));
        let size = self.bin32(BinKind::Add, bytes, c32(info.items_at as i32));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, n);
        self.store_u32(q, 8, n);
        let items = self.bin32(BinKind::Add, q, c32(info.items_at as i32));
        Ok((q, items))
    }

    /// A new list of the `n` characters of `s`.
    pub(super) fn chars_list(&mut self, s: Operand, n: Operand, ty: TypeId, span: SrcSpan) -> R<Operand> {
        let (q, items) = self.alloc_words(n, ty, span)?;
        let f = self.lw.str_fn(StrFn::CharsFill);
        self.em.emit(Stmt::Call {
            dsts: Vec::new(),
            callee: Callee::Func(f),
            args: vec![s, items],
        });
        Ok(q)
    }

    /// `s.chars`: a list of the code points, charged by its length.
    pub fn str_chars(&mut self, arg: ExprId, sty: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let s = ev.vals[0];
        let n = self.load_u32(s, 8);
        self.charge_cells(n, span);
        let q = self.chars_list(s, n, ty, span)?;
        self.release(&ev, sty, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `String(<chars>)`: the string of a list of characters, charged by the list's length.
    pub fn string_of_chars(&mut self, arg: ExprId, lty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let n = self.load_u32(ev.vals[0], 4);
        self.charge_cells(n, span);
        let out = self.str_call(StrFn::FromChars, vec![ev.vals[0], c32(0), n]);
        self.release(&ev, lty, span)?;
        Ok(Ev::owned(vec![out]))
    }

    /// `String(units: <list of u16>)`: the string, or `none` for a lone surrogate.
    pub fn string_of_units(&mut self, arg: ExprId, lty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let n = self.load_u32(ev.vals[0], 4);
        self.charge_cells(n, span);
        let out = self.str_call(StrFn::FromUnits, vec![ev.vals[0]]);
        let found = self.bin32(BinKind::Ne, out, c32(0));
        self.release(&ev, lty, span)?;
        Ok(Ev::owned(vec![found, out]))
    }

    /// `s.contains(p)`.
    pub fn str_contains(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let at = self.str_call(StrFn::Find, vec![evs[0].vals[0], evs[1].vals[0]]);
        let r = self.bin32(BinKind::GeS, at, c32(0));
        self.release(&evs[0], tys[0], span)?;
        self.release(&evs[1], tys[1], span)?;
        Ok(Ev::borrowed(vec![r]))
    }

    /// `s.endsWith(p)`.
    pub fn str_ends_with(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let r = self.str_call(StrFn::Ends, vec![evs[0].vals[0], evs[1].vals[0]]);
        self.release(&evs[0], tys[0], span)?;
        self.release(&evs[1], tys[1], span)?;
        Ok(Ev::borrowed(vec![r]))
    }

    /// `s.indexOf(p)`: the code point index of the first match, or `none`.
    pub fn str_index_of(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let s = evs[0].vals[0];
        let at = self.str_call(StrFn::Find, vec![s, evs[1].vals[0]]);
        let found = self.bin32(BinKind::GeS, at, c32(0));
        let safe = self.bin32(BinKind::Mul, at, found);
        let idx = self.str_call(StrFn::CpIndex, vec![s, safe]);
        self.release(&evs[0], tys[0], span)?;
        self.release(&evs[1], tys[1], span)?;
        Ok(Ev::borrowed(vec![found, idx]))
    }

    /// `s.trim()`, `s.trimStart()`, `s.trimEnd()` (`mode` bit 1 the start, bit 2 the end).
    pub fn str_trim(&mut self, arg: ExprId, sty: TypeId, mode: i32, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let s = ev.vals[0];
        let (lo, hi) = self.str_call2(StrFn::Trim, vec![s, c32(mode)]);
        let out = self.str_call(StrFn::Sub, vec![s, lo, hi]);
        let n = self.load_u32(out, 8);
        self.charge_cells(n, span);
        self.release(&ev, sty, span)?;
        Ok(Ev::owned(vec![out]))
    }

    /// `s.slice(a)` and `s.slice(a, b)` by code point, the bounds clamped into the string.
    pub fn str_slice(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let s = evs[0].vals[0];
        let n = self.load_u32(s, 8);
        let a = self.clamp_to(evs[1].vals[0], n);
        let b = match evs.get(2) {
            Some(e) => self.clamp_to(e.vals[0], n),
            None => n,
        };
        let forward = self.bin32(BinKind::LtU, a, b);
        let (from, to) = (
            self.str_call(StrFn::ByteAt, vec![s, a]),
            self.str_call(StrFn::ByteAt, vec![s, b]),
        );
        let sel = |fx: &mut Self, v: Operand| {
            fx.em.tmp(
                I32,
                Op::Select {
                    cond: forward,
                    a: v,
                    b: c32(0),
                },
            )
        };
        let (lo, hi) = (sel(self, from), sel(self, to));
        let out = self.str_call(StrFn::Sub, vec![s, lo, hi]);
        let cps = self.load_u32(out, 8);
        self.charge_cells(cps, span);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![out]))
    }

    /// `s.split(sep)`: the pieces between matches (each code point for an empty `sep`).
    pub fn str_split(&mut self, args: &[ExprId], tys: &[TypeId], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (s, sep) = (evs[0].vals[0], evs[1].vals[0]);
        let hits = self.str_call(StrFn::Count, vec![s, sep]);
        let (cs, csep) = (self.load_u32(s, 8), self.load_u32(sep, 8));
        let lsep = self.load_u32(sep, 4);
        let empty = self.bin32(BinKind::Eq, lsep, c32(0));
        let more = self.bin32(BinKind::Add, hits, c32(1));
        let pieces = self.em.tmp(
            I32,
            Op::Select {
                cond: empty,
                a: cs,
                b: more,
            },
        );
        // The list's length and the code points of its pieces.
        let lost = self.bin32(BinKind::Mul, hits, csep);
        let kept = self.bin32(BinKind::Sub, cs, lost);
        let in_pieces = self.em.tmp(
            I32,
            Op::Select {
                cond: empty,
                a: cs,
                b: kept,
            },
        );
        let cells = self.bin32(BinKind::Add, pieces, in_pieces);
        let (q, items) = self.alloc_words(pieces, ty, span)?;
        let f = self.lw.str_fn(StrFn::SplitFill);
        self.em.emit(Stmt::Call {
            dsts: Vec::new(),
            callee: Callee::Func(f),
            args: vec![s, sep, items],
        });
        self.charge_cells(cells, span);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![q]))
    }

    /// `s.words()`: the runs of non-whitespace.
    pub fn str_words(&mut self, arg: ExprId, sty: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let s = ev.vals[0];
        let (n, cps) = self.str_call2(StrFn::Words, vec![s, c32(0)]);
        let cells = self.bin32(BinKind::Add, n, cps);
        let (q, items) = self.alloc_words(n, ty, span)?;
        let f = self.lw.str_fn(StrFn::Words);
        let (dn, dc) = (self.em.local(I32), self.em.local(I32));
        self.em.emit(Stmt::Call {
            dsts: vec![dn, dc],
            callee: Callee::Func(f),
            args: vec![s, items],
        });
        self.charge_cells(cells, span);
        self.release(&ev, sty, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `s.repeat(k)`: charged `count * k` before the text is made; a negative `k` is 0. The byte
    /// count is computed in 64 bits and `memory` traps at the call when the block (the bytes plus
    /// the 12-byte header) would not fit 32: the prelude's 32-bit multiply would wrap and copy
    /// past it (leaf `yrNq1i`).
    pub fn str_repeat(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (s, k) = (evs[0].vals[0], evs[1].vals[0]);
        let neg = self.bin32(BinKind::LtS, k, c32(0));
        let k = self.em.tmp(
            I32,
            Op::Select {
                cond: neg,
                a: c32(0),
                b: k,
            },
        );
        let wide = |fx: &mut Self, x: Operand| {
            fx.em.tmp(
                ScalarTy::I64,
                Op::Convert {
                    from: I32,
                    to: ScalarTy::I64,
                    signed: false,
                    a: x,
                },
            )
        };
        // The byte count, in 64 bits: bytes plus the 12-byte header must stay 32-bit, or the
        // prelude's block wraps.
        let wk = wide(self, k);
        let wbytes = {
            let ls = self.load_u32(s, 4);
            let wls = wide(self, ls);
            self.em
                .tmp(ScalarTy::I64, Op::Bin(BinKind::Mul, ScalarTy::I64, wls, wk))
        };
        let cap = Operand::Const(crate::lir::Const::I64(0xFFFF_FFFF - 12));
        let over_bytes = self.em.tmp(I32, Op::Bin(BinKind::GtU, ScalarTy::I64, wbytes, cap));
        let n = self.load_u32(s, 8);
        let wn = wide(self, n);
        let prod = self.em.tmp(ScalarTy::I64, Op::Bin(BinKind::Mul, ScalarTy::I64, wn, wk));
        let cap = Operand::Const(crate::lir::Const::I64(0xFFFF_FFFF));
        let over = self.em.tmp(I32, Op::Bin(BinKind::GtU, ScalarTy::I64, prod, cap));
        self.em.open();
        self.charge_wide(prod, span);
        let then = self.em.close();
        let cells = self.em.tmp(
            I32,
            Op::Convert {
                from: ScalarTy::I64,
                to: I32,
                signed: false,
                a: prod,
            },
        );
        self.em.open();
        self.charge_cells(cells, span);
        let els = self.em.close();
        self.em.emit(Stmt::If {
            cond: over,
            then,
            els: Some(els),
        });
        // After the charge: past 2^32 code points the `cells` trap above is bench-rt's
        // (`repeat_past_u32_counts_the_whole_product`), and this one is only for a repeat whose
        // code points fit the budget but whose bytes would wrap the prelude's 32-bit multiply.
        self.trap_if(over_bytes, TrapKind::Memory, span);
        let out = self.str_call(StrFn::Repeat, vec![s, k]);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![out]))
    }

    /// `s.utf8`: the bytes of the text, charged one cell per 16.
    pub fn str_utf8(&mut self, arg: ExprId, sty: TypeId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let info = self.list_info(ty, span)?;
        let s = ev.vals[0];
        let n = self.load_u32(s, 4);
        let cells = self.bytes_cells(n);
        self.charge_cells(cells, span);
        let size = self.bin32(BinKind::Add, n, c32(info.items_at as i32));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, n);
        self.store_u32(q, 8, n);
        let to = self.bin32(BinKind::Add, q, c32(info.items_at as i32));
        let from = self.bin32(BinKind::Add, s, c32(12));
        self.em.emit(Stmt::Copy {
            dst: to,
            src: from,
            len: n,
        });
        self.release(&ev, sty, span)?;
        Ok(Ev::owned(vec![q]))
    }

    /// `String(utf8: <bytes>)`: the string, or `none` for bytes that are not UTF-8; charged one
    /// cell per byte.
    pub fn string_of_utf8(&mut self, arg: ExprId, bty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let n = self.load_u32(ev.vals[0], 4);
        self.charge_cells(n, span);
        let out = self.str_call(StrFn::FromUtf8, vec![ev.vals[0]]);
        let found = self.bin32(BinKind::Ne, out, c32(0));
        self.release(&ev, bty, span)?;
        Ok(Ev::owned(vec![found, out]))
    }

    /// `s.toInt()`: an `int?`.
    pub fn str_to_int(&mut self, arg: ExprId, sty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let (found, v) = self.str_call2(StrFn::ToInt, vec![ev.vals[0]]);
        self.release(&ev, sty, span)?;
        Ok(Ev::borrowed(vec![found, v]))
    }

    /// `s.toF64()`: an `f64?`, the nearest value to the decimal text (`dec.rs`).
    pub fn str_to_f64(&mut self, arg: ExprId, sty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let size = c32(super::dec::SCRATCH_BYTES as i32);
        let scratch = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: scratch, size });
        let sc = Operand::Local(scratch);
        self.store_u32(sc, 4, c32(super::dec::SCRATCH_BYTES as i32 - 12));
        self.store_u32(sc, 8, c32(0));
        let f = self.lw.str_fn(StrFn::ToF64);
        let (found, v) = (self.em.local(I32), self.em.local(ScalarTy::F64));
        self.em.emit(Stmt::Call {
            dsts: vec![found, v],
            callee: Callee::Func(f),
            args: vec![ev.vals[0], sc],
        });
        let heap = self.heap_of(sty, span)?;
        self.em.emit(Stmt::Drop { value: sc, heap });
        self.release(&ev, sty, span)?;
        Ok(Ev::borrowed(vec![Operand::Local(found), Operand::Local(v)]))
    }

    /// `c.isSpace` of a `Char`.
    pub fn char_is_space(&mut self, arg: ExprId) -> R<Ev> {
        let v = self.expr(arg)?[0];
        Ok(Ev::borrowed(vec![self.str_call(StrFn::IsSpace, vec![v])]))
    }

    /// `c.isDigit` of a `Char`: `0` to `9`.
    pub fn char_is_digit(&mut self, arg: ExprId) -> R<Ev> {
        let v = self.expr(arg)?[0];
        let d = self.bin32(BinKind::Sub, v, c32(48));
        Ok(Ev::borrowed(vec![self.bin32(BinKind::LtU, d, c32(10))]))
    }
}

#[allow(dead_code)]
fn _unused(_: UnKind) {}
