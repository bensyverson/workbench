//! Expressions: each gives the flat slots of its value as operands.

use super::fx::{Fx, MAX_EXPR_DEPTH, Vals, kind_name};
use super::own::Ev;
use super::shape::fill;
use super::{NotCompiled, R};
use crate::lir::{BinKind, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{CmpOp, ExprId, ExprKind, SrcSpan, Ty, TypeId};

impl Fx<'_, '_> {
    /// Evaluates `es` in order. A value read from a local is copied (and a counted one made
    /// owned) when a later one may change that local (an `inout` call), so the order the source
    /// wrote holds.
    pub fn evs(&mut self, es: &[ExprId]) -> R<Vec<Ev>> {
        let mut out = Vec::new();
        for (i, e) in es.iter().enumerate() {
            let mut ev = self.ev(*e)?;
            let mut later = false;
            for x in &es[i + 1..] {
                later |= self.mutates(*x);
            }
            if later {
                let (ty, span) = (self.ty_of(*e), self.span_of(*e));
                let heap = self.layout_has_ptr(ty, span)?;
                let owned = ev.owned || heap;
                let vals = if heap { self.own(ev, ty, span)? } else { ev.vals };
                ev = Ev {
                    vals: self.snapshot(&vals),
                    owned,
                };
            }
            out.push(ev);
        }
        Ok(out)
    }

    /// `evs`, for operands that hold no counted pointer (arithmetic, comparisons).
    pub fn exprs(&mut self, es: &[ExprId]) -> R<Vec<Vals>> {
        Ok(self.evs(es)?.into_iter().map(|e| e.vals).collect())
    }

    /// The slots of a value that holds no counted pointer.
    pub fn expr(&mut self, e: ExprId) -> R<Vals> {
        Ok(self.ev(e)?.vals)
    }

    pub fn ev(&mut self, e: ExprId) -> R<Ev> {
        let span = self.f.expr(e).map_or(super::none_span(), |x| x.span);
        if self.depth >= MAX_EXPR_DEPTH {
            return self.err("expression nested too deep", span);
        }
        self.depth += 1;
        let outer = self.em.op_at.replace(self.at(span));
        let r = self.ev_inner(e);
        self.em.op_at = outer;
        self.depth -= 1;
        r
    }

    pub fn one(&mut self, e: ExprId) -> R<Operand> {
        let v = self.expr(e)?;
        v.first()
            .copied()
            .ok_or_else(|| NotCompiled::new("unit value", super::none_span()))
    }

    pub fn span_of(&self, e: ExprId) -> SrcSpan {
        self.f.expr(e).map_or(super::none_span(), |x| x.span)
    }

    pub fn ty_of(&self, e: ExprId) -> TypeId {
        self.f.expr(e).map_or(TypeId(0), |x| x.ty)
    }

    pub fn expr_inner(&mut self, e: ExprId) -> R<Vals> {
        let f = self.f;
        let ir = self.lw.ir;
        let Some(x) = f.expr(e) else {
            return self.err("bad expression", super::none_span());
        };
        let (span, ty) = (x.span, x.ty);
        let c32 = |n: i32| Operand::Const(Const::I32(n));
        Ok(match &x.kind {
            ExprKind::Lit(v) => self.literal(ty, v, span)?,
            ExprKind::Const(c) => match ir.consts.get(c.index()) {
                Some(k) if ir.params.iter().any(|p| p.konst == *c) => match self.param_const(*c, k.ty, span)? {
                    Some(v) => v,
                    None => return self.err("param constant", span),
                },
                Some(k) => match &k.value {
                    Some(v) => self.literal(k.ty, v, span)?,
                    None => return self.err("constant that traps", span),
                },
                None => return self.err("bad constant", span),
            },
            ExprKind::Local(l) => self.local_slots(*l, span)?.into_iter().map(Operand::Local).collect(),
            ExprKind::Read(p) => self.read_place(p, span)?,
            ExprKind::Int { op, ity, a, b } => {
                let mut ids = vec![*a];
                ids.extend(*b);
                let vs = self.exprs(&ids)?;
                let r = self.int_op(*op, *ity, vs[0][0], vs.get(1).map(|v| v[0]), span)?;
                vec![r]
            }
            ExprKind::Float { op, fty, a, b } => {
                let mut ids = vec![*a];
                ids.extend(*b);
                let vs = self.exprs(&ids)?;
                vec![self.float_op(*op, *fty, vs[0][0], vs.get(1).map(|v| v[0]))]
            }
            ExprKind::Vector { op, vty, args } => {
                let vs = self.exprs(args)?;
                self.vec_op(*op, *vty, vs)
            }
            ExprKind::Cmp { op, a, b } => {
                let vs = self.exprs(&[*a, *b])?;
                vec![self.compare(*op, self.ty_of(*a), vs[0][0], vs[1][0])]
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                let is_and = matches!(x.kind, ExprKind::And(..));
                let r = self.em.local(ScalarTy::I32);
                let av = self.one(*a)?;
                self.em.open();
                if is_and {
                    let bv = self.one(*b)?;
                    self.em.set(r, Op::Move(bv));
                } else {
                    self.em.set(r, Op::Move(c32(1)));
                }
                let then = self.em.close();
                self.em.open();
                if is_and {
                    self.em.set(r, Op::Move(c32(0)));
                } else {
                    let bv = self.one(*b)?;
                    self.em.set(r, Op::Move(bv));
                }
                let els = self.em.close();
                self.em.emit(Stmt::If {
                    cond: av,
                    then,
                    els: Some(els),
                });
                vec![Operand::Local(r)]
            }
            ExprKind::Not(a) => {
                let v = self.one(*a)?;
                vec![self.em.tmp(ScalarTy::I32, Op::Un(UnKind::Eqz, ScalarTy::I32, v))]
            }
            ExprKind::Convert { kind, a } => {
                let v = self.one(*a)?;
                vec![self.convert(*kind, self.ty_of(*a), ty, v, span)?]
            }
            ExprKind::Clamp { a, lo, hi } => {
                let v = self.one(*a)?;
                vec![self.clamped(v, self.ty_of(*a), *lo, *hi, span)?]
            }
            ExprKind::RangeConvert { a, lo, hi } => {
                let v = self.one(*a)?;
                vec![self.range_convert(v, self.ty_of(*a), ty, *lo, *hi, span)?]
            }
            ExprKind::Member(i) => vec![c32(*i as i32)],
            other => return self.err(kind_name(other), span),
        })
    }

    pub fn literal(&mut self, ty: TypeId, v: &bench_ir::Value, span: SrcSpan) -> R<Vals> {
        let lay = self.lay_of(ty, span)?;
        let mut out = super::shape::zeros(&lay.flat);
        let ir = self.lw.ir;
        let ids: Vec<bench_rt::ParamId> = self.lw.out.params.iter().map(|p| p.id).collect();
        // A reference flattened here puts its copy of the build-time value in the code.
        let flattened = std::cell::Cell::new(false);
        let param = |id: bench_rt::ParamId| {
            flattened.set(true);
            ids.iter().position(|p| *p == id).map(|i| i as u32 + 1)
        };
        let lw = &mut *self.lw;
        let filled = fill(
            &ir.types,
            ty,
            &lay.shape,
            v,
            &mut out,
            &mut |t, x| lw.data_block(t, x),
            &param,
        );
        if flattened.get() {
            self.lw.out.param_immediates = true;
        }
        match filled {
            Some(()) => Ok(out),
            None => self.err("literal", span),
        }
    }

    /// An ordered comparison of two numbers (or characters), exact across types.
    /// `a <op> b` on two values of the one type `ty` (the checker refuses two number types).
    fn compare(&mut self, op: CmpOp, ty: TypeId, a: Operand, b: Operand) -> Operand {
        let types = &self.lw.ir.types;
        let float = matches!(types.get(ty), Some(Ty::Float(_)));
        let signed = matches!(types.get(ty), Some(Ty::Int(i)) if i.signed());
        let unsigned64 = matches!(types.get(ty), Some(Ty::Int(bench_ir::IntTy::U64)));
        if float {
            let (a, b) = (self.widen_f64(a, ty), self.widen_f64(b, ty));
            let t = ScalarTy::F64;
            return match op {
                CmpOp::Eq => self.cmp(BinKind::Eq, t, a, b),
                CmpOp::Lt => self.cmp(BinKind::Lt, t, a, b),
                CmpOp::Le => self.cmp(BinKind::Le, t, a, b),
                CmpOp::Gt => self.cmp(BinKind::Gt, t, a, b),
                CmpOp::Ge => self.cmp(BinKind::Ge, t, a, b),
                // `!=` is the negation of `==`: a NaN is unequal to everything.
                CmpOp::Ne => self.cmp(BinKind::Ne, t, a, b),
            };
        }
        // Integers and characters: both sides extended to 64 bits by the type's signedness.
        let (a, b) = (self.ext(a, signed), self.ext(b, signed));
        let k = match op {
            CmpOp::Eq => BinKind::Eq,
            CmpOp::Ne => BinKind::Ne,
            CmpOp::Lt if unsigned64 => BinKind::LtU,
            CmpOp::Le if unsigned64 => BinKind::LeU,
            CmpOp::Gt if unsigned64 => BinKind::GtU,
            CmpOp::Ge if unsigned64 => BinKind::GeU,
            CmpOp::Lt => BinKind::LtS,
            CmpOp::Le => BinKind::LeS,
            CmpOp::Gt => BinKind::GtS,
            CmpOp::Ge => BinKind::GeS,
        };
        self.cmp(k, ScalarTy::I64, a, b)
    }

    pub fn cmp(&mut self, k: BinKind, t: ScalarTy, a: Operand, b: Operand) -> Operand {
        self.em.tmp(ScalarTy::I32, Op::Bin(k, t, a, b))
    }

    fn widen_f64(&mut self, a: Operand, ty: TypeId) -> Operand {
        match self.lw.ir.types.get(ty) {
            Some(Ty::Float(bench_ir::FloatTy::F64)) => a,
            Some(Ty::Float(bench_ir::FloatTy::F32)) => self.em.tmp(
                ScalarTy::F64,
                Op::Convert {
                    from: ScalarTy::F32,
                    to: ScalarTy::F64,
                    signed: false,
                    a,
                },
            ),
            other => {
                let signed = matches!(other, Some(Ty::Int(i)) if i.signed());
                self.em.tmp(
                    ScalarTy::F64,
                    Op::Convert {
                        from: ScalarTy::I32,
                        to: ScalarTy::F64,
                        signed,
                        a,
                    },
                )
            }
        }
    }
}
