//! `{<x>:<spec>}` (`format`) natively: hexadecimal, `toFixed`'s decimals and comma grouping, as
//! bench-rt's `fmt` prints them (bench-ir's `print` picks which). No format charges a cell; a
//! decimal format first guards its places (`Reserve`), as bench-rt's does. The decimals are the
//! exact decimal of `dec.rs` rounded half away from zero.

use super::R;
use super::dec::{DP, ND, SCRATCH_BYTES, TIES_UP, big, bin, c, c64, call, call0, inc, ld, narrow, st, until};
use super::equal::c32;
use super::fmt::digit_or_zero;
use super::fx::Fx;
use super::own::Ev;
use super::str_fn::StrFn;
use crate::lir::{BinKind, Func, FuncBuilder, FuncId, LocalId, Mem, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ExprId, ExprKind, FloatTy, IntTy, SrcSpan, Ty, TypeId, Value};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;
const I64: ScalarTy = ScalarTy::I64;
const F64: ScalarTy = ScalarTy::F64;

impl Fx<'_, '_> {
    /// `format(x, spec)`: `spec` is always a literal.
    pub fn format_value(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let spec = match self.f.expr(args[1]).map(|e| &e.kind) {
            Some(ExprKind::Lit(Value::Str(s))) => bench_rt::fmt::Format::parse(s),
            _ => return self.err("format with a spec that is not a literal", span),
        };
        let v = self.expr(args[0])?[0];
        if let Some(n) = spec.decimals {
            let site = self.site(&[TrapKind::Cells], span);
            self.em.emit(Stmt::Reserve { n: c32(n as i32), site });
        }
        let ty = tys[0];
        let text = match self.lw.ir.types.get(ty) {
            Some(Ty::Int(k)) => {
                let k = *k;
                if let Some(hex) = spec.hex {
                    let bits = self.int_bits(v, k);
                    let out = self.str_call(StrFn::Hex, vec![bits, c32(i32::from(hex.upper)), c32(hex.pad as i32)]);
                    return Ok(Ev::owned(vec![out]));
                }
                let signed = !matches!(k, IntTy::U32 | IntTy::U64);
                let digits = self.int_text(v, signed);
                match spec.decimals {
                    Some(n) if n > 0 => {
                        let padded = self.str_call(StrFn::Zeros, vec![digits, c32(n as i32)]);
                        self.drop_str(digits, span)?;
                        padded
                    }
                    _ => digits,
                }
            }
            Some(Ty::Float(f)) => {
                let single = matches!(f, FloatTy::F32);
                match spec.decimals {
                    Some(n) => {
                        let x = self.promote(v, if single { FloatTy::F32 } else { FloatTy::F64 });
                        self.fixed_text(x, n as i32, span)?
                    }
                    None => self.float_text(v, single, span)?,
                }
            }
            _ => return self.err("format of a value that is no number", span),
        };
        if !spec.commas {
            return Ok(Ev::owned(vec![text]));
        }
        let grouped = self.str_call(StrFn::Commas, vec![text]);
        self.drop_str(text, span)?;
        Ok(Ev::owned(vec![grouped]))
    }

    /// An integer slot as its two's complement at the type's width, in 64 bits.
    fn int_bits(&mut self, v: Operand, k: IntTy) -> Operand {
        let w = self.ext(v, false);
        let width = k.bits();
        if width >= 64 {
            return w;
        }
        let mask = c64((1i64 << width) - 1);
        self.em.tmp(I64, Op::Bin(BinKind::And, I64, w, mask))
    }

    /// The decimal text of an integer (`signed`: whether its slot reads as signed).
    pub(super) fn int_text(&mut self, v: Operand, signed: bool) -> Operand {
        let f = if self.operand_ty(v) == I64 {
            StrFn::IntShow64
        } else {
            StrFn::IntShow
        };
        self.str_call(f, vec![v, c32(i32::from(signed))])
    }

    /// Frees a string this code made.
    pub(super) fn drop_str(&mut self, s: Operand, span: SrcSpan) -> R<()> {
        let ty = self.lw.str_type(span)?;
        let heap = self.heap_of(ty, span)?;
        self.em.emit(Stmt::Drop { value: s, heap });
        Ok(())
    }

    /// Three scratch decimals, shaped like a string so its drop frees them.
    pub(super) fn scratch(&mut self) -> Operand {
        let size = SCRATCH_BYTES as i32 * 3;
        let scratch = self.em.local(I32);
        self.em.emit(Stmt::Alloc {
            dst: scratch,
            size: c32(size),
        });
        let sc = Operand::Local(scratch);
        self.store_u32(sc, 4, c32(size - 12));
        self.store_u32(sc, 8, c32(0));
        sc
    }

    /// `toFixed(n)` of an `f64`.
    fn fixed_text(&mut self, x: Operand, n: i32, span: SrcSpan) -> R<Operand> {
        let sc = self.scratch();
        let out = self.str_call(StrFn::ToFixed, vec![x, c32(n), sc]);
        self.drop_str(sc, span)?;
        Ok(out)
    }

    /// The shortest text of a float (`show`'s): `single` is whether `v` is an `f32`.
    pub(super) fn float_text(&mut self, v: Operand, single: bool, span: SrcSpan) -> R<Operand> {
        let from = if single { ScalarTy::F32 } else { F64 };
        let raw = self
            .em
            .tmp(if single { I32 } else { I64 }, Op::Reinterpret { from, a: v });
        let bits = if single { self.ext(raw, false) } else { raw };
        let sc = self.scratch();
        let out = self.str_call(StrFn::ShowFloat, vec![bits, c32(i32::from(single)), sc]);
        self.drop_str(sc, span)?;
        Ok(out)
    }
}

/// A new string of `len` ASCII bytes.
fn ascii(b: &mut FuncBuilder, len: impl Into<Operand>) -> LocalId {
    let len = len.into();
    let size = bin(b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    st(b, Mem::I32, p, 4, len);
    st(b, Mem::I32, p, 8, len);
    p
}

/// `str_hex(v, upper, pad) -> s`: the hexadecimal digits of the 64 bits `v`, zeros up to `pad`
/// digits (at least one digit).
pub(super) fn hex() -> Func {
    let mut b = FuncBuilder::new("str_hex", &[I64, I32, I32], &[I32], false);
    let (v, upper, pad) = (b.param(0), b.param(1), b.param(2));
    let digits = b.local(I32);
    b.set(digits, Op::Move(c(1)));
    let rest = b.let_(I64, Op::Bin(BinKind::ShrU, I64, v.into(), c64(4)));
    until(
        &mut b,
        |b| big(b, BinKind::Eq, rest, c64(0)),
        |b, _| {
            inc(b, digits, c(1));
            b.set(rest, Op::Bin(BinKind::ShrU, I64, rest.into(), c64(4)));
        },
    );
    let short = bin(&mut b, BinKind::LtS, digits, pad);
    let len = b.let_(
        I32,
        Op::Select {
            cond: short.into(),
            a: pad.into(),
            b: digits.into(),
        },
    );
    let p = ascii(&mut b, len);
    // `'a' - '9' - 1` (39) or `'A' - '9' - 1` (7) on top of `'0'` for a digit past nine.
    let letter = b.let_(
        I32,
        Op::Select {
            cond: upper.into(),
            a: c(7),
            b: c(39),
        },
    );
    let (i, left) = (b.local(I32), b.local(I64));
    b.set(left, Op::Move(v.into()));
    until(
        &mut b,
        |b| bin(b, BinKind::GeU, i, len),
        |b, _| {
            let d = b.let_(I64, Op::Bin(BinKind::And, I64, left.into(), c64(15)));
            let d = narrow(b, d);
            let over = bin(b, BinKind::GtU, d, c(9));
            let extra = bin(b, BinKind::Mul, over, letter);
            let ch = bin(b, BinKind::Add, d, c(48));
            let ch = bin(b, BinKind::Add, ch, extra);
            let at = bin(b, BinKind::Sub, len, i);
            let at = bin(b, BinKind::Add, p, at);
            st(b, Mem::I8U, at, 11, ch);
            b.set(left, Op::Bin(BinKind::ShrU, I64, left.into(), c64(4)));
            inc(b, i, c(1));
        },
    );
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_zeros(s, n) -> s'`: the ASCII string `s`, a point and `n` zeros.
pub(super) fn zeros() -> Func {
    let mut b = FuncBuilder::new("str_zeros", &[I32, I32], &[I32], false);
    let (s, n) = (b.param(0), b.param(1));
    let ls = ld(&mut b, Mem::I32, s, 4);
    let len = bin(&mut b, BinKind::Add, ls, n);
    let len = bin(&mut b, BinKind::Add, len, c(1));
    let p = ascii(&mut b, len);
    let (to, from) = (bin(&mut b, BinKind::Add, p, c(12)), bin(&mut b, BinKind::Add, s, c(12)));
    b.emit(Stmt::Copy {
        dst: to.into(),
        src: from.into(),
        len: ls.into(),
    });
    let point = bin(&mut b, BinKind::Add, to, ls);
    st(&mut b, Mem::I8U, point, 0, c(46));
    let rest = bin(&mut b, BinKind::Add, point, c(1));
    b.emit(Stmt::Fill {
        dst: rest.into(),
        byte: c(48),
        len: n.into(),
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_commas(s) -> s'`: the number text `s` with a comma every three digits of its integer
/// part (`inf` and `nan` have none).
pub(super) fn commas() -> Func {
    let mut b = FuncBuilder::new("str_commas", &[I32], &[I32], false);
    let s = b.param(0);
    let ls = ld(&mut b, Mem::I32, s, 4);
    let neg = b.local(I32);
    let some = bin(&mut b, BinKind::GtU, ls, c(0));
    b.if_(some, |b| {
        let first = ld(b, Mem::I8U, s, 12);
        let minus = bin(b, BinKind::Eq, first, c(45));
        b.set(neg, Op::Move(minus.into()));
    });
    // The end of the integer digits.
    let end = b.local(I32);
    b.set(end, Op::Move(neg.into()));
    until(
        &mut b,
        |b| {
            let stop = b.local(I32);
            b.set(stop, Op::Move(c(1)));
            let inside = bin(b, BinKind::LtU, end, ls);
            b.if_(inside, |b| {
                let at = bin(b, BinKind::Add, s, end);
                let x = ld(b, Mem::I8U, at, 12);
                let d = bin(b, BinKind::Sub, x, c(48));
                let other = bin(b, BinKind::GtU, d, c(9));
                b.set(stop, Op::Move(other.into()));
            });
            stop
        },
        |b, _| inc(b, end, c(1)),
    );
    let digits = bin(&mut b, BinKind::Sub, end, neg);
    let any = bin(&mut b, BinKind::GtU, digits, c(0));
    let less = bin(&mut b, BinKind::Sub, digits, any);
    let marks = bin(&mut b, BinKind::DivU, less, c(3));
    let len = bin(&mut b, BinKind::Add, ls, marks);
    let p = ascii(&mut b, len);
    let (i, w) = (b.local(I32), b.local(I32));
    until(
        &mut b,
        |b| bin(b, BinKind::GeU, i, ls),
        |b, _| {
            let past = bin(b, BinKind::GtU, i, neg);
            let inside = bin(b, BinKind::LtU, i, end);
            let left = bin(b, BinKind::Sub, end, i);
            let third = bin(b, BinKind::RemU, left, c(3));
            let at3 = bin(b, BinKind::Eq, third, c(0));
            let mark = bin(b, BinKind::And, past, inside);
            let mark = bin(b, BinKind::And, mark, at3);
            b.if_(mark, |b| {
                let to = bin(b, BinKind::Add, p, w);
                st(b, Mem::I8U, to, 12, c(44));
                inc(b, w, c(1));
            });
            let from = bin(b, BinKind::Add, s, i);
            let x = ld(b, Mem::I8U, from, 12);
            let to = bin(b, BinKind::Add, p, w);
            st(b, Mem::I8U, to, 12, x);
            inc(b, w, c(1));
            inc(b, i, c(1));
        },
    );
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_to_fixed(x, n, scratch) -> s`: `x` rounded to `n` places, a tie going away from zero (a
/// negative that rounds to zero keeps its sign); `nan`, `inf` and `1e21` and above print as `show`
/// does.
pub(super) fn to_fixed(assign_fn: FuncId, shift_fn: FuncId, round_fn: FuncId, show_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_to_fixed", &[F64, I32, I32], &[I32], false);
    let (x, n, d) = (b.param(0), b.param(1), b.param(2));
    let bits = b.let_(I64, Op::Reinterpret { from: F64, a: x.into() });
    let ab = b.let_(F64, Op::Un(UnKind::Abs, F64, x.into()));
    let small = b.let_(
        I32,
        Op::Bin(
            BinKind::Lt,
            F64,
            ab.into(),
            Operand::Const(crate::lir::Const::F64(1e21)),
        ),
    );
    let large = bin(&mut b, BinKind::Eq, small, c(0));
    b.if_(large, |b| {
        let r = call(b, show_fn, vec![bits.into(), c(0), d.into()]);
        b.emit(Stmt::Return(vec![r.into()]));
    });
    let e = big(&mut b, BinKind::ShrU, bits, c64(52));
    let e = big(&mut b, BinKind::And, e, c64(0x7ff));
    let mant = big(&mut b, BinKind::And, bits, c64((1 << 52) - 1));
    let e32 = narrow(&mut b, e);
    let (exp, m) = (b.local(I32), b.local(I64));
    b.set(exp, Op::Move(e32.into()));
    b.set(m, Op::Move(mant.into()));
    let denormal = bin(&mut b, BinKind::Eq, e32, c(0));
    b.if_else(
        denormal,
        |b| b.set(exp, Op::Move(c(1))),
        |b| {
            let full = big(b, BinKind::Or, mant, c64(1 << 52));
            b.set(m, Op::Move(full.into()));
        },
    );
    st(&mut b, Mem::I32, d, ND, c(0));
    st(&mut b, Mem::I32, d, DP, c(0));
    st(&mut b, Mem::I32, d, TIES_UP, c(1));
    let nonzero = big(&mut b, BinKind::Ne, m, c64(0));
    b.if_(nonzero, |b| {
        call0(b, assign_fn, vec![d.into(), m.into()]);
        let by = bin(b, BinKind::Sub, exp, c(1075));
        call0(b, shift_fn, vec![d.into(), by.into()]);
    });
    // Round at place `n` (`dec_round` leaves a place outside the digits alone: past their end the
    // places are zeros, and before their start the value is below half a unit of the last place).
    let dp = ld(&mut b, Mem::I32, d, DP);
    let keep = bin(&mut b, BinKind::Add, dp, n);
    call0(&mut b, round_fn, vec![d.into(), keep.into()]);
    let (nd, dp) = (ld(&mut b, Mem::I32, d, ND), ld(&mut b, Mem::I32, d, DP));
    // A value below half a unit of the last place has no digit in it.
    let neg = b.let_(
        I32,
        Op::Bin(BinKind::Lt, F64, x.into(), Operand::Const(crate::lir::Const::F64(0.0))),
    );
    let whole = bin(&mut b, BinKind::GtS, dp, c(0));
    let ints = b.let_(
        I32,
        Op::Select {
            cond: whole.into(),
            a: dp.into(),
            b: c(1),
        },
    );
    let places = bin(&mut b, BinKind::GtS, n, c(0));
    let n1 = bin(&mut b, BinKind::Add, n, c(1));
    let tail = bin(&mut b, BinKind::Mul, places, n1);
    let len = bin(&mut b, BinKind::Add, neg, ints);
    let len = bin(&mut b, BinKind::Add, len, tail);
    let p = ascii(&mut b, len);
    let w = b.local(I32);
    let put = |b: &mut FuncBuilder, byte: Operand| {
        let at = bin(b, BinKind::Add, p, w);
        st(b, Mem::I8U, at, 12, byte);
        inc(b, w, c(1));
    };
    b.if_(neg, |b| put(b, c(45)));
    let none = bin(&mut b, BinKind::Eq, whole, c(0));
    b.if_(none, |b| put(b, c(48)));
    let digits = |b: &mut FuncBuilder, from: Operand, to: Operand| {
        let i = b.let_(I32, Op::Move(from));
        until(
            b,
            |b| bin(b, BinKind::GeS, i, to),
            |b, _| {
                let x = digit_or_zero(b, d, i, nd);
                put(b, x.into());
                inc(b, i, c(1));
            },
        );
    };
    b.if_(whole, |b| digits(b, c(0), dp.into()));
    b.if_(places, |b| {
        put(b, c(46));
        let end = bin(b, BinKind::Add, dp, n);
        digits(b, dp.into(), end.into());
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}
