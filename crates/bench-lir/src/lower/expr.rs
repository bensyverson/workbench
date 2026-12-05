//! Expressions: each gives the flat slots of its value as operands.

use super::fx::{Fx, MAX_EXPR_DEPTH, Vals, kind_name};
use super::shape::{eq, fill, slots_of, zeros};
use super::{NotCompiled, R};
use crate::layout::Shape;
use crate::lir::{BinKind, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{CmpOp, ExprId, ExprKind, SrcSpan, Ty, TypeId};

impl Fx<'_, '_> {
    /// Evaluates `es` in order. A value read from a local is copied when a later one may change
    /// that local (an `inout` call), so the order the source wrote holds.
    pub fn exprs(&mut self, es: &[ExprId]) -> R<Vec<Vals>> {
        let mut out = Vec::new();
        for (i, e) in es.iter().enumerate() {
            let v = self.expr(*e)?;
            let mut later = false;
            for x in &es[i + 1..] {
                later |= self.mutates(*x);
            }
            out.push(if later { self.snapshot(&v) } else { v });
        }
        Ok(out)
    }

    pub fn expr(&mut self, e: ExprId) -> R<Vals> {
        let span = self.f.expr(e).map_or(super::none_span(), |x| x.span);
        if self.depth >= MAX_EXPR_DEPTH {
            return self.err("expression nested too deep", span);
        }
        self.depth += 1;
        let r = self.expr_inner(e);
        self.depth -= 1;
        r
    }

    fn one(&mut self, e: ExprId) -> R<Operand> {
        let v = self.expr(e)?;
        v.first()
            .copied()
            .ok_or_else(|| NotCompiled::new("unit value", super::none_span()))
    }

    fn ty_of(&self, e: ExprId) -> TypeId {
        self.f.expr(e).map_or(TypeId(0), |x| x.ty)
    }

    /// The operands of the part `i` of a record or tuple value of type `ty`.
    fn part(&mut self, ty: TypeId, i: u32, v: &[Operand], span: SrcSpan) -> R<Vals> {
        let lay = self.lay_of(ty, span)?;
        let Shape::Fields(parts) = &lay.shape else {
            return self.err("field of a non-record", span);
        };
        let Some(p) = parts.get(i as usize) else {
            return self.err("field out of range", span);
        };
        Ok(slots_of(p).into_iter().map(|s| v[s as usize]).collect())
    }

    fn expr_inner(&mut self, e: ExprId) -> R<Vals> {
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
            ExprKind::Cmp { op, a, b } | ExprKind::CmpNum { op, a, b } => {
                let vs = self.exprs(&[*a, *b])?;
                vec![self.compare(*op, self.ty_of(*a), self.ty_of(*b), vs[0][0], vs[1][0])]
            }
            ExprKind::Eq(a, b) | ExprKind::Ne(a, b) => {
                let vs = self.exprs(&[*a, *b])?;
                let lay = self.lay_of(self.ty_of(*a), span)?;
                let r = eq(&mut self.em, &lay.shape, &lay.flat, &vs[0], &vs[1]);
                if matches!(x.kind, ExprKind::Ne(..)) {
                    vec![self.em.tmp(ScalarTy::I32, Op::Un(UnKind::Eqz, ScalarTy::I32, r))]
                } else {
                    vec![r]
                }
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
            ExprKind::Select { cond, a, b } => {
                let cv = self.one(*cond)?;
                self.em.open();
                let av = self.expr(*a)?;
                let then = self.em.close();
                self.em.open();
                let bv = self.expr(*b)?;
                let els = self.em.close();
                let lay = self.lay_of(ty, span)?;
                // An arm with no statements is a plain operand: a select per slot.
                if self.em.is_empty_block(then) && self.em.is_empty_block(els) {
                    av.iter()
                        .zip(&bv)
                        .zip(&lay.flat)
                        .map(|((p, q), t)| self.em.tmp(*t, Op::Select { cond: cv, a: *p, b: *q }))
                        .collect()
                } else {
                    let r = self.em.locals_of(&lay.flat);
                    for (blk, vals) in [(then, &av), (els, &bv)] {
                        for (t, v) in r.iter().zip(vals.iter()) {
                            self.em.push_to(
                                blk,
                                Stmt::Set {
                                    dst: *t,
                                    op: Op::Move(*v),
                                },
                            );
                        }
                    }
                    self.em.emit(Stmt::If {
                        cond: cv,
                        then,
                        els: Some(els),
                    });
                    r.into_iter().map(Operand::Local).collect()
                }
            }
            ExprKind::Convert { kind, a } => {
                let v = self.one(*a)?;
                vec![self.convert(*kind, self.ty_of(*a), ty, v, span)?]
            }
            ExprKind::Wrap(a) => {
                let mut v = vec![c32(1)];
                v.extend(self.expr(*a)?);
                v
            }
            ExprKind::None => {
                let lay = self.lay_of(ty, span)?;
                zeros(&lay.flat)
            }
            ExprKind::IsNone(a) => {
                let v = self.expr(*a)?;
                vec![self.em.tmp(ScalarTy::I32, Op::Un(UnKind::Eqz, ScalarTy::I32, v[0]))]
            }
            ExprKind::Unwrap(a) => self.expr(*a)?.split_off(1),
            ExprKind::Make { fields } => self.exprs(fields)?.into_iter().flatten().collect(),
            ExprKind::MakeTuple(xs) | ExprKind::MakeVec(xs) => self.exprs(xs)?.into_iter().flatten().collect(),
            ExprKind::MakeCase { case, fields } => {
                let vs = self.exprs(fields)?;
                let lay = self.lay_of(ty, span)?;
                let Shape::Union { slot, cases, .. } = &lay.shape else {
                    return self.err("case of a non-union", span);
                };
                let mut out = zeros(&lay.flat);
                out[*slot as usize] = c32(*case as i32);
                let Some(shapes) = cases.get(*case as usize) else {
                    return self.err("case out of range", span);
                };
                for (p, v) in shapes.iter().zip(vs) {
                    for (s, o) in slots_of(p).into_iter().zip(v) {
                        out[s as usize] = o;
                    }
                }
                out
            }
            ExprKind::Member(i) => vec![c32(*i as i32)],
            ExprKind::Field(a, i) | ExprKind::Item(a, i) => {
                let v = self.expr(*a)?;
                self.part(self.ty_of(*a), *i, &v, span)?
            }
            ExprKind::Comp(a, i) => {
                let v = self.expr(*a)?;
                match v.get(*i as usize) {
                    Some(o) => vec![*o],
                    None => return self.err("component out of range", span),
                }
            }
            ExprKind::Index(a, b) => {
                let vs = self.exprs(&[*a, *b])?;
                if !matches!(ir.types.get(self.ty_of(*a)), Some(Ty::Vec(_))) {
                    return self.err("index of a list", span);
                }
                vec![self.vec_index(&vs[0], vs[1][0], self.ty_of(*b), span)?]
            }
            ExprKind::IsCase(a, c) => {
                let v = self.expr(*a)?;
                vec![
                    self.em
                        .tmp(ScalarTy::I32, Op::Bin(BinKind::Eq, ScalarTy::I32, v[0], c32(*c as i32))),
                ]
            }
            ExprKind::Call { func, args } => self.call(*func, args, span)?.1,
            ExprKind::Prim { op, args } => {
                let vs = self.exprs(args)?;
                let tys: Vec<TypeId> = args.iter().map(|a| self.ty_of(*a)).collect();
                self.prim(&op.0, ty, &tys, vs, span)?
            }
            other => return self.err(kind_name(other), span),
        })
    }

    fn literal(&mut self, ty: TypeId, v: &bench_ir::Value, span: SrcSpan) -> R<Vals> {
        let lay = self.lay_of(ty, span)?;
        let mut out = zeros(&lay.flat);
        match fill(&self.lw.ir.types, ty, &lay.shape, v, &mut out) {
            Some(()) => Ok(out),
            None => self.err("literal", span),
        }
    }

    /// An ordered comparison of two numbers (or characters), exact across types.
    fn compare(&mut self, op: CmpOp, ta: TypeId, tb: TypeId, a: Operand, b: Operand) -> Operand {
        let types = &self.lw.ir.types;
        let fa = matches!(types.get(ta), Some(Ty::Float(_)));
        let fb = matches!(types.get(tb), Some(Ty::Float(_)));
        let signed = |t: TypeId| matches!(types.get(t), Some(Ty::Int(i)) if i.signed());
        if fa || fb {
            let (a, b) = (self.widen_f64(a, ta), self.widen_f64(b, tb));
            let t = ScalarTy::F64;
            return match op {
                CmpOp::Eq => self.cmp(BinKind::Eq, t, a, b),
                CmpOp::Lt => self.cmp(BinKind::Lt, t, a, b),
                CmpOp::Le => self.cmp(BinKind::Le, t, a, b),
                CmpOp::Gt => self.cmp(BinKind::Gt, t, a, b),
                CmpOp::Ge => self.cmp(BinKind::Ge, t, a, b),
                // A NaN is neither less nor greater: `!=` of two numbers is false then.
                CmpOp::Ne => {
                    let l = self.cmp(BinKind::Lt, t, a, b);
                    let g = self.cmp(BinKind::Gt, t, a, b);
                    self.cmp(BinKind::Or, ScalarTy::I32, l, g)
                }
            };
        }
        // Integers and characters: both sides extended to 64 bits by their own signedness.
        let (a, b) = (self.ext(a, signed(ta)), self.ext(b, signed(tb)));
        let k = match op {
            CmpOp::Eq => BinKind::Eq,
            CmpOp::Ne => BinKind::Ne,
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
