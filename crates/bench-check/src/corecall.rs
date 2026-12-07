//! A call of a core function: the overload is chosen by the first argument's type
//! (`[decide.core-builtins]`).

use crate::call::Receiver;
use crate::checked::*;
use crate::codes;
use crate::core_table::{is_changing, is_passthrough, is_variadic};
use crate::cx::Cx;
use crate::expr::Out;
use crate::infer::Subst;
use crate::sigcall::{ArgIn, SigOpts};
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

impl Cx<'_> {
    /// The receiver type a core function is chosen for: as written, else (a narrowable
    /// optional) opened. `true` when it was opened.
    pub(crate) fn pick_receiver(&mut self, cands: &[DeclRef], recv_tys: &[(TyId, bool)]) -> (TyId, bool) {
        for (t, opened) in recv_tys {
            for &d in cands {
                if self.core_first_fits(d, *t) {
                    return (*t, *opened);
                }
            }
        }
        recv_tys.last().copied().unwrap_or((ERROR, false))
    }

    pub(crate) fn core_first_fits(&mut self, d: DeclRef, t: TyId) -> bool {
        let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
            return false;
        };
        let Some(p0) = sig.params.first() else { return false };
        let mut s = Subst::new(&sig.type_params);
        self.unify(p0.ty, t, &mut s)
    }

    /// A call of a core function: the overload is chosen by the first argument's type
    /// (`[decide.core-builtins]`).
    pub(crate) fn call_core(
        &mut self,
        callee: ExprId,
        cands: &[DeclRef],
        name: &str,
        recv: Option<Receiver>,
        args: &[Arg],
        span: Span,
    ) -> Out {
        let n = args.len() + usize::from(recv.is_some());
        let variadic = is_variadic(name);
        let mut fits: Vec<DeclRef> = Vec::new();
        for &d in cands {
            if let Some(DeclInfo::Fn(sig)) = self.sema.info(d) {
                let required = crate::sigcall::required_args(sig);
                if n >= required && (n <= sig.params.len() || variadic) {
                    fits.push(d);
                }
            }
        }
        let cspan = self.span(callee);
        if fits.is_empty() {
            self.loose_args(args);
            if let Some(r) = &recv {
                let _ = r;
            }
            self.err(cspan, codes::ARITY, format!("No `{name}` takes {n} argument(s)."), "");
            return Out::plain(ERROR);
        }
        let mut pre: Vec<Option<TyId>> = vec![None; args.len()];
        let chosen = if fits.len() == 1 && recv.is_none() {
            fits[0]
        } else {
            // The first argument that is not waiting for a place picks the overload.
            let (sel_ty, sel_idx): (TyId, Option<usize>) = match &recv {
                Some(r) => (r.ty, None),
                None => {
                    let j = (0..args.len())
                        .find(|&j| !self.is_waiting(args[j].value) && !self.is_lambda(args[j].value))
                        .unwrap_or(0);
                    // Literals only: a float literal among them makes the call `f64`.
                    let place = (self.is_literal_tree(args[j].value)
                        && args.iter().any(|a| self.contains_float_literal(a.value)))
                    .then_some(F64);
                    let t = self.expr(args[j].value, place);
                    pre[j] = Some(t);
                    (t, Some(j))
                }
            };
            // An argument already refused picks no overload: the first would give its own type.
            if sel_ty == ERROR {
                for (j, a) in args.iter().enumerate() {
                    if pre[j].is_none() {
                        self.expr(a.value, None);
                    }
                }
                return Out::plain(ERROR);
            }
            let pos = sel_idx.map_or(0, |j| j + usize::from(recv.is_some()));
            let mut found = None;
            for &d in &fits {
                let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
                    continue;
                };
                let Some(p) = sig.params.get(pos) else { continue };
                let mut s = Subst::new(&sig.type_params);
                let ok = self.unify(p.ty, sel_ty, &mut s)
                    || self.sema.types.optional_inner(sel_ty).is_some_and(|i| {
                        sel_idx.is_some_and(|j| self.narrowable(args[j].value)) && self.unify(p.ty, i, &mut s)
                    });
                if ok {
                    found = Some(d);
                    break;
                }
            }
            // A bare integer literal where only float overloads exist is a float (`sqrt(2)`).
            if found.is_none()
                && let Some(j) = sel_idx
                && recv.is_none()
                && sel_ty == INT
                && self.is_literal_tree(args[j].value)
            {
                let t = self.expr(args[j].value, Some(F64));
                pre[j] = Some(t);
                for &d in &fits {
                    let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
                        continue;
                    };
                    let Some(p) = sig.params.get(pos) else { continue };
                    let mut s = Subst::new(&sig.type_params);
                    if self.unify(p.ty, t, &mut s) {
                        found = Some(d);
                        break;
                    }
                }
            }
            match found {
                Some(d) => d,
                None => {
                    for (j, a) in args.iter().enumerate() {
                        if pre[j].is_none() {
                            self.expr(a.value, None);
                        }
                    }
                    let shown = self.show(sel_ty);
                    let mut firsts: Vec<String> = Vec::new();
                    for &d in &fits {
                        if let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned()
                            && let Some(p) = sig.params.get(pos)
                        {
                            let s = self.show(p.ty);
                            if !firsts.contains(&s) {
                                firsts.push(s);
                            }
                        }
                    }
                    let tip = format!("`{name}` works on {}.", firsts.join(", "));
                    self.err(
                        cspan,
                        codes::NO_FUNCTION,
                        format!("No `{name}` takes `{shown}` here."),
                        &tip,
                    );
                    return Out::plain(ERROR);
                }
            }
        };
        let Some(DeclInfo::Fn(sig)) = self.sema.info(chosen).cloned() else {
            return Out::plain(ERROR);
        };
        let fty = self.fn_type(&sig);
        self.record(
            callee,
            fty,
            if recv.is_some() {
                Res::Callee
            } else {
                Res::CoreFn(chosen)
            },
        );
        let mut ins = Vec::new();
        if let Some(r) = &recv {
            ins.push(ArgIn {
                expr: r.expr,
                span: self.span(r.expr),
                inout: sig.params.first().is_some_and(|p| p.inout),
                label: None,
            });
            if is_changing(name) {
                let sp = self.span(r.expr);
                if r.short {
                    self.err(
                        sp,
                        codes::NOT_ASSIGNABLE,
                        format!("`{name}` changes its receiver, and in a `?.` chain the change would be lost."),
                        "Open the optional first: test `if <o> != none { ... }` (or return early on `<o> == none`), then change it inside.",
                    );
                } else {
                    self.require_place(r.expr, sp, &format!("`{name}` changes the list, map or set in place"));
                }
                let is_map_read = matches!(self.ast()[r.expr].kind, ExprKind::Index { default: None, .. })
                    && matches!(self.info(r.expr).map(|i| &i.res), Some(Res::Index(IndexKind::Map)));
                if is_map_read {
                    self.err(
                        sp,
                        codes::MAP_COMPOUND,
                        format!("A map read is optional, so `{name}` cannot change it in place."),
                        &format!("Name a default: `<m>[<k>, default: <v>].{name}(...)`."),
                    );
                }
            }
        }
        ins.extend(Self::arg_ins(args));
        let opts = SigOpts {
            name,
            passthrough: is_passthrough(name),
            variadic,
            core: true,
            receiver: recv.as_ref().map(|r| r.ty),
            pre,
        };
        let r = self.check_sig_call(&sig, &ins, &opts, span);
        self.finish_call(CallTarget::Core(chosen), r, recv.as_ref(), span)
    }
}
