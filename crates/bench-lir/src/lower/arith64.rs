//! `i64` and `u64`: an `i64` operand holds the value (a `u64` its bits), operations are checked in
//! the operand's own width with the carry or the check a multiply needs, and a conversion to or from
//! another width or an `f64` follows bench-rt's `conversion` rule (`[num.convert]`).

use super::fx::Fx;
use super::{NotCompiled, R};
use crate::lir::{BinKind, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ConvKind, FloatTy, IntOp, IntTy, SrcSpan, Ty, TypeId};
use bench_rt::TrapKind;

use ScalarTy::{F64, I32, I64};

fn c64(n: i64) -> Operand {
    Operand::Const(Const::I64(n))
}

/// The two numbers an `f64` holds that bound a 64-bit integer type's values from above: 2^63 and 2^64.
const TWO_63: f64 = 9223372036854775808.0;
const TWO_64: f64 = 18446744073709551616.0;

impl Fx<'_, '_> {
    /// The scalar type of an operand.
    pub fn operand_ty(&self, a: Operand) -> ScalarTy {
        match a {
            Operand::Local(l) => self.em.locals[l.0 as usize],
            Operand::Const(c) => c.ty(),
        }
    }

    fn select64(&mut self, cond: Operand, a: Operand, b: Operand) -> Operand {
        self.em.tmp(I64, Op::Select { cond, a, b })
    }

    fn is_zero64(&mut self, a: Operand) -> Operand {
        self.em.tmp(I32, Op::Un(UnKind::Eqz, I64, a))
    }

    /// `a + b` and whether it overflowed.
    fn add_flag(&mut self, ity: IntTy, a: Operand, b: Operand) -> (Operand, Operand) {
        let r = self.bin(BinKind::Add, I64, a, b);
        let ov = if ity.signed() {
            // The operands share a sign and the result does not.
            let (x, y) = (self.bin(BinKind::Xor, I64, a, r), self.bin(BinKind::Xor, I64, b, r));
            let both = self.bin(BinKind::And, I64, x, y);
            self.bin(BinKind::LtS, I64, both, c64(0))
        } else {
            self.bin(BinKind::LtU, I64, r, a)
        };
        (r, ov)
    }

    /// `a - b` and whether it overflowed.
    fn sub_flag(&mut self, ity: IntTy, a: Operand, b: Operand) -> (Operand, Operand) {
        let r = self.bin(BinKind::Sub, I64, a, b);
        let ov = if ity.signed() {
            // The operands differ in sign and the result's sign is not `a`'s.
            let (x, y) = (self.bin(BinKind::Xor, I64, a, b), self.bin(BinKind::Xor, I64, a, r));
            let both = self.bin(BinKind::And, I64, x, y);
            self.bin(BinKind::LtS, I64, both, c64(0))
        } else {
            self.bin(BinKind::LtU, I64, a, b)
        };
        (r, ov)
    }

    /// `a * b` and whether it overflowed: the product divided back by `a` must give `b`. A divisor
    /// that would trap (`0`, and `-1` for a signed type) is replaced by `1`, and those two are
    /// checked on their own.
    fn mul_flag(&mut self, ity: IntTy, a: Operand, b: Operand) -> (Operand, Operand) {
        let r = self.bin(BinKind::Mul, I64, a, b);
        let zero = self.is_zero64(a);
        if ity.signed() {
            let minus_one = self.bin(BinKind::Eq, I64, a, c64(-1));
            let special = self.bin(BinKind::Or, I32, zero, minus_one);
            let safe = self.select64(special, c64(1), a);
            let back = self.bin(BinKind::DivS, I64, r, safe);
            let differs = self.bin(BinKind::Ne, I64, back, b);
            let plain = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, special));
            let lost = self.bin(BinKind::And, I32, plain, differs);
            let is_min = self.bin(BinKind::Eq, I64, b, c64(i64::MIN));
            let neg_min = self.bin(BinKind::And, I32, minus_one, is_min);
            (r, self.bin(BinKind::Or, I32, lost, neg_min))
        } else {
            let safe = self.select64(zero, c64(1), a);
            let back = self.bin(BinKind::DivU, I64, r, safe);
            let differs = self.bin(BinKind::Ne, I64, back, b);
            let nonzero = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, zero));
            (r, self.bin(BinKind::And, I32, nonzero, differs))
        }
    }

    /// One integer operation on `i64` or `u64` operands.
    pub(super) fn int_op64(&mut self, op: IntOp, ity: IntTy, a: Operand, b: Option<Operand>, span: SrcSpan) -> Operand {
        let sg = ity.signed();
        let b = b.unwrap_or(c64(0));
        let (min, max) = (c64(i64::MIN), c64(i64::MAX));
        match op {
            IntOp::Add | IntOp::Sub | IntOp::Mul => {
                let (r, ov) = match op {
                    IntOp::Add => self.add_flag(ity, a, b),
                    IntOp::Sub => self.sub_flag(ity, a, b),
                    _ => self.mul_flag(ity, a, b),
                };
                self.trap_if(ov, TrapKind::Overflow, span);
                r
            }
            IntOp::Neg => {
                let ov = if sg {
                    self.bin(BinKind::Eq, I64, a, min)
                } else {
                    self.bin(BinKind::Ne, I64, a, c64(0))
                };
                self.trap_if(ov, TrapKind::Overflow, span);
                self.bin(BinKind::Sub, I64, c64(0), a)
            }
            IntOp::Abs if !sg => a,
            IntOp::Abs => {
                let ov = self.bin(BinKind::Eq, I64, a, min);
                self.trap_if(ov, TrapKind::Overflow, span);
                let neg = self.bin(BinKind::LtS, I64, a, c64(0));
                let n = self.bin(BinKind::Sub, I64, c64(0), a);
                self.select64(neg, n, a)
            }
            IntOp::Div | IntOp::Rem => {
                let zero = self.is_zero64(b);
                self.trap_if(zero, TrapKind::DivisionByZero, span);
                let k = match (op == IntOp::Div, sg) {
                    (true, true) => BinKind::DivS,
                    (true, false) => BinKind::DivU,
                    (false, true) => BinKind::RemS,
                    (false, false) => BinKind::RemU,
                };
                if sg && op == IntOp::Div {
                    let m = self.bin(BinKind::Eq, I64, a, min);
                    let n = self.bin(BinKind::Eq, I64, b, c64(-1));
                    let bad = self.bin(BinKind::And, I32, m, n);
                    self.trap_if(bad, TrapKind::Overflow, span);
                }
                self.bin(k, I64, a, b)
            }
            IntOp::Pow => self.int_pow64(ity, a, b, span),
            IntOp::AddW => self.bin(BinKind::Add, I64, a, b),
            IntOp::SubW => self.bin(BinKind::Sub, I64, a, b),
            IntOp::MulW => self.bin(BinKind::Mul, I64, a, b),
            IntOp::AddS | IntOp::SubS => {
                let (r, ov) = if op == IntOp::AddS {
                    self.add_flag(ity, a, b)
                } else {
                    self.sub_flag(ity, a, b)
                };
                let limit = match (sg, op == IntOp::AddS) {
                    (true, _) => {
                        let neg = self.bin(BinKind::LtS, I64, a, c64(0));
                        self.select64(neg, min, max)
                    }
                    (false, true) => c64(-1),
                    (false, false) => c64(0),
                };
                self.select64(ov, limit, r)
            }
            IntOp::And => self.bin(BinKind::And, I64, a, b),
            IntOp::Or => self.bin(BinKind::Or, I64, a, b),
            IntOp::Xor => self.bin(BinKind::Xor, I64, a, b),
            IntOp::Not => self.bin(BinKind::Xor, I64, a, c64(-1)),
            // A shift's count is an `int`, whatever the operand's type.
            IntOp::Shl | IntOp::Shr => {
                let count = self.ext(b, true);
                let k = match (op == IntOp::Shl, sg) {
                    (true, _) => BinKind::Shl,
                    (false, true) => BinKind::ShrS,
                    (false, false) => BinKind::ShrU,
                };
                self.bin(k, I64, a, count)
            }
        }
    }

    /// `a ** b` by squaring, with bench-rt's checks (`int_pow`): the base is squared only while
    /// exponent bits remain, and each multiply is checked.
    fn int_pow64(&mut self, ity: IntTy, a: Operand, b: Operand, span: SrcSpan) -> Operand {
        if ity.signed() {
            let neg = self.bin(BinKind::LtS, I64, b, c64(0));
            self.trap_if(neg, TrapKind::NegativeExponent, span);
        }
        let (res, base, ev) = (self.em.local(I64), self.em.local(I64), self.em.local(I64));
        self.em.set(res, Op::Move(c64(1)));
        self.em.set(base, Op::Move(a));
        self.em.set(ev, Op::Move(b));
        let (out, top) = (self.em.label(), self.em.label());
        self.em.open();
        self.em.open();
        let done = self.is_zero64(Operand::Local(ev));
        self.em.emit(Stmt::BrIf { cond: done, label: out });
        let bit = self.bin(BinKind::And, I64, Operand::Local(ev), c64(1));
        let odd = self.em.tmp(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: false,
                a: bit,
            },
        );
        self.em.open();
        let (prod, ov) = self.mul_flag(ity, Operand::Local(res), Operand::Local(base));
        self.trap_if(ov, TrapKind::Overflow, span);
        self.em.set(res, Op::Move(prod));
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: odd,
            then,
            els: None,
        });
        let half = self.bin(BinKind::ShrU, I64, Operand::Local(ev), c64(1));
        self.em.set(ev, Op::Move(half));
        let more = self.is_zero64(Operand::Local(ev));
        let again = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, more));
        self.em.open();
        let (sq, ov) = self.mul_flag(ity, Operand::Local(base), Operand::Local(base));
        self.trap_if(ov, TrapKind::Overflow, span);
        self.em.set(base, Op::Move(sq));
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: again,
            then,
            els: None,
        });
        self.em.emit(Stmt::Br(top));
        let body = self.em.close();
        self.em.emit(Stmt::Loop { label: top, body });
        let body = self.em.close();
        self.em.emit(Stmt::Block { label: out, body });
        Operand::Local(res)
    }

    /// A conversion that has a 64-bit integer on either side, or `None` when it has not.
    pub(super) fn convert64(
        &mut self,
        kind: ConvKind,
        from: TypeId,
        to: TypeId,
        a: Operand,
        span: SrcSpan,
    ) -> R<Option<Operand>> {
        let types = &self.lw.ir.types;
        let wide = |t: &Ty| matches!(t, Ty::Int(i) if i.bits() == 64);
        let (Some(src), Some(dst)) = (types.get(from), types.get(to)) else {
            return Ok(None);
        };
        let (src, dst) = (src.clone(), dst.clone());
        if !wide(&src) && !wide(&dst) {
            return Ok(None);
        }
        Ok(Some(match (kind, &src, &dst) {
            (ConvKind::Widen | ConvKind::Checked, Ty::Int(f), Ty::Int(t)) => self.int_to_int64(*f, *t, a, span),
            (ConvKind::Checked, Ty::Int(f), Ty::Float(FloatTy::F64)) => self.int_to_f64_exact(*f, a, span),
            (ConvKind::Checked, Ty::Float(f), Ty::Int(t)) => self.float_to_int64(*f, *t, a, span),
            _ => return Err(NotCompiled::new("conversion", span)),
        }))
    }

    fn int_to_int64(&mut self, f: IntTy, t: IntTy, a: Operand, span: SrcSpan) -> Operand {
        let trap = |me: &mut Self, bad: Operand| me.trap_if(bad, TrapKind::Conversion, span);
        match (f.bits() == 64, t.bits() == 64) {
            // A narrower source: extended, and a negative one cannot be a `u64`.
            (false, true) => {
                let x = self.ext(a, f.signed());
                if f.signed() && !t.signed() {
                    let neg = self.bin(BinKind::LtS, I64, x, c64(0));
                    trap(self, neg);
                }
                x
            }
            (true, false) => {
                let bad = if f.signed() {
                    let lo = self.bin(BinKind::LtS, I64, a, c64(t.min() as i64));
                    let hi = self.bin(BinKind::GtS, I64, a, c64(t.max() as i64));
                    self.bin(BinKind::Or, I32, lo, hi)
                } else {
                    self.bin(BinKind::GtU, I64, a, c64(t.max() as i64))
                };
                trap(self, bad);
                self.em.tmp(
                    I32,
                    Op::Convert {
                        from: I64,
                        to: I32,
                        signed: false,
                        a,
                    },
                )
            }
            _ => {
                // `i64` and `u64` share their non-negative values.
                if f != t {
                    let neg = self.bin(BinKind::LtS, I64, a, c64(0));
                    trap(self, neg);
                }
                a
            }
        }
    }

    /// `f64(<n>)` of a 64-bit integer: the `f64` converts back to `n`, and is not 2^63 or 2^64
    /// (which a saturating conversion back would mistake for the largest value).
    fn int_to_f64_exact(&mut self, f: IntTy, a: Operand, span: SrcSpan) -> Operand {
        let signed = f.signed();
        let r = self.em.tmp(
            F64,
            Op::Convert {
                from: I64,
                to: F64,
                signed,
                a,
            },
        );
        let limit = Operand::Const(Const::F64(if signed { TWO_63 } else { TWO_64 }));
        let inside = self.bin(BinKind::Lt, F64, r, limit);
        let back = self.em.tmp(
            I64,
            Op::Convert {
                from: F64,
                to: I64,
                signed,
                a: r,
            },
        );
        let same = self.bin(BinKind::Eq, I64, back, a);
        let exact = self.bin(BinKind::And, I32, inside, same);
        let bad = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, exact));
        self.trap_if(bad, TrapKind::Conversion, span);
        r
    }

    /// `i64(<x>)` and `u64(<x>)` of a float, or `int(<x>)` and the others of a float: whole and in range.
    fn float_to_int64(&mut self, f: FloatTy, t: IntTy, a: Operand, span: SrcSpan) -> Operand {
        let x = self.promote(a, f);
        let tr = self.em.tmp(F64, Op::Un(UnKind::Trunc, F64, x));
        let whole = self.bin(BinKind::Eq, F64, tr, x);
        let not_whole = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, whole));
        let (lo, hi) = match t {
            IntTy::I64 => (-TWO_63, TWO_63),
            _ => (0.0, TWO_64),
        };
        let below = self.bin(BinKind::Lt, F64, x, Operand::Const(Const::F64(lo)));
        let above = self.bin(BinKind::Ge, F64, x, Operand::Const(Const::F64(hi)));
        let out = self.bin(BinKind::Or, I32, below, above);
        let bad = self.bin(BinKind::Or, I32, not_whole, out);
        self.trap_if(bad, TrapKind::Conversion, span);
        self.em.tmp(
            I64,
            Op::Convert {
                from: F64,
                to: I64,
                signed: t.signed(),
                a: x,
            },
        )
    }

    /// `f64RoundHalfEven(<n>)`: the nearest `f64`, a half going to the even neighbor.
    pub(super) fn int_to_f64_rounded(&mut self, f: IntTy, a: Operand) -> Operand {
        self.em.tmp(
            F64,
            Op::Convert {
                from: I64,
                to: F64,
                signed: f.signed(),
                a,
            },
        )
    }
}
