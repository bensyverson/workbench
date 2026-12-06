//! Expressions that take or give counted values: they know which operands they keep (made owned)
//! and which they only look at (released if they were temporaries). The rest are `expr_inner`'s.

use super::R;
use super::fx::{Fx, Vals};
use super::own::Ev;
use super::shape::{eq, slots_of, zeros};
use crate::layout::Shape;
use crate::lir::{BinKind, Callee, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ExprId, ExprKind, SrcSpan, Ty, TypeId};

const I32: ScalarTy = ScalarTy::I32;

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Fx<'_, '_> {
    /// Each of `es` as an owned value, flattened (the parts of a record, a tuple, a case).
    fn owned_parts(&mut self, es: &[ExprId], span: SrcSpan) -> R<Vals> {
        let evs = self.evs(es)?;
        let mut out = Vec::new();
        for (ev, e) in evs.into_iter().zip(es) {
            let ty = self.ty_of(*e);
            out.extend(self.own(ev, ty, span)?);
        }
        Ok(out)
    }

    pub(super) fn ev_inner(&mut self, e: ExprId) -> R<Ev> {
        let f = self.f;
        let ir = self.lw.ir;
        let Some(x) = f.expr(e) else {
            return self.err("bad expression", super::none_span());
        };
        let (span, ty) = (x.span, x.ty);
        Ok(match &x.kind {
            ExprKind::Eq(a, b) | ExprKind::Ne(a, b) => {
                let evs = self.evs(&[*a, *b])?;
                let aty = self.ty_of(*a);
                // `==` ignores a param reference (bench-rt compares the copies); the shape's
                // compare would compare the reference slots too.
                if super::param::holds_param(&ir.types, aty) {
                    return self.err("== on a Param", span);
                }
                let lay = self.lay_of(aty, span)?;
                let streq = lay.shape.has_pointers().then(|| self.lw.str_eq_func());
                let mut bad = false;
                let r = eq(
                    &mut self.em,
                    &lay.shape,
                    &lay.flat,
                    &evs[0].vals,
                    &evs[1].vals,
                    &mut |em, pty, p, q| match (ir.types.get(pty), streq) {
                        (Some(Ty::Str), Some(f)) => {
                            let d = em.local(I32);
                            em.emit(Stmt::Call {
                                dsts: vec![d],
                                callee: Callee::Func(f),
                                args: vec![p, q],
                            });
                            Operand::Local(d)
                        }
                        _ => {
                            bad = true;
                            c32(0)
                        }
                    },
                );
                if bad {
                    return self.err("== on lists", span);
                }
                let r = if matches!(x.kind, ExprKind::Ne(..)) {
                    self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, r))
                } else {
                    r
                };
                self.release(&evs[0], aty, span)?;
                self.release(&evs[1], aty, span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Select { cond, a, b } => {
                let cv = self.one(*cond)?;
                self.em.open();
                let av = self.ev(*a)?;
                let av = self.own(av, ty, span)?;
                let then = self.em.close();
                self.em.open();
                let bv = self.ev(*b)?;
                let bv = self.own(bv, ty, span)?;
                let els = self.em.close();
                let lay = self.lay_of(ty, span)?;
                // An arm with no statements is a plain operand: a select per slot.
                if self.em.is_empty_block(then) && self.em.is_empty_block(els) {
                    let vals = av
                        .iter()
                        .zip(&bv)
                        .zip(&lay.flat)
                        .map(|((p, q), t)| self.em.tmp(*t, Op::Select { cond: cv, a: *p, b: *q }))
                        .collect();
                    Ev::owned(vals)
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
                    Ev::owned(r.into_iter().map(Operand::Local).collect())
                }
            }
            ExprKind::Wrap(a) => {
                let ev = self.ev(*a)?;
                let aty = self.ty_of(*a);
                let mut v = vec![c32(1)];
                v.extend(self.own(ev, aty, span)?);
                Ev::owned(v)
            }
            ExprKind::None => {
                let lay = self.lay_of(ty, span)?;
                Ev::owned(zeros(&lay.flat))
            }
            ExprKind::IsNone(a) => {
                let ev = self.ev(*a)?;
                let r = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, ev.vals[0]));
                self.release(&ev, self.ty_of(*a), span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Unwrap(a) => {
                let mut ev = self.ev(*a)?;
                ev.vals = ev.vals.split_off(1);
                ev
            }
            ExprKind::Make { fields } => {
                let mut parts = self.owned_parts(fields, span)?;
                // A Param record made here is plain: its reference slot is 0.
                if self.lw.ir.types.is_param_record(ty) {
                    parts.push(c32(0));
                }
                Ev::owned(parts)
            }
            ExprKind::MakeTuple(xs) | ExprKind::MakeVec(xs) => Ev::owned(self.owned_parts(xs, span)?),
            ExprKind::MakeCase { case, fields } => {
                let vs = self.evs(fields)?;
                let mut owned = Vec::new();
                for (ev, e) in vs.into_iter().zip(fields) {
                    let fty = self.ty_of(*e);
                    owned.push(self.own(ev, fty, span)?);
                }
                let lay = self.lay_of(ty, span)?;
                let Shape::Union { slot, cases, .. } = &lay.shape else {
                    return self.err("case of a non-union", span);
                };
                let mut out = zeros(&lay.flat);
                out[*slot as usize] = c32(*case as i32);
                let Some(shapes) = cases.get(*case as usize) else {
                    return self.err("case out of range", span);
                };
                for (p, v) in shapes.iter().zip(owned) {
                    for (s, o) in slots_of(p).into_iter().zip(v) {
                        out[s as usize] = o;
                    }
                }
                Ev::owned(out)
            }
            ExprKind::MakeList(xs) => self.make_list(xs, ty, span)?,
            ExprKind::Field(a, i) | ExprKind::Item(a, i) => {
                let ev = self.ev(*a)?;
                let aty = self.ty_of(*a);
                // `value` of a Param record: the live param when it is a reference.
                if matches!(x.kind, ExprKind::Field(..))
                    && let Some(v) = self.param_field(aty, &ev.vals, *i, span)?
                {
                    return Ok(Ev::borrowed(v));
                }
                let lay = self.lay_of(aty, span)?;
                let Shape::Fields(parts) = &lay.shape else {
                    return self.err("field of a non-record", span);
                };
                let Some(p) = parts.get(*i as usize) else {
                    return self.err("field out of range", span);
                };
                let part: Vals = slots_of(p).into_iter().map(|s| ev.vals[s as usize]).collect();
                if ev.owned && lay.shape.has_pointers() {
                    // The part outlives the temporary that held it.
                    self.dup_vals(p, &ev.vals, span);
                    self.drop_vals(&lay.shape, &ev.vals, span);
                    Ev::owned(part)
                } else {
                    Ev {
                        vals: part,
                        owned: ev.owned,
                    }
                }
            }
            ExprKind::Comp(a, i) => {
                let v = self.expr(*a)?;
                match v.get(*i as usize) {
                    Some(o) => Ev::borrowed(vec![*o]),
                    None => return self.err("component out of range", span),
                }
            }
            ExprKind::Index(a, b) => {
                if matches!(ir.types.get(self.ty_of(*a)), Some(Ty::Vec(_))) {
                    let vs = self.exprs(&[*a, *b])?;
                    Ev::borrowed(vec![self.vec_index(&vs[0], vs[1][0], self.ty_of(*b), span)?])
                } else {
                    self.list_index(*a, *b, span)?
                }
            }
            ExprKind::IsCase(a, c) => {
                let ev = self.ev(*a)?;
                let r = self.em.tmp(I32, Op::Bin(BinKind::Eq, I32, ev.vals[0], c32(*c as i32)));
                self.release(&ev, self.ty_of(*a), span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Retype(a) => self.ev(*a)?,
            ExprKind::Call { func, args } => Ev::owned(self.call(*func, args, span)?.1),
            ExprKind::Prim { op, args } => self.prim_ev(&op.0, args, ty, span)?,
            _ => Ev::borrowed(self.expr_inner(e)?),
        })
    }

    /// `concat` of strings (an interpolation of strings): one charge for the text made.
    fn concat(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let mut chars = c32(0);
        for ev in &evs {
            let n = self.load_u32(ev.vals[0], 8);
            chars = self.bin32(BinKind::Add, chars, n);
        }
        let site = self.site(&[bench_rt::TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n: chars, site });
        let cat = self.lw.str_cat_func();
        let mut acc = evs[0].vals[0];
        let mut temp: Option<Operand> = None;
        for ev in &evs[1..] {
            let out = self.em.local(I32);
            self.em.emit(Stmt::Call {
                dsts: vec![out],
                callee: Callee::Func(cat),
                args: vec![acc, ev.vals[0]],
            });
            if let Some(t) = temp {
                let h = self.heap_of(tys[0], span)?;
                self.em.emit(Stmt::Drop { value: t, heap: h });
            }
            acc = Operand::Local(out);
            temp = Some(acc);
        }
        if temp.is_none() {
            // One string: its text, as the same block. Owning it (a dup when borrowed) hands its
            // count to the result, so it is not released below.
            let vals = self.own(evs[0].clone(), tys[0], span)?;
            return Ok(Ev::owned(vals));
        }
        let result = Ev::owned(vec![acc]);
        for (ev, ty) in evs.iter().zip(tys) {
            self.release(ev, *ty, span)?;
        }
        Ok(result)
    }

    fn prim_ev(&mut self, name: &str, args: &[ExprId], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ir = self.lw.ir;
        let tys: Vec<TypeId> = args.iter().map(|a| self.ty_of(*a)).collect();
        let is_list = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::List { .. }));
        match (name, tys.as_slice()) {
            ("count", [t]) if is_list(t) => {
                let ev = self.ev(args[0])?;
                return Ok(Ev::borrowed(self.list_count(ev, *t, span)?));
            }
            ("add", [ta, tb]) if is_list(ta) || matches!(ir.types.get(*ta), Some(Ty::Str)) => {
                let mut evs = self.evs(args)?;
                let b = evs.pop().unwrap_or(Ev::borrowed(Vec::new()));
                let a = evs.pop().unwrap_or(Ev::borrowed(Vec::new()));
                return self.add(a, b, (*ta, *tb), ty, span);
            }
            ("concat", ts) if !ts.is_empty() && ts.iter().all(|t| matches!(ir.types.get(*t), Some(Ty::Str))) => {
                return self.concat(args, &tys, span);
            }
            _ => {}
        }
        // A primitive over heap values has no native lowering yet (but those above): the bridge.
        let mut heap = false;
        for t in tys.iter().chain(std::iter::once(&ty)) {
            heap |= self.layout_has_ptr(*t, span)?;
        }
        if heap {
            let evs = self.evs(args)?;
            return self.bridged(name, &tys, ty, evs, span);
        }
        let vs = self.exprs(args)?;
        match self.prim(name, ty, &tys, vs.clone(), span)? {
            Some(v) => Ok(Ev::borrowed(v)),
            None => self.bridged(name, &tys, ty, vs.into_iter().map(Ev::borrowed).collect(), span),
        }
    }
}
