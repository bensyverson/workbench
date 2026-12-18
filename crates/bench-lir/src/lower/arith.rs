//! Arithmetic: checked integer operations, conversions, floats, vectors and the scalar core
//! functions. Integers are `i32` slots holding the value's canonical bits (`u8`/`u16` zero
//! extended, `i16` sign extended, `u32` as its bits); checked operations compute in `i64`.

use super::fx::{Fx, Vals};
use super::{NotCompiled, R};
use crate::lir::{BinKind, Callee, Const, ImportId, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ConvKind, FloatOp, FloatTy, IntOp, IntTy, SrcSpan, Ty, TypeId, VecOp, VecTy};
use bench_rt::TrapKind;

use ScalarTy::{F32, F64, I32, I64};

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}
fn c64(n: i64) -> Operand {
    Operand::Const(Const::I64(n))
}
fn st(f: FloatTy) -> ScalarTy {
    match f {
        FloatTy::F64 => F64,
        FloatTy::F32 => F32,
    }
}

impl Fx<'_, '_> {
    pub fn bin(&mut self, k: BinKind, t: ScalarTy, a: Operand, b: Operand) -> Operand {
        self.em.tmp(crate::ops::bin_result(k, t), Op::Bin(k, t, a, b))
    }

    pub fn ext(&mut self, a: Operand, signed: bool) -> Operand {
        // A 64-bit integer is already as wide as the extension.
        if self.operand_ty(a) == I64 {
            return a;
        }
        self.em.tmp(
            I64,
            Op::Convert {
                from: I32,
                to: I64,
                signed,
                a,
            },
        )
    }

    fn narrow(&mut self, a: Operand) -> Operand {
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

    /// Traps `kind` when the `i64` `r` is outside `ity`'s range.
    fn range(&mut self, r: Operand, ity: IntTy, kind: TrapKind, span: SrcSpan) {
        let lo = self.bin(BinKind::LtS, I64, r, c64(ity.min() as i64));
        let hi = self.bin(BinKind::GtS, I64, r, c64(ity.max() as i64));
        let bad = self.bin(BinKind::Or, I32, lo, hi);
        self.trap_if(bad, kind, span);
    }

    /// `v` (an `i32`) reduced to `ity`'s width.
    fn wrap_to(&mut self, ity: IntTy, v: Operand) -> Operand {
        match ity {
            IntTy::I32 | IntTy::U32 | IntTy::I64 | IntTy::U64 => v,
            IntTy::U8 => self.bin(BinKind::And, I32, v, c32(0xff)),
            IntTy::U16 => self.bin(BinKind::And, I32, v, c32(0xffff)),
            IntTy::I16 => {
                let s = self.bin(BinKind::Shl, I32, v, c32(16));
                self.bin(BinKind::ShrS, I32, s, c32(16))
            }
        }
    }

    fn bits(ity: IntTy) -> i32 {
        match ity {
            IntTy::U8 => 8,
            IntTy::U16 | IntTy::I16 => 16,
            _ => 32,
        }
    }

    fn abs64(&mut self, x: Operand) -> Operand {
        let neg = self.bin(BinKind::LtS, I64, x, c64(0));
        let n = self.bin(BinKind::Sub, I64, c64(0), x);
        self.em.tmp(I64, Op::Select { cond: neg, a: n, b: x })
    }

    pub fn int_op(&mut self, op: IntOp, ity: IntTy, a: Operand, b: Option<Operand>, span: SrcSpan) -> R<Operand> {
        if ity.bits() == 64 {
            return Ok(self.int_op64(op, ity, a, b, span));
        }
        let sg = ity.signed();
        let b = b.unwrap_or(c32(0));
        Ok(match op {
            IntOp::Add | IntOp::Sub | IntOp::Mul => {
                let k = match op {
                    IntOp::Add => BinKind::Add,
                    IntOp::Sub => BinKind::Sub,
                    _ => BinKind::Mul,
                };
                let (x, y) = (self.ext(a, sg), self.ext(b, sg));
                let r = self.bin(k, I64, x, y);
                self.range(r, ity, TrapKind::Overflow, span);
                self.narrow(r)
            }
            IntOp::Neg => {
                let x = self.ext(a, sg);
                let r = self.bin(BinKind::Sub, I64, c64(0), x);
                self.range(r, ity, TrapKind::Overflow, span);
                self.narrow(r)
            }
            IntOp::Abs => {
                let x = self.ext(a, sg);
                let r = self.abs64(x);
                self.range(r, ity, TrapKind::Overflow, span);
                self.narrow(r)
            }
            IntOp::Div | IntOp::Rem => {
                let zero = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, b));
                self.trap_if(zero, TrapKind::DivisionByZero, span);
                if !sg {
                    let k = if op == IntOp::Div { BinKind::DivU } else { BinKind::RemU };
                    self.bin(k, I32, a, b)
                } else if op == IntOp::Rem {
                    self.bin(BinKind::RemS, I32, a, b)
                } else if ity == IntTy::I32 {
                    let m = self.bin(BinKind::Eq, I32, a, c32(i32::MIN));
                    let n = self.bin(BinKind::Eq, I32, b, c32(-1));
                    let bad = self.bin(BinKind::And, I32, m, n);
                    self.trap_if(bad, TrapKind::Overflow, span);
                    self.bin(BinKind::DivS, I32, a, b)
                } else {
                    let r = self.bin(BinKind::DivS, I32, a, b);
                    let bad = self.bin(BinKind::GtS, I32, r, c32(ity.max() as i32));
                    self.trap_if(bad, TrapKind::Overflow, span);
                    r
                }
            }
            IntOp::Pow => self.int_pow(ity, a, b, span),
            IntOp::AddW | IntOp::SubW | IntOp::MulW => {
                let k = match op {
                    IntOp::AddW => BinKind::Add,
                    IntOp::SubW => BinKind::Sub,
                    _ => BinKind::Mul,
                };
                let r = self.bin(k, I32, a, b);
                self.wrap_to(ity, r)
            }
            IntOp::AddS | IntOp::SubS => {
                let k = if op == IntOp::AddS { BinKind::Add } else { BinKind::Sub };
                let (x, y) = (self.ext(a, sg), self.ext(b, sg));
                let r = self.bin(k, I64, x, y);
                let lo = self.bin(BinKind::LtS, I64, r, c64(ity.min() as i64));
                let hi = self.bin(BinKind::GtS, I64, r, c64(ity.max() as i64));
                let r = self.em.tmp(
                    I64,
                    Op::Select {
                        cond: lo,
                        a: c64(ity.min() as i64),
                        b: r,
                    },
                );
                let r = self.em.tmp(
                    I64,
                    Op::Select {
                        cond: hi,
                        a: c64(ity.max() as i64),
                        b: r,
                    },
                );
                self.narrow(r)
            }
            IntOp::And => self.bin(BinKind::And, I32, a, b),
            IntOp::Or => self.bin(BinKind::Or, I32, a, b),
            IntOp::Xor => self.bin(BinKind::Xor, I32, a, b),
            IntOp::Not => {
                let mask = match ity {
                    IntTy::U8 => 0xff,
                    IntTy::U16 => 0xffff,
                    _ => -1,
                };
                self.bin(BinKind::Xor, I32, a, c32(mask))
            }
            IntOp::Shl | IntOp::Shr => {
                let n = Self::bits(ity);
                let count = if n < 32 {
                    self.bin(BinKind::And, I32, b, c32(n - 1))
                } else {
                    b
                };
                if op == IntOp::Shl {
                    let r = self.bin(BinKind::Shl, I32, a, count);
                    self.wrap_to(ity, r)
                } else {
                    self.bin(if sg { BinKind::ShrS } else { BinKind::ShrU }, I32, a, count)
                }
            }
        })
    }

    /// `a ** b` by squaring, with bench-rt's checks (`int_pow`) in `i64`.
    fn int_pow(&mut self, ity: IntTy, a: Operand, b: Operand, span: SrcSpan) -> Operand {
        let sg = ity.signed();
        let x = self.ext(a, sg);
        let e = self.ext(b, sg);
        if sg {
            let neg = self.bin(BinKind::LtS, I64, e, c64(0));
            self.trap_if(neg, TrapKind::NegativeExponent, span);
        }
        let (res, base, ev) = (self.em.local(I64), self.em.local(I64), self.em.local(I64));
        self.em.set(res, Op::Move(c64(1)));
        self.em.set(base, Op::Move(x));
        self.em.set(ev, Op::Move(e));
        let (out, top) = (self.em.label(), self.em.label());
        self.em.open();
        self.em.open();
        let more = self.bin(BinKind::GtS, I64, Operand::Local(ev), c64(0));
        let stop = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, more));
        self.em.emit(Stmt::BrIf { cond: stop, label: out });
        let bit = self.bin(BinKind::And, I64, Operand::Local(ev), c64(1));
        let odd = self.narrow(bit);
        self.em.open();
        let ab = self.abs64(Operand::Local(base));
        let big = self.bin(BinKind::GtS, I64, ab, c64(1 << 32));
        self.trap_if(big, TrapKind::Overflow, span);
        let prod = self.bin(BinKind::Mul, I64, Operand::Local(res), Operand::Local(base));
        self.range(prod, ity, TrapKind::Overflow, span);
        self.em.set(res, Op::Move(prod));
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: odd,
            then,
            els: None,
        });
        let half = self.bin(BinKind::ShrU, I64, Operand::Local(ev), c64(1));
        self.em.set(ev, Op::Move(half));
        let again = self.bin(BinKind::GtS, I64, Operand::Local(ev), c64(0));
        self.em.open();
        let ab = self.abs64(Operand::Local(base));
        let big = self.bin(BinKind::GtS, I64, ab, c64(1 << 31));
        self.trap_if(big, TrapKind::Overflow, span);
        let sq = self.bin(BinKind::Mul, I64, Operand::Local(base), Operand::Local(base));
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
        self.narrow(Operand::Local(res))
    }

    pub fn float_op(&mut self, op: FloatOp, fty: FloatTy, a: Operand, b: Option<Operand>) -> Operand {
        let t = st(fty);
        let b = b.unwrap_or(a);
        match op {
            FloatOp::Neg => self.em.tmp(t, Op::Un(UnKind::Neg, t, a)),
            FloatOp::Add => self.bin(BinKind::Add, t, a, b),
            FloatOp::Sub => self.bin(BinKind::Sub, t, a, b),
            FloatOp::Mul => self.bin(BinKind::Mul, t, a, b),
            FloatOp::Div => self.bin(BinKind::Div, t, a, b),
            FloatOp::Rem => {
                let (x, y) = (self.promote(a, fty), self.promote(b, fty));
                let r = self.import_call("fmod", &[F64, F64], &[x, y]);
                self.demote(r, fty)
            }
        }
    }

    pub fn promote(&mut self, a: Operand, fty: FloatTy) -> Operand {
        match fty {
            FloatTy::F64 => a,
            FloatTy::F32 => self.em.tmp(
                F64,
                Op::Convert {
                    from: F32,
                    to: F64,
                    signed: false,
                    a,
                },
            ),
        }
    }

    pub fn demote(&mut self, a: Operand, fty: FloatTy) -> Operand {
        match fty {
            FloatTy::F64 => a,
            FloatTy::F32 => self.em.tmp(
                F32,
                Op::Convert {
                    from: F64,
                    to: F32,
                    signed: false,
                    a,
                },
            ),
        }
    }

    /// `<x>.clamped()` (`[range.into]`): the value held to the range `lo ..= hi`, as bench-eval
    /// and the IR interpreter do: `nan` is `lo` (`[settle.clamped]`), and a value inside the
    /// range is kept as it is, `-0.0` too, since `clamp` only compares. The checker makes this
    /// only for an `int`, `f64` or `f32` range, the operand the range's own type, so these are
    /// the only three; anything else is refused rather than guessed at.
    pub fn clamped(&mut self, a: Operand, ty: TypeId, lo: f64, hi: f64, span: SrcSpan) -> R<Operand> {
        let ir = self.lw.ir;
        match ir.types.get(ty) {
            Some(Ty::Float(FloatTy::F64)) => Ok(self.clamp_f64(a, lo, hi)),
            // An `f32` compares through its exact `f64` (`promote`), and the held value is
            // either the operand or a bound the `f32` holds exactly, so the round trips are exact.
            Some(Ty::Float(FloatTy::F32)) => {
                let x = self.promote(a, FloatTy::F32);
                let c = self.clamp_f64(x, lo, hi);
                Ok(self.demote(c, FloatTy::F32))
            }
            Some(Ty::Int(IntTy::I32)) => {
                // The checker holds an `int` range's bounds to whole numbers an `int` fits, so
                // comparing in `i32` is the f64 round trip bench-eval and the IR interpreter run
                // over these values, to the bit.
                let (lo_c, hi_c) = (
                    Operand::Const(Const::I32(lo as i32)),
                    Operand::Const(Const::I32(hi as i32)),
                );
                let over = self.bin(BinKind::GtS, I32, a, hi_c);
                let held = self.em.tmp(
                    I32,
                    Op::Select {
                        cond: over,
                        a: hi_c,
                        b: a,
                    },
                );
                let under = self.bin(BinKind::LtS, I32, a, lo_c);
                Ok(self.em.tmp(
                    I32,
                    Op::Select {
                        cond: under,
                        a: lo_c,
                        b: held,
                    },
                ))
            }
            _ => self.err("Clamp of a number outside `int`, `f64` and `f32`", span),
        }
    }

    /// A float held to `lo ..= hi` by comparison and selection, `nan` falling to `lo` (every
    /// float comparison is false on a `nan`) and `-0.0` kept where `0.0` is a bound (it compares
    /// equal to it).
    fn clamp_f64(&mut self, x: Operand, lo: f64, hi: f64) -> Operand {
        let (lo_c, hi_c) = (Operand::Const(Const::F64(lo)), Operand::Const(Const::F64(hi)));
        let over = self.bin(BinKind::Gt, F64, x, hi_c);
        let held = self.em.tmp(
            F64,
            Op::Select {
                cond: over,
                a: hi_c,
                b: x,
            },
        );
        let under = self.bin(BinKind::Ge, F64, x, lo_c);
        self.em.tmp(
            F64,
            Op::Select {
                cond: under,
                a: held,
                b: lo_c,
            },
        )
    }

    /// A host `f64` function of `f64`s (bench-math's, or `fmod`).
    pub fn import_call(&mut self, name: &str, params: &[ScalarTy], args: &[Operand]) -> Operand {
        let id: ImportId = self.lw.import(name, params, &[F64]);
        let dst = self.em.local(F64);
        self.em.emit(Stmt::Call {
            dsts: vec![dst],
            callee: Callee::Import(id),
            args: args.to_vec(),
        });
        Operand::Local(dst)
    }

    pub fn convert(&mut self, kind: ConvKind, from: TypeId, to: TypeId, a: Operand, span: SrcSpan) -> R<Operand> {
        if let Some(r) = self.convert64(kind, from, to, a, span)? {
            return Ok(r);
        }
        let types = &self.lw.ir.types;
        let (src, dst) = (types.get(from), types.get(to));
        Ok(match (kind, src, dst) {
            (ConvKind::Widen, Some(Ty::Int(_)), Some(Ty::Int(_))) => a,
            (ConvKind::Widen, Some(Ty::Int(i)), Some(Ty::Float(f))) => {
                let (signed, to) = (i.signed(), st(*f));
                self.em.tmp(
                    to,
                    Op::Convert {
                        from: I32,
                        to,
                        signed,
                        a,
                    },
                )
            }
            (ConvKind::Widen | ConvKind::ExactFloat, Some(Ty::Float(x)), Some(Ty::Float(y))) => match (x, y) {
                (FloatTy::F32, FloatTy::F64) => self.promote(a, FloatTy::F32),
                _ => a,
            },
            (ConvKind::Round, Some(Ty::Float(_)), Some(Ty::Float(FloatTy::F32))) => self.demote(a, FloatTy::F32),
            (ConvKind::Round, _, Some(Ty::Float(FloatTy::F64))) => a,
            (ConvKind::Checked, Some(Ty::Int(i)), Some(Ty::Int(t))) => {
                let x = self.ext(a, i.signed());
                self.range(x, *t, TrapKind::Conversion, span);
                a
            }
            (ConvKind::Checked, Some(Ty::Float(f)), Some(Ty::Int(t))) => {
                let x = self.promote(a, *f);
                let tr = self.em.tmp(F64, Op::Un(UnKind::Trunc, F64, x));
                let whole = self.bin(BinKind::Eq, F64, tr, x);
                let not_whole = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, whole));
                let lo = self.bin(BinKind::Lt, F64, x, Operand::Const(Const::F64(t.min() as f64)));
                let hi = self.bin(BinKind::Gt, F64, x, Operand::Const(Const::F64(t.max() as f64)));
                let o = self.bin(BinKind::Or, I32, lo, hi);
                let bad = self.bin(BinKind::Or, I32, not_whole, o);
                self.trap_if(bad, TrapKind::Conversion, span);
                self.em.tmp(
                    I32,
                    Op::Convert {
                        from: F64,
                        to: I32,
                        signed: t.signed(),
                        a: x,
                    },
                )
            }
            _ => return Err(NotCompiled::new("conversion", span)),
        })
    }

    /// `<Alias>(<x>)` (`[decide.range-conversion]`): traps `conversion` when the operand is out
    /// of `lo ..= hi` (`nan` included — every float comparison is false on a `nan`) or, for an
    /// integer type, not whole. The operand widens to `f64` read by its own type's signedness
    /// (`[num.wide]`: a `u64` past `i64::MAX` is a large positive; the widening itself never
    /// traps), compares in `f64`, and the result converts to the range's base type — an `f32`
    /// base rounds to `f32` (`[range.type]`); after the check an `int` range's value is whole and
    /// inside the bounds, so the truncation is exact.
    pub fn range_convert(
        &mut self,
        a: Operand,
        from: TypeId,
        to: TypeId,
        lo: f64,
        hi: f64,
        span: SrcSpan,
    ) -> R<Operand> {
        let x = match self.lw.ir.types.get(from).cloned() {
            Some(Ty::Float(FloatTy::F64)) => a,
            Some(Ty::Float(FloatTy::F32)) => self.promote(a, FloatTy::F32),
            Some(Ty::Int(i)) => self.em.tmp(
                F64,
                Op::Convert {
                    from: if i.bits() == 64 { I64 } else { I32 },
                    to: F64,
                    signed: i.signed(),
                    a,
                },
            ),
            _ => return Err(NotCompiled::new("range conversion", span)),
        };
        let (lo_c, hi_c) = (Operand::Const(Const::F64(lo)), Operand::Const(Const::F64(hi)));
        let in_lo = self.bin(BinKind::Ge, F64, x, lo_c);
        let in_hi = self.bin(BinKind::Le, F64, x, hi_c);
        let in_range = self.bin(BinKind::And, I32, in_lo, in_hi);
        let bad = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, in_range));
        let to = self.lw.ir.types.get(to).cloned();
        let bad = match &to {
            Some(Ty::Int(_)) => {
                let tr = self.em.tmp(F64, Op::Un(UnKind::Trunc, F64, x));
                let whole = self.bin(BinKind::Eq, F64, tr, x);
                let not_whole = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, whole));
                self.bin(BinKind::Or, I32, bad, not_whole)
            }
            Some(Ty::Float(_)) => bad,
            _ => return Err(NotCompiled::new("range conversion", span)),
        };
        self.trap_if(bad, TrapKind::Conversion, span);
        match &to {
            Some(Ty::Int(t)) => Ok(self.em.tmp(
                I32,
                Op::Convert {
                    from: F64,
                    to: I32,
                    signed: t.signed(),
                    a: x,
                },
            )),
            Some(Ty::Float(FloatTy::F64)) => Ok(x),
            Some(Ty::Float(FloatTy::F32)) => Ok(self.demote(x, FloatTy::F32)),
            _ => unreachable!("the kind was matched above"),
        }
    }

    // ---- vectors ----

    pub fn vec_op(&mut self, op: VecOp, vty: VecTy, vs: Vec<Vals>) -> Vals {
        let t = st(vty.of);
        let n = vty.n as usize;
        let lanes = |k: BinKind, me: &mut Self, a: &Vals, b: &Vals| -> Vals {
            (0..n).map(|i| me.bin(k, t, a[i], b[i])).collect()
        };
        match op {
            VecOp::Add => lanes(BinKind::Add, self, &vs[0], &vs[1]),
            VecOp::Sub => lanes(BinKind::Sub, self, &vs[0], &vs[1]),
            VecOp::Mul => lanes(BinKind::Mul, self, &vs[0], &vs[1]),
            VecOp::Div => lanes(BinKind::Div, self, &vs[0], &vs[1]),
            VecOp::Neg => (0..n)
                .map(|i| self.em.tmp(t, Op::Un(UnKind::Neg, t, vs[0][i])))
                .collect(),
            VecOp::ScaleMul => (0..n).map(|i| self.bin(BinKind::Mul, t, vs[0][i], vs[1][0])).collect(),
            VecOp::ScaleDiv => (0..n).map(|i| self.bin(BinKind::Div, t, vs[0][i], vs[1][0])).collect(),
            VecOp::Dot => vec![self.dot(t, n, &vs[0], &vs[1])],
            VecOp::Length => {
                let d = self.dot(t, n, &vs[0], &vs[0]);
                vec![self.em.tmp(t, Op::Un(UnKind::Sqrt, t, d))]
            }
            VecOp::Normalize => {
                let d = self.dot(t, n, &vs[0], &vs[0]);
                let len = self.em.tmp(t, Op::Un(UnKind::Sqrt, t, d));
                (0..n).map(|i| self.bin(BinKind::Div, t, vs[0][i], len)).collect()
            }
            VecOp::Mix => (0..n)
                .map(|i| {
                    let d = self.bin(BinKind::Sub, t, vs[1][i], vs[0][i]);
                    let m = self.bin(BinKind::Mul, t, d, vs[2][0]);
                    self.bin(BinKind::Add, t, vs[0][i], m)
                })
                .collect(),
            VecOp::Cross => {
                let (a, b) = (&vs[0], &vs[1]);
                let c = |me: &mut Self, i: usize, j: usize, k: usize, l: usize| {
                    let p = me.bin(BinKind::Mul, t, a[i], b[j]);
                    let q = me.bin(BinKind::Mul, t, a[k], b[l]);
                    me.bin(BinKind::Sub, t, p, q)
                };
                vec![c(self, 1, 2, 2, 1), c(self, 2, 0, 0, 2), c(self, 0, 1, 1, 0)]
            }
        }
    }

    /// The products added left to right, as `[vec.order]` says.
    fn dot(&mut self, t: ScalarTy, n: usize, a: &Vals, b: &Vals) -> Operand {
        let mut acc = self.bin(BinKind::Mul, t, a[0], b[0]);
        for i in 1..n {
            let p = self.bin(BinKind::Mul, t, a[i], b[i]);
            acc = self.bin(BinKind::Add, t, acc, p);
        }
        acc
    }

    /// `v[i]` of a vector: the index checked against its size (`index`), then a select chain.
    pub fn vec_index(&mut self, v: &Vals, i: Operand, ity: TypeId, span: SrcSpan) -> R<Operand> {
        let Some(Ty::Int(it)) = self.lw.ir.types.get(ity) else {
            return Err(NotCompiled::new("vector index", span));
        };
        let x = self.ext(i, it.signed());
        let bad = self.bin(BinKind::GeU, I64, x, c64(v.len() as i64));
        self.trap_if(bad, TrapKind::Index, span);
        let t = match v.first() {
            Some(Operand::Local(l)) => self.em.locals[l.0 as usize],
            Some(Operand::Const(c)) => c.ty(),
            None => return Err(NotCompiled::new("vector index", span)),
        };
        let mut acc = v[v.len() - 1];
        for k in (0..v.len() - 1).rev() {
            let hit = self.bin(BinKind::Eq, I64, x, c64(k as i64));
            acc = self.em.tmp(
                t,
                Op::Select {
                    cond: hit,
                    a: v[k],
                    b: acc,
                },
            );
        }
        Ok(acc)
    }

    // ---- the core's scalar functions ----

    pub fn prim(&mut self, name: &str, ty: TypeId, tys: &[TypeId], a: Vec<Vals>, span: SrcSpan) -> R<Option<Vals>> {
        let types = &self.lw.ir.types;
        let fty = |t: TypeId| match types.get(t) {
            Some(Ty::Float(f)) => Some(*f),
            _ => None,
        };
        let first = tys.first().copied().and_then(fty);
        let op = |i: usize| a[i][0];
        if let Some(Ty::Vec(vt)) = tys.first().and_then(|t| types.get(*t)) {
            let vop = match name {
                "dot" => Some(VecOp::Dot),
                "length" => Some(VecOp::Length),
                "normalize" => Some(VecOp::Normalize),
                "cross" => Some(VecOp::Cross),
                "mix" => Some(VecOp::Mix),
                _ => None,
            };
            if let Some(vop) = vop {
                return Ok(Some(self.vec_op(vop, *vt, a)));
            }
        }
        if name == "Char" {
            let v = op(0);
            let big = self.bin(BinKind::GtU, I32, v, c32(0x10FFFF));
            let lo = self.bin(BinKind::GeU, I32, v, c32(0xD800));
            let hi = self.bin(BinKind::LeU, I32, v, c32(0xDFFF));
            let sur = self.bin(BinKind::And, I32, lo, hi);
            let bad = self.bin(BinKind::Or, I32, big, sur);
            let ok = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, bad));
            return Ok(Some(vec![ok, v]));
        }
        if let Some(v) = self.bit_cast(name, &a)? {
            return Ok(Some(vec![v]));
        }
        let math1: Option<&str> = match name {
            "exp" | "log" | "sin" | "cos" | "tan" | "asin" | "acos" | "cbrt" | "sign" | "roundHalfUp"
            | "roundHalfAway" | "roundHalfEven" => Some(name),
            _ => None,
        };
        if name == "f64RoundHalfEven"
            && let Some(Ty::Int(i)) = tys.first().and_then(|t| types.get(*t))
        {
            let i = *i;
            return Ok(Some(vec![self.int_to_f64_rounded(i, op(0))]));
        }
        Ok(Some(vec![match (name, first) {
            ("charge", _) => {
                // The meter reads a count unsigned; the primitive clamps a negative one to 0.
                let neg = self.bin(BinKind::LtS, I32, op(0), c32(0));
                let n = self.em.tmp(
                    I32,
                    Op::Select {
                        cond: neg,
                        a: c32(0),
                        b: op(0),
                    },
                );
                let site = self.site(&[TrapKind::Cells], span);
                self.em.emit(Stmt::Charge { n, site });
                return Ok(Some(Vec::new()));
            }
            ("reserve", _) => {
                let neg = self.bin(BinKind::LtS, I32, op(0), c32(0));
                let n = self.em.tmp(
                    I32,
                    Op::Select {
                        cond: neg,
                        a: c32(0),
                        b: op(0),
                    },
                );
                let site = self.site(&[TrapKind::Cells], span);
                self.em.emit(Stmt::Reserve { n, site });
                return Ok(Some(Vec::new()));
            }
            ("hold", _) => {
                self.em.emit(Stmt::Hold);
                return Ok(Some(Vec::new()));
            }
            ("settle", _) => {
                let site = self.site(&[TrapKind::Cells], span);
                self.em.emit(Stmt::Settle(site));
                return Ok(Some(Vec::new()));
            }
            ("abs", Some(f)) => self.em.tmp(st(f), Op::Un(UnKind::Abs, st(f), op(0))),
            ("abs", None) => {
                let Some(Ty::Int(i)) = types.get(tys[0]) else {
                    return Ok(None);
                };
                let i = *i;
                return Ok(Some(vec![self.int_op(IntOp::Abs, i, op(0), None, span)?]));
            }
            ("floor" | "ceil" | "trunc" | "sqrt", Some(f)) => {
                let k = match name {
                    "floor" => UnKind::Floor,
                    "ceil" => UnKind::Ceil,
                    "trunc" => UnKind::Trunc,
                    _ => UnKind::Sqrt,
                };
                self.em.tmp(st(f), Op::Un(k, st(f), op(0)))
            }
            ("min" | "max", Some(f)) => {
                let k = if name == "min" { BinKind::Min } else { BinKind::Max };
                self.bin(k, st(f), op(0), op(1))
            }
            ("min" | "max", None) => {
                let Some(Ty::Int(i)) = types.get(tys[0]) else {
                    return Ok(None);
                };
                let wide = if i.bits() == 64 { I64 } else { I32 };
                let k = match (name == "min", i.signed()) {
                    (true, true) => BinKind::LtS,
                    (true, false) => BinKind::LtU,
                    (false, true) => BinKind::GtS,
                    (false, false) => BinKind::GtU,
                };
                // bench-rt picks the second operand only when it is strictly better.
                let (x, y) = (op(0), op(1));
                let pick_y = self.bin(k, wide, y, x);
                self.em.tmp(
                    wide,
                    Op::Select {
                        cond: pick_y,
                        a: y,
                        b: x,
                    },
                )
            }
            (n, Some(f)) if math1 == Some(n) => {
                let x = self.promote(op(0), f);
                let r = self.import_call(n, &[F64], &[x]);
                self.demote(r, f)
            }
            ("atan2" | "pow" | "hypot", Some(f)) if a.len() == 2 => {
                let (x, y) = (self.promote(op(0), f), self.promote(op(1), f));
                let r = self.import_call(name, &[F64, F64], &[x, y]);
                self.demote(r, f)
            }
            ("hypot", Some(f)) if a.len() == 3 => {
                let args = [self.promote(op(0), f), self.promote(op(1), f), self.promote(op(2), f)];
                let r = self.import_call("hypot3", &[F64, F64, F64], &args);
                self.demote(r, f)
            }
            ("mix", Some(f)) => {
                let t = st(f);
                let d = self.bin(BinKind::Sub, t, op(1), op(0));
                let m = self.bin(BinKind::Mul, t, d, op(2));
                self.bin(BinKind::Add, t, op(0), m)
            }
            ("isNan", Some(f)) => self.bin(BinKind::Ne, st(f), op(0), op(0)),
            ("isFinite", Some(f)) => {
                let t = st(f);
                let ab = self.em.tmp(t, Op::Un(UnKind::Abs, t, op(0)));
                let inf = if t == F64 {
                    Const::F64(f64::INFINITY)
                } else {
                    Const::F32(f32::INFINITY)
                };
                self.bin(BinKind::Lt, t, ab, Operand::Const(inf))
            }
            ("code", None) if matches!(types.get(tys[0]), Some(Ty::Char)) => op(0),
            (n, _) if n.starts_with("vec") => {
                let Some(Ty::Vec(to)) = types.get(ty) else {
                    return Ok(None);
                };
                let Some(Ty::Vec(from)) = types.get(tys[0]) else {
                    return Ok(None);
                };
                let (from, to) = (from.of, to.of);
                return Ok(Some(
                    a[0].iter()
                        .map(|x| match (from, to) {
                            (FloatTy::F64, FloatTy::F32) => self.demote(*x, FloatTy::F32),
                            (FloatTy::F32, FloatTy::F64) => self.promote(*x, FloatTy::F32),
                            _ => *x,
                        })
                        .collect(),
                ));
            }
            _ => return Ok(None),
        }]))
    }
}

impl Fx<'_, '_> {
    /// `f32FromBits`, `f64FromBits`, `f32Bits` and `f64Half`, the scalar bit casts of the `Bytes`
    /// float accessors. bench-rt keeps an `f32` as the `f64` it widens to, which quiets a
    /// signaling NaN, so both `f32` casts set the quiet bit of a NaN.
    fn bit_cast(&mut self, name: &str, a: &[Vals]) -> R<Option<Operand>> {
        Ok(Some(match name {
            "f32FromBits" => {
                let bits = self.quiet_f32(a[0][0]);
                self.em.tmp(F32, Op::Reinterpret { from: I32, a: bits })
            }
            "f32Bits" => {
                let bits = self.em.tmp(I32, Op::Reinterpret { from: F32, a: a[0][0] });
                self.quiet_f32(bits)
            }
            "f64FromBits" => {
                let (lo, hi) = (self.ext(a[0][0], false), self.ext(a[1][0], false));
                let hi = self.bin(BinKind::Shl, I64, hi, c64(32));
                let bits = self.bin(BinKind::Or, I64, hi, lo);
                self.em.tmp(F64, Op::Reinterpret { from: I64, a: bits })
            }
            "f64Half" => {
                let bits = self.em.tmp(I64, Op::Reinterpret { from: F64, a: a[0][0] });
                let top = self.bin(BinKind::ShrU, I64, bits, c64(32));
                let high = self.bin(BinKind::Ne, I32, a[1][0], c32(0));
                let half = self.em.tmp(
                    I64,
                    Op::Select {
                        cond: high,
                        a: top,
                        b: bits,
                    },
                );
                self.narrow(half)
            }
            _ => return Ok(None),
        }))
    }

    fn quiet_f32(&mut self, bits: Operand) -> Operand {
        let magnitude = self.bin(BinKind::And, I32, bits, c32(0x7fff_ffff));
        let nan = self.bin(BinKind::GtU, I32, magnitude, c32(0x7f80_0000));
        let quiet = self.bin(BinKind::Or, I32, bits, c32(0x0040_0000));
        self.em.tmp(
            I32,
            Op::Select {
                cond: nan,
                a: quiet,
                b: bits,
            },
        )
    }
}

/// bench-math's functions behind the imports the lowering makes, and `fmod`.
pub fn host_math(name: &str, a: &[f64]) -> Option<f64> {
    use bench_math as m;
    Some(match (name, a) {
        ("fmod", [x, y]) => x % y,
        ("exp", [x]) => m::exp(*x),
        ("log", [x]) => m::log(*x),
        ("sin", [x]) => m::sin(*x),
        ("cos", [x]) => m::cos(*x),
        ("tan", [x]) => m::tan(*x),
        ("asin", [x]) => m::asin(*x),
        ("acos", [x]) => m::acos(*x),
        ("cbrt", [x]) => m::cbrt(*x),
        ("sign", [x]) => m::sign(*x),
        ("roundHalfUp", [x]) => m::round_half_up(*x),
        ("roundHalfAway", [x]) => m::round_half_away(*x),
        ("roundHalfEven", [x]) => m::round_half_even(*x),
        ("atan2", [x, y]) => m::atan2(*x, *y),
        ("pow", [x, y]) => m::pow(*x, *y),
        ("hypot", [x, y]) => m::hypot(*x, *y),
        ("hypot3", [x, y, z]) => m::hypot3(*x, *y, *z),
        _ => return None,
    })
}
