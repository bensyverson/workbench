//! Function values while lowering a body: reading one from an expression (a lambda, a function
//! by name, a parameter or a `let` that holds one), binding one to a local, passing one on, and
//! calling one. A call of a function value is a direct `Call` of the lifted lambda (or a `Prim`
//! of a core function, or the closure union's `apply`): no function value reaches the IR.

use super::fx::Fx;
use super::shape::{FnSig, FnVal, Shape, Target};
use super::{LowerError, R, Src, Subst};
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::TypeId;
use bench_check::{DeclInfo, Res};
use bench_syntax::ast::{ExprId as AExpr, ExprKind as K};
use wb_base::Span;

impl Fx<'_, '_> {
    /// A parameter that holds a function value of this shape: one IR parameter per run-time
    /// value the shape needs, in the place the function parameter was.
    pub fn param_fnval(&mut self, id: bench_check::LocalId, name: &str, shape: Shape, at: SrcSpan) -> R<()> {
        let tys = self.lw.flat_types(&shape, at)?;
        let mut vals = Vec::new();
        for (i, t) in tys.into_iter().enumerate() {
            vals.push(self.fb.param(&format!("{name}.{i}"), t, ParamMode::Value));
        }
        self.fvals.insert(id, FnVal { shape, vals });
        Ok(())
    }

    /// The function value an expression stands for.
    pub fn fnval_of(&mut self, x: AExpr) -> R<FnVal> {
        let sp = self.espan(x);
        let mut x = x;
        while let K::Paren(i) = &self.cfile().parsed.ast[x].kind {
            x = *i;
        }
        let info = self.info(x)?;
        match &info.res {
            Res::Lambda(li) => {
                let (mut vals, mut fcaps, mut fvals) = (Vec::new(), Vec::new(), Vec::new());
                for cap in &li.captures {
                    let ty = self.local_info(*cap, sp)?.ty;
                    if self.lw.is_func(self.src, ty) {
                        let Some(fv) = self.fvals.get(cap) else {
                            return Err(self.internal(sp, "a captured function value the lowering never saw"));
                        };
                        fcaps.push(fv.shape.clone());
                        fvals.extend(fv.vals.iter().copied());
                    } else {
                        vals.push(self.local_ref(*cap, sp)?);
                    }
                }
                vals.extend(fvals);
                let target = Target::Lambda {
                    src: self.src,
                    file: self.file,
                    expr: x,
                    decl: self.decl,
                    targs: self.targs.clone(),
                };
                Ok(FnVal {
                    shape: Shape { target, fcaps },
                    vals,
                })
            }
            Res::Local(l) => match self.fvals.get(l) {
                Some(fv) => Ok(fv.clone()),
                // A `let` copy of an optional function field, opened by a test: a value of data.
                None => {
                    let ty = self.local_info(*l, sp)?.ty;
                    match self.lw.checked(self.src).types.optional_inner(ty) {
                        Some(t) if self.lw.is_func(self.src, t) => self.data_fnval(x, sp),
                        _ => Err(self.internal(sp, "a function-typed name the lowering never bound")),
                    }
                }
            },
            Res::Func(d) => {
                let generic = matches!(self.c.decl(*d), Some(DeclInfo::Fn(sig)) if !sig.type_params.is_empty());
                if generic {
                    return Err(self.internal(
                        sp,
                        "a generic function used by name as a function value (the checker refuses it, A032)",
                    ));
                }
                Ok(FnVal {
                    shape: Shape::leaf(Target::Named { decl: *d }),
                    vals: Vec::new(),
                })
            }
            Res::CoreFn(d) => {
                let name = self.decl_name(*d).to_string();
                let sig = self.fn_sig_of(info.ty, sp)?;
                Ok(FnVal {
                    shape: Shape::leaf(Target::Core {
                        name,
                        params: sig.params,
                        ret: sig.ret,
                    }),
                    vals: Vec::new(),
                })
            }
            _ if matches!(self.cfile().parsed.ast[x].kind, K::IfExpr { .. } | K::MatchExpr { .. }) => {
                self.choice_fnval(x, sp)
            }
            // A field, an item or any other read of a function value held in data: a value of the
            // closure union of its signature.
            _ => self.data_fnval(x, sp),
        }
    }

    /// The IR signature of a checker function type.
    pub fn fn_sig_of(&mut self, t: bench_check::TyId, sp: Span) -> R<FnSig> {
        let at = super::src_span(self.file, sp);
        let subst: Subst = self.subst.clone();
        self.lw.fn_sig(self.src, t, &subst, at)
    }

    /// `let f = <function value>`: the value's run-time parts are copied into fresh locals now,
    /// so a later change to a captured variable does not reach the lambda (`[decide.capture]`).
    pub fn bind_fnval(&mut self, local: bench_check::LocalId, value: AExpr) -> R<()> {
        let fv = self.fnval_of(value)?;
        let mut vals = Vec::new();
        for (i, v) in fv.vals.iter().enumerate() {
            let ty = self.fb.local_ty(*v);
            let read = self.e(ty, ExprKind::Local(*v));
            let name = format!("{}.{i}", self.local_info(local, self.espan(value))?.name);
            let fresh = self.local(&name, ty);
            self.emit(StmtKind::Let(fresh, read));
            vals.push(fresh);
        }
        self.fvals.insert(local, FnVal { shape: fv.shape, vals });
        Ok(())
    }

    /// A call of a function value with `args` (already values of the parameter types).
    pub fn call_fnval(&mut self, fv: &FnVal, sig: &FnSig, args: Vec<ExprId>, sp: Span) -> R<ExprId> {
        let at = super::src_span(self.file, sp);
        let fails_now = self.lw.shape_fails(&fv.shape, at)?;
        let mut all: Vec<Arg> = Vec::new();
        for v in &fv.vals {
            let ty = self.fb.local_ty(*v);
            all.push(Arg::Value(self.e(ty, ExprKind::Local(*v))));
        }
        all.extend(args.iter().map(|a| Arg::Value(*a)));
        self.at(sp);
        match &fv.shape.target {
            Target::Core { name, .. } => {
                let args = all
                    .into_iter()
                    .map(|a| if let Arg::Value(e) = a { e } else { unreachable!() })
                    .collect();
                Ok(self.e(
                    sig.ret,
                    ExprKind::Prim {
                        op: PrimOp::new(name),
                        args,
                    },
                ))
            }
            target => {
                let func = match target {
                    Target::Lambda { .. } => self.lw.lifted_func(&fv.shape, at)?,
                    Target::Named { decl } => {
                        let fails: Option<TypeId> = None;
                        self.lw.instance(Src::User, *decl, Vec::new(), Vec::new(), fails)
                    }
                    Target::Dyn(u) => self.lw.apply_func(*u),
                    Target::Core { .. } => unreachable!(),
                };
                self.at(sp);
                let call = self.e(sig.ret, ExprKind::Call { func, args: all });
                if fails_now.is_some() && self.auto_try {
                    return self.hoist_try(call, sig.ret, sp);
                }
                Ok(call)
            }
        }
    }

    /// A lambda or a function's name where a value stands (a `??` operand, an argument of a
    /// function value, a late assignment): a case of the closure union of its own signature.
    pub fn fn_value(&mut self, x: AExpr, sp: Span) -> R<ExprId> {
        let ty = self.info(x)?.ty;
        let t = self.ty(ty, sp)?;
        let Some(u) = self.lw.union_of_ty(t) else {
            return Err(self.unsupported(sp, "a function value from this kind of expression"));
        };
        let fv = self.fnval_of(x)?;
        let fv = self.defunctionalize(fv, u)?;
        self.at(sp);
        Ok(self.e(t, ExprKind::Local(fv.vals[0])))
    }

    /// A function value read from data: the closure-union value the expression gives, in a local.
    fn data_fnval(&mut self, x: AExpr, sp: Span) -> R<FnVal> {
        let e = self.expr(x)?;
        let ty = self.ety(e);
        let Some(u) = self.lw.union_of_ty(ty) else {
            return Err(self.unsupported(sp, "a function value from this kind of expression"));
        };
        let l = self.spill_local("fn", e);
        Ok(FnVal {
            shape: Shape::leaf(Target::Dyn(u)),
            vals: vec![l],
        })
    }

    /// A function value chosen at run time (`if c { f } else { g }`): defunctionalized.
    fn choice_fnval(&mut self, x: AExpr, sp: Span) -> R<FnVal> {
        let (cond, then, otherwise, subject_arms) = match &self.cfile().parsed.ast[x].kind {
            K::IfExpr { cond, then, otherwise } => (Some(*cond), *then, *otherwise, None),
            K::MatchExpr { subject, arms } => (None, x, x, Some((*subject, arms.clone()))),
            _ => return Err(self.internal(sp, "a choice of function values that is no `if` or `match`")),
        };
        let sig = self.fn_sig_of_expr(x, sp)?;
        let at = super::src_span(self.file, sp);
        let key = (self.src, self.file, x, self.decl, self.targs.clone());
        let u = self.lw.choice_union(key, sig, at);
        let ty = self.lw.unions[u].ty;
        let saved = self.fn_choice.replace(u);
        let made = match (cond, subject_arms) {
            (Some(cond), _) => self.expr(cond).and_then(|c| {
                self.cond_value(c, ty, sp, |fx| fx.arm_value(then, ty), |fx| fx.arm_value(otherwise, ty))
            }),
            (None, Some((subject, arms))) => self.match_expr(subject, &arms, x, ty, sp),
            _ => unreachable!(),
        };
        self.fn_choice = saved;
        let l = self.spill_local("fn", made?);
        Ok(FnVal {
            shape: Shape::leaf(Target::Dyn(u)),
            vals: vec![l],
        })
    }
}

#[allow(dead_code)]
fn _unused(_: LowerError, _: TypeId) {}
