//! Checking the arguments of a call against a signature, with generic inference in two phases
//! (`[call.args]`, `[gen.inference]`, `[decide.inference]`, `[decide.failing-lambdas]`), and
//! lambdas (`[fn.lambda]`).

/// The tip for a lambda parameter whose type nothing settles: the `let`'s own form, and the
/// surface shader's when the `view` package, which has `surface`, is loaded.
fn needs_type_tip(src: &crate::source::Sources) -> String {
    let mut tip = "In a local `let`, write the lambda's types: `let <f> = (<a>: <T>) -> <R> => <expr>`.".to_string();
    if crate::modui::kit_decl(src, "surface").is_some() {
        tip.push_str(
            " For a surface's shader, write the type on the `let`: `let <f>: gpu (vec2f) -> vec4f = (<a>) => <expr>`.",
        );
    }
    tip
}

use crate::checked::*;
use crate::codes;
use crate::cx::{Cx, FnCtx};
use crate::expr::Out;
use crate::infer::Subst;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// One argument as a call gives it, the receiver of a call on a value first.
pub(crate) struct ArgIn {
    pub expr: ExprId,
    pub span: Span,
    pub inout: bool,
    pub label: Option<String>,
}

pub(crate) struct SigOpts<'n> {
    pub name: &'n str,
    pub passthrough: bool,
    pub variadic: bool,
    /// The callee is a core function, which lowers a `Bytes` as a `[u8]`; a function of your
    /// own takes the exact type (`[decide.bytes-lists]`).
    pub core: bool,
    /// The first argument is a receiver already checked, with this type.
    pub receiver: Option<TyId>,
    /// Types of arguments already checked (overload selection), by position in `args`.
    pub pre: Vec<Option<TyId>>,
}

/// What inference has settled so far, kept apart so a lambda can be tried twice.
#[derive(Clone)]
struct LambdaState {
    s: Subst,
    done: Vec<bool>,
    tys: Vec<TyId>,
    fails: Fails,
}

pub(crate) struct SigResult {
    pub ret: TyId,
    pub fails: Fails,
    pub args: Vec<CallArg>,
    pub type_args: Vec<TyId>,
}

/// How many arguments a call must give: up to the last parameter with no default (a default
/// before a required parameter cannot be left off, since arguments are by position).
pub(crate) fn required_args(sig: &FnSig) -> usize {
    sig.params.iter().rposition(|p| !p.has_default).map_or(0, |i| i + 1)
}

impl Cx<'_> {
    /// `sig` with a fresh type parameter for each of its own.
    fn fresh_sig(&mut self, sig: &FnSig) -> FnSig {
        let mut s = Subst::new(&sig.type_params);
        let mut fresh = Vec::new();
        for &p in &sig.type_params {
            let name = self.show(p);
            let f = self.sema.types.fresh_param(&name);
            s.set(p, f);
            fresh.push(f);
        }
        let mut nested = false;
        let params = sig
            .params
            .iter()
            .map(|p| ParamSig {
                ty: self.apply(&s, p.ty, &mut nested),
                ..p.clone()
            })
            .collect();
        let ret = self.apply(&s, sig.ret, &mut nested);
        FnSig {
            type_params: fresh,
            params,
            ret,
            fails: sig.fails,
        }
    }

    pub(crate) fn is_lambda(&self, e: ExprId) -> bool {
        matches!(self.ast()[e].kind, ExprKind::Lambda { .. })
    }

    /// Checks `args` against `sig`. Reports a wrong count, labels, `&` marks and mismatches;
    /// gives the result type with the type parameters replaced.
    pub(crate) fn check_sig_call(&mut self, sig: &FnSig, args: &[ArgIn], opts: &SigOpts, span: Span) -> SigResult {
        // A generic function calling itself: its type parameters are also the enclosing ones,
        // which are concrete here, so this call infers its own copies.
        let renamed;
        let sig = if sig.type_params.iter().any(|p| self.tparams.iter().any(|(_, q)| q == p)) {
            renamed = self.fresh_sig(sig);
            &renamed
        } else {
            sig
        };
        let n = args.len();
        let required = required_args(sig);
        let too_few = n < required;
        let too_many = n > sig.params.len() && !opts.variadic;
        let arity_bad = too_few || too_many;
        if arity_bad {
            let want = if required == sig.params.len() {
                format!("{required}")
            } else {
                format!("{required} to {}", sig.params.len())
            };
            self.err(
                span,
                codes::ARITY,
                format!("`{}` takes {want} argument(s), found {n}.", opts.name),
                "",
            );
        }
        for (k, a) in args.iter().enumerate().skip(usize::from(opts.receiver.is_some())) {
            if let Some(l) = &a.label {
                // `<b>.copy(from: <src>, at: <i>)`: the one core function whose labels are written
                // (`[decide.bytes-accessors]`); a label must be its parameter's name.
                if opts.name == "copy" && sig.params.get(k).is_some_and(|p| p.name == *l) {
                    continue;
                }
                self.err(
                    a.span,
                    codes::LABEL,
                    format!(
                        "`{}` takes its arguments by position; the label `{l}:` is refused.",
                        opts.name
                    ),
                    "Remove the label.",
                );
            }
        }
        let ptys: Vec<TyId> = (0..n)
            .map(|i| sig.params.get(i).or_else(|| sig.params.last()).map_or(ERROR, |p| p.ty))
            .collect();
        let mut s = Subst::new(&sig.type_params);
        let mut done = vec![false; n];
        let mut tys = vec![ERROR; n];
        let start = usize::from(opts.receiver.is_some());
        if let Some(rt) = opts.receiver {
            if arity_bad && n == 0 {
                // nothing to match
            } else if !ptys.is_empty() {
                let re = args[0].expr;
                self.unify_arg(re, ptys[0], rt, &mut s);
                done[0] = true;
                tys[0] = rt;
            }
        }
        for (k, t) in opts.pre.iter().enumerate() {
            let i = k + start;
            if let Some(t) = t
                && i < n
            {
                self.unify_arg(args[i].expr, ptys[i], *t, &mut s);
                done[i] = true;
                tys[i] = *t;
            }
        }
        if arity_bad && n > sig.params.len() + 8 {
            // A runaway argument list: type each for its own diagnostics only.
        }
        let mut lambda_fails = Fails::No;
        // Phase 1: arguments that are neither lambdas nor waiting for a place.
        for i in 0..n {
            if done[i] || self.is_lambda(args[i].expr) {
                continue;
            }
            let generic = self.sema.types.has_param(ptys[i]);
            if generic && self.is_waiting(args[i].expr) {
                continue;
            }
            let exp = self.apply_quiet(&s, ptys[i]);
            let t = self.expr(args[i].expr, Some(exp));
            // A named function that fails goes where a failing lambda does
            // (`[decide.failing-function-values]`).
            let (unify_ty, f) = if matches!(self.kind(ptys[i]), TyKind::Func { .. }) {
                self.strip_fails(t, opts.passthrough)
            } else {
                (t, Fails::No)
            };
            self.merge_fails(&mut lambda_fails, f, args[i].span);
            self.unify_arg(args[i].expr, ptys[i], unify_ty, &mut s);
            done[i] = true;
            tys[i] = t;
        }
        // Phase 2: lambdas, whose parameter types the others have settled.
        for i in 0..n {
            if done[i] || !self.is_lambda(args[i].expr) {
                continue;
            }
            let mut st = LambdaState {
                s: s.clone(),
                done: done.clone(),
                tys: tys.clone(),
                fails: lambda_fails,
            };
            if self.literal_may_be_float(&s, args, &ptys, &done, i) {
                // `[decide.reduce-literal]`: the literal waits for the lambda. Try the integer
                // it defaults to; if the lambda is refused, try a float, and keep the float only
                // if that is clean (else the integer's findings are the ones to show). Only a
                // retry spends the budget: a clean first try (the usual one) costs nothing.
                let snap = self.snapshot();
                let mut first = st.clone();
                self.lambda_step(&mut first, args, &ptys, i, opts.passthrough, false);
                if self.sema.diags.len() > snap.diags && self.spec_budget > 0 {
                    self.spec_budget -= 1;
                    self.restore(&snap);
                    let mut second = st.clone();
                    self.lambda_step(&mut second, args, &ptys, i, opts.passthrough, true);
                    if self.sema.diags.len() > snap.diags {
                        self.restore(&snap);
                        self.lambda_step(&mut st, args, &ptys, i, opts.passthrough, false);
                    } else {
                        st = second;
                    }
                } else {
                    st = first;
                }
            } else {
                self.lambda_step(&mut st, args, &ptys, i, opts.passthrough, false);
            }
            s = st.s;
            done = st.done;
            tys = st.tys;
            lambda_fails = st.fails;
        }
        // Phase 3: what waited for a place. A float literal among literals makes them `f64`,
        // so those go first.
        let mut order: Vec<usize> = (0..n).filter(|&i| self.contains_float_literal(args[i].expr)).collect();
        order.extend((0..n).filter(|&i| !self.contains_float_literal(args[i].expr)));
        for i in order {
            if done[i] {
                continue;
            }
            let exp = self.apply_quiet(&s, ptys[i]);
            let t = self.expr(args[i].expr, Some(exp));
            self.unify_arg(args[i].expr, ptys[i], t, &mut s);
            done[i] = true;
            tys[i] = t;
        }
        // The `&` marks.
        for (i, a) in args.iter().enumerate() {
            let Some(p) = sig
                .params
                .get(i)
                .or(if opts.variadic { sig.params.last() } else { None })
            else {
                continue;
            };
            if i == 0 && opts.receiver.is_some() {
                continue;
            }
            if p.inout && !a.inout {
                let at = wb_base::Span::new(a.span.start, a.span.start);
                self.err_edits(
                    a.span,
                    codes::INOUT_MARK,
                    format!("`{}` changes this argument: pass it as `&<name>`.", p.name),
                    "Mark an `inout` argument with `&` at the call.",
                    vec![wb_base::Edit {
                        range: at,
                        text: "&".to_string(),
                    }],
                    wb_base::Applicability::Safe,
                );
            } else if !p.inout && a.inout {
                let amp = wb_base::Span::new(a.span.start, self.span(a.expr).start);
                // `&m[k, default: v]` inserts the key; without the `&` it would not.
                let how = if crate::advice::through_default_entry(self.ast(), a.expr) {
                    wb_base::Applicability::Suggested
                } else {
                    wb_base::Applicability::Safe
                };
                self.err_edits(
                    a.span,
                    codes::INOUT_MARK,
                    format!("`{}` takes `{}` by value; remove the `&`.", opts.name, p.name),
                    "Remove the `&`.",
                    vec![wb_base::Edit {
                        range: amp,
                        text: String::new(),
                    }],
                    how,
                );
            } else if p.inout && a.inout {
                self.inout_place(a);
                // The callee may store any value of the parameter's type, so the variable must
                // have exactly that type (a narrowable optional may stand for its plain type).
                let want = self.apply_quiet(&s, ptys[i]);
                let got = tys[i];
                let plain_of_optional = self.sema.types.optional_inner(got) == Some(want);
                if got != ERROR
                    && want != ERROR
                    && !self.has_free_param(want)
                    && !plain_of_optional
                    && !self.same_shape(got, want, opts.core)
                {
                    let span = self.span(a.expr);
                    self.mismatch(span, want, got);
                } else if !opts.core && got != ERROR && want != ERROR && self.max_differs(got, want) {
                    // The callee stores under the parameter's type, so it would run past a smaller
                    // `max`, or trap on one the variable does not have (`[decide.capacity]`).
                    let span = self.span(a.expr);
                    let (g, w) = (self.show(got), self.show(want));
                    self.err(
                        span,
                        codes::MISMATCH,
                        format!(
                            "`{}` changes a `{w}`, and this is a `{g}`: an `inout` argument has the parameter's `max`.",
                            p.name
                        ),
                        &format!("Give both the same `max`: declare the parameter `inout {g}`, or the variable `{w}`."),
                    );
                }
            }
        }
        // Types the arguments did not settle.
        let mut cannot = false;
        s.settle_entries();
        if let Some(p) = s.first_unbound()
            && !arity_bad
            && !s.mismatched
            && tys.iter().all(|t| *t != ERROR)
        {
            let name = self.show(p);
            self.err(
                span,
                codes::CANNOT_INFER,
                format!("`{}` cannot tell what `{name}` is from its arguments.", opts.name),
                "Give the arguments types a place can fix, for example `let <x>: <T> = ...`.",
            );
            cannot = true;
        }
        let mut nested = false;
        let ret = self.apply(&s, sig.ret, &mut nested);
        let ret = if nested {
            let shown = self.show(sig.ret);
            self.err(
                span,
                codes::NESTED_OPTIONAL,
                format!("This call would give an optional of an optional (`{shown}` with its types filled in)."),
                "Items that are themselves optional cannot be found or read this way; use a non-optional item type.",
            );
            ERROR
        } else if cannot || self.has_free_param(ret) {
            ERROR
        } else {
            ret
        };
        let fails = if opts.passthrough { lambda_fails } else { sig.fails };
        if fails != Fails::No && self.ctx == crate::cx::Ctx::Const {
            self.err(
                span,
                codes::CONST_RULE,
                format!(
                    "`{}` can fail, and a constant or default may not call a failing function.",
                    opts.name
                ),
                "",
            );
        }
        SigResult {
            ret,
            fails,
            args: args
                .iter()
                .map(|a| CallArg {
                    expr: a.expr,
                    inout: a.inout,
                })
                .collect(),
            type_args: s.args(),
        }
    }

    /// The same type, not counting a list's `max` (a push past it traps, it does not mistype);
    /// with `bytes`, a `Bytes` is also a `[u8]` (`==` compares them and the changing list
    /// functions take a `Bytes`, `[decide.bytes-lists]`).
    pub(crate) fn same_shape(&self, a: TyId, b: TyId, bytes: bool) -> bool {
        if a == b {
            return true;
        }
        let ty = &self.sema.types;
        match (ty.kind(a), ty.kind(b)) {
            (TyKind::List { elem: x, .. }, TyKind::List { elem: y, .. }) => self.same_shape(*x, *y, bytes),
            (TyKind::List { elem, .. }, TyKind::Bytes) | (TyKind::Bytes, TyKind::List { elem, .. }) => {
                bytes && *elem == U8
            }
            (TyKind::Optional(x), TyKind::Optional(y)) | (TyKind::Set(x), TyKind::Set(y)) => {
                self.same_shape(*x, *y, bytes)
            }
            (TyKind::Map(k1, v1, _), TyKind::Map(k2, v2, _)) => {
                self.same_shape(*k1, *k2, bytes) && self.same_shape(*v1, *v2, bytes)
            }
            (TyKind::Tuple(xs), TyKind::Tuple(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.same_shape(*x, *y, bytes))
            }
            _ => false,
        }
    }

    /// Whether two types of one shape name different `max`es, at any depth.
    fn max_differs(&self, a: TyId, b: TyId) -> bool {
        let ty = &self.sema.types;
        match (ty.kind(a), ty.kind(b)) {
            (TyKind::List { elem: x, max: m }, TyKind::List { elem: y, max: n }) => m != n || self.max_differs(*x, *y),
            (TyKind::Map(k1, v1, m), TyKind::Map(k2, v2, n)) => {
                m != n || self.max_differs(*k1, *k2) || self.max_differs(*v1, *v2)
            }
            (TyKind::Optional(x), TyKind::Optional(y)) | (TyKind::Set(x), TyKind::Set(y)) => self.max_differs(*x, *y),
            (TyKind::Tuple(xs), TyKind::Tuple(ys)) => xs.iter().zip(ys).any(|(x, y)| self.max_differs(*x, *y)),
            _ => false,
        }
    }

    /// What `&<place>` may name: a `var`, an `inout` parameter, or a field, element or map entry
    /// of one; a map read needs its default (`[decide.inout-places]`).
    fn inout_place(&mut self, a: &ArgIn) {
        let is_map_read = matches!(self.ast()[a.expr].kind, ExprKind::Index { default: None, .. })
            && matches!(self.info(a.expr).map(|i| &i.res), Some(Res::Index(IndexKind::Map)));
        if is_map_read {
            self.err(
                a.span,
                codes::INOUT_MARK,
                "`&<m>[<k>]` is refused: a map read may be `none`.".to_string(),
                "Name a default: `&<m>[<k>, default: <v>]`.",
            );
            return;
        }
        let sp = self.span(a.expr);
        self.require_place(a.expr, sp, "passing it `inout`");
    }

    /// Merges one failing function value's failure type into the call's; the functions of one
    /// call must fail with one type (`[decide.failing-lambdas]`).
    fn merge_fails(&mut self, into: &mut Fails, f: Fails, span: Span) {
        if f == Fails::No {
            return;
        }
        if *into == Fails::No {
            *into = f;
        } else if *into != f {
            self.err(
                span,
                codes::FAILURE_TYPE,
                "The lambdas in one call must fail with one type.".to_string(),
                "",
            );
        }
    }

    /// Checks the lambda argument `i`: settles what it waits for, checks its body against the
    /// parameter types known now, and matches its type. With `float_literal` an integer literal
    /// that waits for a bare type parameter is settled as `f64`, not the default `int`.
    fn lambda_step(
        &mut self,
        st: &mut LambdaState,
        args: &[ArgIn],
        ptys: &[TyId],
        i: usize,
        passthrough: bool,
        float_literal: bool,
    ) {
        self.settle_waiting_for(&mut st.s, args, ptys, &mut st.done, &mut st.tys, i, float_literal);
        let exp = self.apply_quiet(&st.s, ptys[i]);
        let lt = self.lambda_arg(args[i].expr, exp, passthrough);
        st.done[i] = true;
        st.tys[i] = lt;
        let (unify_ty, f) = self.strip_fails(lt, passthrough);
        self.merge_fails(&mut st.fails, f, args[i].span);
        self.unify_arg(args[i].expr, ptys[i], unify_ty, &mut st.s);
    }

    /// Whether lambda `at` still waits for a type parameter that only an integer literal argument
    /// would settle, which could as well be a float.
    fn literal_may_be_float(&mut self, s: &Subst, args: &[ArgIn], ptys: &[TyId], done: &[bool], at: usize) -> bool {
        let TyKind::Func { params, .. } = self.kind(ptys[at]).clone() else {
            return false;
        };
        if params.iter().all(|pt| self.ground(s, *pt).is_some()) {
            return false;
        }
        (0..args.len()).any(|j| {
            !done[j]
                && j != at
                && self.is_literal_tree(args[j].expr)
                && !self.contains_float_literal(args[j].expr)
                && matches!(self.kind(ptys[j]), TyKind::Param(_))
        })
    }

    /// `p` with what is bound so far substituted (an expectation, so it may still hold
    /// parameters).
    fn apply_quiet(&mut self, s: &Subst, p: TyId) -> TyId {
        let mut nested = false;
        let t = self.apply(s, p, &mut nested);
        if nested { ERROR } else { t }
    }

    /// Matches an argument's type with its parameter's, reporting a mismatch. A narrowable
    /// optional may be used as its plain type.
    fn unify_arg(&mut self, arg: ExprId, p: TyId, t: TyId, s: &mut Subst) -> bool {
        let place = self.apply_quiet(s, p);
        if self.sema.types.is_gpu_func(place) && matches!(self.kind(t), TyKind::Func { gpu: false, .. }) {
            self.note_gpu_site(arg);
        }
        let inner = self.sema.types.optional_inner(place).unwrap_or(place);
        let path_place = matches!(self.kind(inner), TyKind::Path(_));
        // A generic `Path<T>`: the path is read first, and `T` is what it reads as.
        if path_place && self.sema.types.has_param(place) {
            // A path already in hand (a parameter or local typed `Path<T>`) is passed on as it is
            // (`[path.each]`, `[path.value]`).
            let have = if matches!(self.kind(t), TyKind::Path(_)) {
                Some(t)
            } else {
                self.generic_path(arg)
            };
            let Some(have) = have else {
                s.mismatched = true;
                return false;
            };
            if self.unify(p, have, s) {
                return true;
            }
            s.mismatched = true;
            let want = self.apply_quiet(s, p);
            let span = self.span(arg);
            let (w, f) = (self.show(want), self.show(have));
            self.err(
                span,
                codes::MISMATCH,
                format!("Expected something that fits `{w}`, found `{f}`."),
                "",
            );
            return false;
        }
        if (self.sema.types.range_of(inner).is_some() || path_place) && !self.sema.types.has_param(place) {
            if self.coerce(arg, t, place) {
                return true;
            }
            s.mismatched = true;
            return false;
        }
        if self.unify(p, t, s) {
            return true;
        }
        if let Some(inner) = self.sema.types.optional_inner(t)
            && self.narrowable(arg)
            && self.unify(p, inner, s)
        {
            self.note_narrow(arg);
            return true;
        }
        s.mismatched = true;
        let want = self.apply_quiet(s, p);
        let span = self.span(arg);
        if self.sema.types.has_param(want) {
            let (w, f) = (self.show(want), self.show(t));
            self.err(
                span,
                codes::MISMATCH,
                format!("Expected something that fits `{w}`, found `{f}`."),
                "",
            );
        } else {
            self.mismatch(span, want, t);
        }
        false
    }

    /// Checks the waiting arguments (literals, `[]`, `none`) whose parameter types the lambda at
    /// `at` needs settled, with their defaults.
    #[allow(clippy::too_many_arguments)]
    fn settle_waiting_for(
        &mut self,
        s: &mut Subst,
        args: &[ArgIn],
        ptys: &[TyId],
        done: &mut [bool],
        tys: &mut [TyId],
        at: usize,
        float_literal: bool,
    ) {
        let TyKind::Func { params, .. } = self.kind(ptys[at]).clone() else {
            return;
        };
        for pt in params {
            if self.ground(s, pt).is_some() {
                continue;
            }
            for j in 0..args.len() {
                if done[j] || j == at || !self.is_waiting(args[j].expr) {
                    continue;
                }
                let as_float = float_literal
                    && self.is_literal_tree(args[j].expr)
                    && matches!(self.kind(ptys[j]), TyKind::Param(_));
                let exp = if as_float { F64 } else { self.apply_quiet(s, ptys[j]) };
                let t = self.expr(args[j].expr, Some(exp));
                self.unify_arg(args[j].expr, ptys[j], t, s);
                done[j] = true;
                tys[j] = t;
            }
        }
    }

    /// A lambda's function type without its failure (so a lambda that fails matches a
    /// parameter that does not, for the core's pass-through functions), and what it failed with.
    fn strip_fails(&mut self, t: TyId, passthrough: bool) -> (TyId, Fails) {
        if !passthrough {
            return (t, Fails::No);
        }
        match self.kind(t).clone() {
            TyKind::Func {
                params,
                ret,
                fails,
                gpu,
            } if fails != Fails::No => (self.sema.types.func_gpu(params, ret, Fails::No, gpu), fails),
            _ => (t, Fails::No),
        }
    }

    pub(crate) fn lambda_arg(&mut self, e: ExprId, exp: TyId, passthrough: bool) -> TyId {
        let ast = self.ast();
        let ExprKind::Lambda { params, ret, body } = &ast[e].kind else {
            return self.expr(e, Some(exp));
        };
        let span = ast[e].span;
        let out = self.lambda_expr(e, params, *ret, *body, span, Some(exp), passthrough);
        self.sema.set_expr(
            self.file,
            e,
            ExprInfo {
                ty: out.ty,
                res: out.res,
                short: false,
            },
        );
        out.ty
    }

    /// `(<a>, <b>) => <expr>` or a block. Parameter types come from the declared types or the
    /// place's function type; the return type from the place or the body.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lambda_expr(
        &mut self,
        _e: ExprId,
        params: &[LambdaParam],
        ret: Option<TypeId>,
        body: Body,
        span: Span,
        exp: Option<TyId>,
        passthrough: bool,
    ) -> Out {
        let expected = exp.and_then(|t| match self.kind(t).clone() {
            TyKind::Func { params, ret, fails, .. } => Some((params, ret, fails)),
            _ => None,
        });
        if let Some((ps, _, _)) = &expected
            && ps.len() != params.len()
        {
            self.err(
                span,
                codes::ARITY,
                format!(
                    "This lambda takes {} parameter(s), but its place expects {}.",
                    params.len(),
                    ps.len()
                ),
                "",
            );
        }
        let mut ptys = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let want = expected.as_ref().and_then(|(ps, _, _)| ps.get(i).copied());
            let declared = p.param_type.map(|t| self.resolve_type(t));
            let ty = match (declared, want) {
                (Some(d), Some(w)) if !self.has_free_param(w) && d != w && d != ERROR => {
                    self.mismatch(p.span, w, d);
                    d
                }
                (Some(d), _) => d,
                (None, Some(w)) if !self.has_free_param(w) => w,
                (None, Some(_)) => {
                    self.err(
                        p.span,
                        codes::CANNOT_INFER,
                        format!("The type of `{}` is not settled by the other arguments.", p.name),
                        "Write the lambda's types: `(<a>: <T>) => ...`.",
                    );
                    ERROR
                }
                (None, None) => {
                    self.err(
                        p.span,
                        codes::NEEDS_TYPE,
                        format!("The type of `{}` is unknown here.", p.name),
                        &needs_type_tip(self.src),
                    );
                    ERROR
                }
            };
            ptys.push(ty);
        }
        let declared_ret = ret.map(|t| self.resolve_type_ret(t));
        let want_ret = expected.as_ref().map(|(_, r, _)| *r);
        let ret_known = declared_ret.or(want_ret.filter(|r| !self.has_free_param(*r)));
        // A lambda whose expected return still holds an inferred type parameter is checked against
        // the return's shape: a `none` branch may stand where the return is optional, while the
        // body's results settle the type itself (`[typed.declaring-field]`).
        let giving = if declared_ret.is_none() {
            want_ret.filter(|r| self.has_free_param(*r))
        } else {
            None
        };
        let (fails, infer) = match &expected {
            Some((_, _, f)) if *f != Fails::No => (*f, false),
            Some(_) => (Fails::No, passthrough),
            None => (Fails::No, true),
        };
        let was_program_lambda = self.sema.program_lambda;
        if self.ctx == crate::cx::Ctx::Const && matches!(crate::sema::decl_of(self.src, self.decl), Decl::Const { .. })
        {
            self.sema.program_lambda = true;
        }
        self.fns.push(FnCtx {
            ret: ret_known,
            giving,
            fails,
            infer_fails: infer,
            captures: Vec::new(),
            loop_depth: 0,
        });
        self.push_frame();
        let mut locals = Vec::new();
        for (p, ty) in params.iter().zip(&ptys) {
            locals.push(self.declare(&p.name, *ty, LocalKind::LambdaParam, false, p.span));
        }
        // A result `Path<T>` with `T` still open: the body is a key path, and `T` is what it reads as
        // (`[path.target]`, as a generic `Path<T>` argument is read in `unify_arg`).
        let open_path = declared_ret.is_none()
            && expected
                .as_ref()
                .is_some_and(|(_, r, _)| matches!(self.kind(*r), TyKind::Path(_)) && self.has_free_param(*r));
        let body_ret = match body {
            Body::Expr(x) => match ret_known {
                Some(r) => {
                    self.expr_as(x, r);
                    r
                }
                None if open_path => {
                    self.expr(x, None);
                    self.generic_path(x).unwrap_or(ERROR)
                }
                None => self.expr(x, None),
            },
            Body::Block(b) => {
                self.block_stmts(b);
                self.cur_fn().ret.unwrap_or(UNIT)
            }
        };
        self.pop_frame();
        self.sema.program_lambda = was_program_lambda;
        let f = self.fns.pop().unwrap_or(FnCtx {
            ret: None,
            giving: None,
            fails: Fails::No,
            infer_fails: false,
            captures: Vec::new(),
            loop_depth: 0,
        });
        if self.is_func(body_ret) {
            self.func_stored_here(span);
        }
        let ret_ty = if body_ret == NEVER && ret_known.is_none() {
            NEVER
        } else {
            body_ret
        };
        let ty = if ptys.contains(&ERROR) {
            ERROR
        } else {
            self.sema.types.func(ptys, ret_ty, f.fails)
        };
        Out::new(
            ty,
            Res::Lambda(Box::new(LambdaInfo {
                params: locals,
                ret: ret_ty,
                fails: f.fails,
                captures: f.captures,
            })),
        )
    }

    /// A return type written in a lambda: `()` is allowed there as in a function type.
    fn resolve_type_ret(&mut self, t: TypeId) -> TyId {
        if let TypeKind::Tuple(items) = &self.ast()[t].kind
            && items.is_empty()
        {
            return UNIT;
        }
        self.resolve_type(t)
    }

    /// `List(<n>, <f>)`.
    pub(crate) fn list_ctor(&mut self, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        if args.len() != 2 || args.iter().any(|a| a.label.is_some()) {
            for a in args {
                self.expr(a.value, None);
            }
            self.err(
                span,
                codes::ARITY,
                "`List(<n>, <f>)` takes a count and a function of the index.".to_string(),
                "",
            );
            return Out::plain(ERROR);
        }
        self.expr_as(args[0].value, INT);
        let want_ret = exp
            .and_then(|t| match self.kind(self.sema.types.optional_inner(t).unwrap_or(t)) {
                TyKind::List { elem, .. } => Some(*elem),
                _ => None,
            })
            .unwrap_or_else(|| self.sema.types.fresh_param("T"));
        let fexp = self.sema.types.func(vec![INT], want_ret, Fails::No);
        let lt = if self.is_lambda(args[1].value) {
            self.lambda_arg(args[1].value, fexp, true)
        } else {
            self.expr(args[1].value, Some(fexp))
        };
        let TyKind::Func { params, ret, fails, .. } = self.kind(lt).clone() else {
            if lt != ERROR {
                let shown = self.show(lt);
                self.err(
                    span,
                    codes::MISMATCH,
                    format!("`List` takes a function of the index, found `{shown}`."),
                    "",
                );
            }
            return Out::plain(ERROR);
        };
        if params != [INT] {
            let shown = self.show(lt);
            self.err(
                span,
                codes::MISMATCH,
                format!("`List` takes `(int) -> <T>`, found `{shown}`."),
                "",
            );
            return Out::plain(ERROR);
        }
        if ret == UNIT || ret == NEVER {
            self.err(
                span,
                codes::MISMATCH,
                "The function given to `List` must return a value.".to_string(),
                "",
            );
            return Out::plain(ERROR);
        }
        let ty = self.sema.types.list(ret);
        let call = CallInfo {
            target: CallTarget::ListOf,
            args: args
                .iter()
                .map(|a| CallArg {
                    expr: a.value,
                    inout: false,
                })
                .collect(),
            ufcs: false,
            type_args: vec![ret],
            fails,
        };
        Out::new(ty, Res::Call(Box::new(call)))
    }

    /// `unwrap(<a>, ..., <f>)` and `unwrap(<a>, <f>, else: <v>)` (`[absent.unwrap]`).
    pub(crate) fn unwrap_call(&mut self, args: &[Arg], span: Span) -> Out {
        let else_arg = args.iter().position(|a| a.label.as_deref() == Some("else"));
        let main: Vec<&Arg> = args
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != else_arg)
            .map(|(_, a)| a)
            .collect();
        let bad_shape = main.len() < 2
            || main.len() > 4
            || main.iter().any(|a| a.label.is_some())
            || !self.is_lambda(main[main.len() - 1].value);
        if bad_shape {
            for a in args {
                self.expr(a.value, None);
            }
            self.err(
                span,
                codes::ARITY,
                "`unwrap` takes one to three optionals and then a lambda: `unwrap(<a>, <b>, (<x>, <y>) => <expr>)`."
                    .to_string(),
                "Add `else: <value>` for a plain result.",
            );
            return Out::plain(ERROR);
        }
        let (opts, lam) = main.split_at(main.len() - 1);
        let mut inners = Vec::new();
        for a in opts {
            let t = self.expr(a.value, None);
            match self.sema.types.optional_inner(t) {
                Some(i) => inners.push(i),
                None => {
                    if t != ERROR && t != NEVER {
                        let shown = self.show(t);
                        let sp = self.span(a.value);
                        self.err(
                            sp,
                            codes::NOT_OPTIONAL,
                            format!("`unwrap` opens optionals, found `{shown}`."),
                            "",
                        );
                    }
                    inners.push(ERROR);
                }
            }
        }
        let r = self.sema.types.fresh_param("R");
        let fexp = self.sema.types.func(inners.clone(), r, Fails::No);
        let lt = self.lambda_arg(lam[0].value, fexp, true);
        let TyKind::Func { ret, fails, .. } = self.kind(lt).clone() else {
            return Out::plain(ERROR);
        };
        if inners.contains(&ERROR) || ret == ERROR {
            if let Some(i) = else_arg {
                self.expr(args[i].value, None);
            }
            return Out::plain(ERROR);
        }
        let ty = match else_arg {
            Some(i) => {
                self.expr_as(args[i].value, ret);
                ret
            }
            None => match self.sema.types.optional(ret) {
                Some(o) => o,
                None => {
                    let shown = self.show(ret);
                    self.err(
                        span,
                        codes::NESTED_OPTIONAL,
                        format!("This `unwrap` would give `{shown}?`, an optional of an optional."),
                        "Give the function a plain result, or add `else: <value>`.",
                    );
                    ERROR
                }
            },
        };
        let call = CallInfo {
            target: CallTarget::Unwrap,
            args: args
                .iter()
                .map(|a| CallArg {
                    expr: a.value,
                    inout: false,
                })
                .collect(),
            ufcs: false,
            type_args: vec![ret],
            fails,
        };
        Out::new(ty, Res::Call(Box::new(call)))
    }
}
