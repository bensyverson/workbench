//! Calls that take or make function values: your functions with a function parameter, the core's
//! higher-order functions (calls of their Bench bodies), a call of a function value, `List` and
//! `unwrap`. Each is a direct `Call` of a copy made for the shapes it is given.

use super::fx::Fx;
use super::shape::{FnVal, Shape};
use super::{LowerError, R, Src, Subst, src_span};
use crate::ir::*;
use crate::types::TypeId;
use bench_check::{CallArg, CallInfo, DeclInfo, DeclRef, FileId};
use bench_syntax::ast::{Decl, ExprId as AExpr};
use wb_base::Span;

impl Fx<'_, '_> {
    /// The body of a core higher-order function, by its name in `core_bodies.bench`.
    fn core_body(&self, name: &str, sp: Span) -> R<DeclRef> {
        let cores = self.lw.cores;
        for (i, d) in cores.file(FileId(0)).parsed.file.decls.iter().enumerate() {
            if let Decl::Fn(f) = d
                && f.head.name == name
            {
                return Ok(DeclRef {
                    file: FileId(0),
                    index: i as u32,
                });
            }
        }
        Err(self.internal(sp, &format!("no core body named {name}")))
    }

    /// A call of a copy of `d` (of `src`'s program) made for the shapes of the function values
    /// among `args`: those arguments become what their shapes need at run time, in their place.
    #[allow(clippy::too_many_arguments)]
    pub fn inst_call(
        &mut self,
        src: Src,
        d: DeclRef,
        args: &[CallArg],
        targs: Vec<TypeId>,
        t: TypeId,
        sp: Span,
    ) -> R<ExprId> {
        let c = self.lw.checked(src);
        let Some(DeclInfo::Fn(sig)) = c.decl(d) else {
            return Err(self.internal(
                sp,
                &format!("a call of a declaration that is not a function ({src:?} {d:?})"),
            ));
        };
        let at = src_span(self.file, sp);
        let callee_subst: Subst = sig.type_params.iter().copied().zip(targs.iter().copied()).collect();
        // The function values among the arguments, by parameter.
        let mut fvs: Vec<(usize, FnVal)> = Vec::new();
        for (i, ps) in sig.params.iter().enumerate() {
            if self.lw.is_func(src, ps.ty) {
                let fv = match (args.get(i), ps.default) {
                    (Some(a), _) => self.fnval_of(a.expr)?,
                    // The default is a lambda or a function name of the declaring file, read
                    // there with the callee's type arguments.
                    (None, Some(dflt)) => {
                        let saved_targs = std::mem::replace(&mut self.targs, targs.clone());
                        let saved_subst = std::mem::replace(&mut self.subst, callee_subst.clone());
                        let fv = self.in_decl(d, |fx| fx.fnval_of(dflt));
                        self.targs = saved_targs;
                        self.subst = saved_subst;
                        fv?
                    }
                    (None, None) => return Err(self.internal(sp, "a missing function argument with no default")),
                };
                fvs.push((i, fv));
            }
        }
        // A shape that nests inside itself down a chain of copies would not end: that parameter
        // takes a closure union instead.
        let shapes: Vec<Shape> = fvs.iter().map(|(_, f)| f.shape.clone()).collect();
        for k in self.lw.grows(src, d, &shapes) {
            let fsig = self.lw.fn_sig(src, sig.params[fvs[k].0].ty, &callee_subst, at)?;
            self.lw.union_for(src, d, &targs, k, fsig, at);
        }
        for (k, slot) in fvs.iter_mut().enumerate() {
            if let Some(u) = self.lw.dyn_params.get(&(src, d, targs.clone(), k)).copied() {
                let fv = slot.1.clone();
                slot.1 = self.defunctionalize(fv, u)?;
            }
        }
        let shapes: Vec<Shape> = fvs.iter().map(|(_, f)| f.shape.clone()).collect();
        let mut srcs: Vec<(Option<AExpr>, bool, TypeId, Option<AExpr>)> = Vec::new();
        for (i, ps) in sig.params.iter().enumerate() {
            if fvs.iter().any(|(j, _)| *j == i) {
                continue;
            }
            let pt = self.lw.ir_ty_in(c, ps.ty, &callee_subst, at)?;
            match args.get(i) {
                Some(a) => srcs.push((Some(a.expr), a.inout, pt, None)),
                None => srcs.push((None, false, pt, ps.default)),
            }
        }
        let parts = self.args_in_order(&srcs, d, sp)?;
        let mut parts = parts.into_iter();
        let mut all: Vec<Arg> = Vec::new();
        for (i, _) in sig.params.iter().enumerate() {
            match fvs.iter().find(|(j, _)| *j == i) {
                Some((_, fv)) => {
                    for v in &fv.vals {
                        let ty = self.fb.local_ty(*v);
                        all.push(Arg::Value(self.e(ty, ExprKind::Local(*v))));
                    }
                }
                None => match parts.next() {
                    Some(p) => all.push(p),
                    None => return Err(self.internal(sp, "fewer arguments than parameters")),
                },
            }
        }
        let fails = match (src, shapes.first()) {
            (Src::Core, Some(s)) => self.lw.shape_fails(s, at)?,
            _ => None,
        };
        let can_fail = sig.fails.can_fail() || fails.is_some();
        let places = self.refresh_places(&all);
        let func = self.lw.instance(src, d, targs, shapes, fails);
        self.at(sp);
        let call = self.e(t, ExprKind::Call { func, args: all });
        if !places.is_empty() {
            // A write through an `inout` argument refreshes the derived fields of the records it
            // reaches: after the call here, or in each arm of the `TryCall` that will hold it.
            if can_fail {
                self.pending_refresh.insert(call, places);
            } else {
                if matches!(self.kind(t), crate::types::Ty::Unit) {
                    self.emit(StmtKind::Eval(call));
                    self.refresh_all(&places, sp)?;
                    return Ok(self.e(t, ExprKind::None));
                }
                let l = self.spill_local("c", call);
                self.refresh_all(&places, sp)?;
                return Ok(self.e(t, ExprKind::Local(l)));
            }
        }
        if fails.is_some() && self.auto_try {
            return self.hoist_try(call, t, sp);
        }
        Ok(call)
    }

    /// `map`, `filter`, ... : a call of the body, specialized for the lambda it is given.
    pub fn hof_call(&mut self, ci: &CallInfo, name: &str, t: TypeId, sp: Span) -> R<ExprId> {
        let first_ty = ci.args.first().and_then(|a| self.info(a.expr).ok()).map(|i| i.ty);
        let on_bytes = first_ty.is_some_and(|ft| matches!(self.c.types.kind(ft), bench_check::TyKind::Bytes));
        let body = if on_bytes {
            if name == "splitBefore" {
                return Err(self.unsupported(sp, &format!("`{name}` on `Bytes`")));
            }
            self.core_body(&format!("hof_{name}_bytes"), sp)?
        } else {
            self.core_body(&format!("hof_{name}"), sp)?
        };
        let mut targs = Vec::new();
        for a in &ci.type_args {
            targs.push(self.ty(*a, sp)?);
        }
        // A `Bytes` body is concrete in the element (`u8`), the list function's first type argument.
        if on_bytes && !targs.is_empty() {
            targs.remove(0);
        }
        self.inst_call(Src::Core, body, &ci.args, targs, t, sp)
    }

    /// A `Bytes` accessor, setter, `fill` or `copy`: a call of its core body.
    pub fn bytes_call(&mut self, ci: &CallInfo, name: &str, t: TypeId, sp: Span) -> R<ExprId> {
        // `fill` and `copy` have a body for each number of arguments (`core_bodies.bench`).
        let body = match name {
            "fill" | "copy" => format!("bytes_{name}{}", ci.args.len() - 1),
            _ => format!("bytes_{name}"),
        };
        let body = self.core_body(&body, sp)?;
        self.inst_call(Src::Core, body, &ci.args, Vec::new(), t, sp)
    }

    /// `List(n, f)`.
    pub fn list_of_call(&mut self, ci: &CallInfo, t: TypeId, sp: Span) -> R<ExprId> {
        let body = self.core_body("hof_List", sp)?;
        let sig = self.fn_sig_of_expr(ci.args[1].expr, sp)?;
        self.inst_call(Src::Core, body, &ci.args, vec![sig.ret], t, sp)
    }

    /// `unwrap(<a>, ..., <f>)` and `unwrap(<a>, <f>, else: <v>)`: the body for that many
    /// optionals; the lambda is always the last argument but the `else:`.
    pub fn unwrap_call(&mut self, ci: &CallInfo, t: TypeId, sp: Span) -> R<ExprId> {
        let ast = &self.cfile().parsed.ast;
        let labels: Vec<bool> = match &ast[self.cur_call_node(sp)?].kind {
            bench_syntax::ast::ExprKind::Call { args, .. } => {
                args.iter().map(|a| a.label.as_deref() == Some("else")).collect()
            }
            _ => return Err(self.internal(sp, "an unwrap that is no call")),
        };
        let mut main: Vec<CallArg> = Vec::new();
        let mut otherwise: Option<CallArg> = None;
        for (a, is_else) in ci.args.iter().zip(&labels) {
            if *is_else {
                otherwise = Some(a.clone());
            } else {
                main.push(a.clone());
            }
        }
        let n = main.len() - 1;
        let Some(lam) = main.last() else {
            return Err(self.internal(sp, "an unwrap with no function"));
        };
        let sig = self.fn_sig_of_expr(lam.expr, sp)?;
        let mut targs = sig.params.clone();
        targs.push(sig.ret);
        let mut args = main;
        let body = if let Some(o) = otherwise {
            args.push(o);
            self.core_body(&format!("hof_unwrapElse{n}"), sp)?
        } else {
            self.core_body(&format!("hof_unwrap{n}"), sp)?
        };
        self.inst_call(Src::Core, body, &args, targs, t, sp)
    }

    pub fn fn_sig_of_expr(&mut self, x: AExpr, sp: Span) -> R<super::shape::FnSig> {
        let ty = self.info(x)?.ty;
        // A callee a test opened (`p.f(x)`) keeps its declared optional type in the checker's table.
        let ty = self.lw.checked(self.src).types.optional_inner(ty).unwrap_or(ty);
        self.fn_sig_of(ty, sp)
    }

    /// The call node being lowered, for the label of each argument (`else:`).
    fn cur_call_node(&self, sp: Span) -> R<AExpr> {
        self.call_node.ok_or_else(|| self.internal(sp, "a call with no node"))
    }

    /// A call of a function value: a parameter, a `let` or a lambda written in place.
    pub fn value_call(&mut self, ci: &CallInfo, t: TypeId, sp: Span) -> R<ExprId> {
        let Some(callee) = self.callee else {
            return Err(self.internal(sp, "a call on a value with no callee"));
        };
        if ci.ufcs {
            return Err(self.unsupported(sp, "a function value called as a method"));
        }
        let fv = self.fnval_of(callee)?;
        let sig = self.fn_sig_of_expr(callee, sp)?;
        let items: Vec<(AExpr, TypeId)> = ci.args.iter().map(|a| a.expr).zip(sig.params.iter().copied()).collect();
        let args = self.in_order(&items, |fx, (x, w)| fx.expr_as(x, w))?;
        let _ = t;
        self.call_fnval(&fv, &sig, args, sp)
    }
}

#[allow(dead_code)]
fn _unused(_: LowerError) {}
