//! A Program's builder chain (MODULES.md "Builders", "Arguments", "Names a Program declares"):
//! `<B>().<step>(...).<step>(...)`. The whole chain is checked where its outermost call is
//! reached, so the names it declares are one scope (`[name.scope]`) and the counts of each step
//! can be held to its field's form (`[settle.required-missing]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::scope::Lookup;
use crate::sema::{decl_name, decl_of};
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

struct Step<'a> {
    call: ExprId,
    callee: ExprId,
    name: &'a str,
    args: &'a [Arg],
}

struct Chain<'a> {
    root: ExprId,
    root_callee: ExprId,
    builder: DeclRef,
    root_args: &'a [Arg],
    /// In the order the Program wrote them.
    steps: Vec<Step<'a>>,
}

/// A name a Program declared or used: its kind, spelling and where it was written.
pub(crate) type NameSite = (TyId, String, Span);

impl<'a> Cx<'a> {
    /// The chain whose outermost call is `e`, when it starts with a builder's `<B>()`.
    fn find_chain(&self, e: ExprId) -> Option<Chain<'a>> {
        let ast = self.ast();
        let mut cur = e;
        let mut steps: Vec<Step<'a>> = Vec::new();
        loop {
            let ExprKind::Call { callee, args } = &ast[cur].kind else {
                return None;
            };
            match &ast[*callee].kind {
                ExprKind::Member {
                    object,
                    name,
                    optional: false,
                } => {
                    if let Some(d) = self.qualified_builder(*object, name) {
                        steps.reverse();
                        return Some(Chain {
                            root: cur,
                            root_callee: *callee,
                            builder: d,
                            root_args: args,
                            steps,
                        });
                    }
                    steps.push(Step {
                        call: cur,
                        callee: *callee,
                        name,
                        args,
                    });
                    cur = *object;
                }
                ExprKind::Ident(name) => {
                    if self.find_local(name).is_some() {
                        return None;
                    }
                    let Lookup::One(d) = self.src.scopes[self.file.0 as usize].lookup(name) else {
                        return None;
                    };
                    if !matches!(decl_of(self.src, d), Decl::Builder { .. }) {
                        return None;
                    }
                    steps.reverse();
                    return Some(Chain {
                        root: cur,
                        root_callee: *callee,
                        builder: d,
                        root_args: args,
                        steps,
                    });
                }
                _ => return None,
            }
        }
    }

    /// A step function with a `new` parameter (`[step.new-param]`): its arguments go by position,
    /// the `new` one a bare identifier that declares a name. False when it has none.
    fn check_new_step(&mut self, d: DeclRef, step: &Step, ty: TyId) -> bool {
        let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
            return false;
        };
        if !sig.params.iter().any(|p| p.declares) {
            return false;
        }
        let rest = &sig.params[1..];
        if step.args.len() != rest.len() || step.args.iter().any(|a| a.label.is_some() || a.inout) {
            self.step_arity(step, "takes its arguments by position, as its function declares them");
            return true;
        }
        for (a, p) in step.args.iter().zip(rest) {
            if p.declares {
                self.declare_name(p.ty, None, a);
            } else {
                self.expr_as(a.value, p.ty);
            }
        }
        // The call is `<f>(<chain so far>, <args>...)`, as `[step.function]` says.
        let mut args = Vec::new();
        if let ExprKind::Member { object, .. } = &self.ast()[step.callee].kind {
            args.push(CallArg {
                expr: *object,
                inout: false,
            });
        }
        args.extend(step.args.iter().map(|a| CallArg {
            expr: a.value,
            inout: false,
        }));
        let info = CallInfo {
            target: CallTarget::Fn(d),
            args,
            ufcs: true,
            type_args: Vec::new(),
            fails: sig.fails,
        };
        self.record(step.call, ty, Res::Call(Box::new(info)));
        true
    }

    /// The function `name` whose first parameter takes the builder `ty` and that returns it
    /// (`[step.function]`, `[settle.new-params]`).
    fn step_function(&mut self, name: &str, ty: TyId) -> Option<DeclRef> {
        // A function of the builder's own package that it exports is a step, found with no `use`
        // (the kit's `Workbench` has `.rename` and `.set`).
        let own_fn = match self.kind(ty).clone() {
            TyKind::Record(b) => {
                let scope = &self.src.scopes[b.file.0 as usize];
                scope
                    .own
                    .get(name)
                    .copied()
                    .filter(|d| matches!(decl_of(self.src, *d), Decl::Fn(_)) && decl_of(self.src, *d).head().export)
            }
            _ => None,
        };
        let d = match self.src.scopes[self.file.0 as usize].lookup(name) {
            Lookup::One(d) => d,
            _ => own_fn?,
        };
        if !matches!(decl_of(self.src, d), Decl::Fn(_)) {
            return None;
        }
        crate::decls::resolve_decl(self.src, self.sema, d);
        let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
            return None;
        };
        (sig.params.first().map(|p| p.ty) == Some(ty) && sig.ret == ty).then_some(d)
    }

    /// `<package>.<Builder>` where `object` is a package's qualifier (`[pkg.clash]`).
    fn qualified_builder(&self, object: ExprId, name: &str) -> Option<DeclRef> {
        let ExprKind::Ident(q) = &self.ast()[object].kind else {
            return None;
        };
        if self.find_local(q).is_some() {
            return None;
        }
        let scope = &self.src.scopes[self.file.0 as usize];
        let [f] = scope.qualifiers.get(q)?.as_slice() else {
            return None;
        };
        let d = crate::scope::exported(&self.src.files, &self.src.scopes, self.file, *f, name)?;
        matches!(decl_of(self.src, d), Decl::Builder { .. }).then_some(d)
    }

    /// Checks `e` as a builder chain when it is one.
    pub(crate) fn try_chain(&mut self, e: ExprId) -> Option<Out> {
        let chain = self.find_chain(e)?;
        let ty = self.check_chain(e, chain);
        // The outermost call keeps what `check_chain` recorded for it (`Res::Step`, a step
        // function's call, or `Res::Chain`): the evaluator reads it.
        let res = self.info(e).map_or(Res::None, |i| i.res.clone());
        Some(Out::new(ty, res))
    }

    fn check_chain(&mut self, outer: ExprId, chain: Chain) -> TyId {
        crate::decls::resolve_decl(self.src, self.sema, chain.builder);
        let sigs = self.sema.builders.get(&chain.builder).cloned().unwrap_or_default();
        let ty = self.sema.types.intern(TyKind::Record(chain.builder));
        if self.chain_depth == 0 {
            // A top-level `let` of a language's root builder is a Program once it is `pub`, and in a
            // workbench file whether or not it is: `pub` marks the workbenches there (`[wb.part-let]`).
            let program_let = matches!(decl_of(self.src, self.decl), Decl::Const { head, .. } if head.public)
                || self.is_workbench_file(self.file);
            let root = self.is_root_builder(chain.builder);
            self.names_refused = self.ctx != crate::cx::Ctx::Const || !program_let || !root;
            // Outside a workbench file a top-level `let` whose whole value is this chain is a Program
            // once it is `pub`.
            self.names_need_pub = match decl_of(self.src, self.decl) {
                Decl::Const { head, value, .. }
                    if self.ctx == crate::cx::Ctx::Const && !head.public && root && *value == outer =>
                {
                    Some(head.span.start)
                }
                _ => None,
            };
        }
        let is_wb = self.is_workbench_builder(chain.builder);
        let was_wb_chain = std::mem::replace(&mut self.in_wb_chain, is_wb);
        self.chain_depth += 1;
        if !chain.root_args.is_empty() {
            let span = self.span(chain.root);
            self.err(
                span,
                codes::BUILDER_STEP,
                "A chain starts with `<B>()`, with no arguments.".to_string(),
                "A builder value is made only by a chain: give each field with its step, `.<step>(...)`.",
            );
            self.loose_args(chain.root_args);
        }
        self.record(chain.root_callee, ty, Res::Ctor);
        self.record(chain.root, ty, Res::Chain(chain.builder));
        self.prescan_name_types(&sigs, &chain);
        let mut counts = vec![0u64; sigs.len()];
        for step in &chain.steps {
            self.record(step.callee, ty, Res::None);
            self.record(step.call, ty, Res::None);
            if sigs.iter().all(|s| s.name != step.name)
                && let Some((i, ci, case)) = self.union_list_case(&sigs, step.name)
            {
                counts[i] += 1;
                let res = Res::Step(StepRes {
                    field: i as u32,
                    case: Some(ci),
                });
                self.record(step.call, ty, res);
                self.check_case(&case, step);
                continue;
            }
            if sigs.iter().all(|s| s.name != step.name)
                && let Some(d) = self.step_function(step.name, ty)
                && let ExprKind::Member { object, .. } = &self.ast()[step.callee].kind
            {
                // `[step.function]`: `<b>.<f>(<v>)` is `<f>(<b>, <v>)`, `<b>` the chain so far.
                let span = self.span(step.call);
                if !self.sema.step_fns.contains(&d) {
                    self.sema.step_fns.push(d);
                }
                if self.check_new_step(d, step, ty) {
                    continue;
                }
                let out = self.call_ufcs_user(step.callee, d, *object, &[(ty, false)], false, step.args, span);
                self.record(step.call, out.ty, out.res);
                continue;
            }
            let Some(i) = sigs.iter().position(|s| s.name == step.name) else {
                // The builder's file did not parse, so its steps were never read (`Sources::is_broken`):
                // the parse finding is the one to fix, and every step would read as undeclared.
                if self.src.is_broken(chain.builder.file) {
                    self.loose_args(step.args);
                    continue;
                }
                let span = self.span(step.callee);
                let names: Vec<String> = sigs.iter().map(|s| s.name.clone()).collect();
                self.err(
                    span,
                    codes::BUILDER_STEP,
                    format!("`{}` is no step of `{}`.", step.name, self.show(ty)),
                    &nearest_tip(step.name, &names),
                );
                self.loose_args(step.args);
                continue;
            };
            counts[i] += 1;
            let res = Res::Step(StepRes {
                field: i as u32,
                case: None,
            });
            self.record(step.call, ty, res);
            if self.optional_none_step(ty, &sigs[i], step) {
                continue;
            }
            self.check_step(chain.builder, &sigs[i], step);
        }
        let span = self.span(outer);
        let what = self.show(ty);
        for (sig, &n) in sigs.iter().zip(&counts) {
            let problem = match sig.form {
                StepForm::Once | StepForm::Lambda if sig.required && n == 0 => Some("is never called".to_string()),
                StepForm::Once | StepForm::Lambda if n > 1 => Some(format!("is called {n} times, and takes one call")),
                _ => match (sig.min, sig.max) {
                    (Some(m), _) if n < m => Some(format!("is called {n} times, and needs at least {m}")),
                    (_, Some(m)) if n > m => Some(format!("is called {n} times, and takes at most {m}")),
                    _ => None,
                },
            };
            if let Some(p) = problem {
                let missing = n == 0 && sig.required && matches!(sig.form, StepForm::Once | StepForm::Lambda);
                let tip = if missing {
                    self.missing_step_tip(sig)
                } else {
                    "A required step is called once; a list or map step is held to the `min` and `max` of its brackets."
                        .to_string()
                };
                self.err(
                    span,
                    codes::BUILDER_COUNT,
                    format!("The step `{}` of `{what}` {p}.", sig.name),
                    &tip,
                );
            }
        }
        self.chain_depth -= 1;
        self.in_wb_chain = was_wb_chain;
        if self.chain_depth == 0 {
            self.finish_names();
        }
        ty
    }

    /// What a required step that was never called needs: the call to add, written with the field's type, and for a
    /// param how to bound it.
    fn missing_step_tip(&self, sig: &StepSig) -> String {
        let shown = sig.item.map(|t| self.show(t));
        match shown.as_deref() {
            Some(s) if s.starts_with("Param") => format!(
                "Add `.{0}(param(<value>, in: <lo>...<hi>))` to the chain: `{0}` is a `{s}`, a number with the range a Grip or slider moves it in.",
                sig.name
            ),
            Some(s) => format!("Add `.{}(<{s}>)` to the chain, once.", sig.name),
            None => format!("Add `.{}(<value>)` to the chain, once.", sig.name),
        }
    }

    /// The type of every name the chain's steps declare with a type their field fixes, noted before the
    /// chain is checked so a read that comes before the declaring step has it too
    /// (`[typed.declaring-field]`). A name typed by a lambda's result takes the type its lambda gives
    /// (`probe_result`), in step order.
    fn prescan_name_types(&mut self, sigs: &[StepSig], chain: &Chain) {
        for step in &chain.steps {
            let ident = |c: &Self, e: ExprId| match &c.ast()[e].kind {
                ExprKind::Ident(n) => Some(n.clone()),
                _ => None,
            };
            if let Some(sig) = sigs.iter().find(|s| s.name == step.name) {
                if matches!(sig.form, StepForm::New | StepForm::Map)
                    && let (Some(kind), Some(ty), Some(first)) = (sig.kind, sig.named_ty, step.args.first())
                    && let Some(n) = ident(self, first.value)
                {
                    self.note_name_type(kind, n, ty);
                }
                if sig.form == StepForm::Map
                    && let (Some(kind), Some(item), [first, a]) = (sig.kind, sig.item, step.args)
                    && a.label.is_none()
                    && let Some(n) = ident(self, first.value)
                    && let Some(r) = self.probe_result(a.value, item)
                {
                    self.note_name_type(kind, n, r);
                }
                continue;
            }
            let Some((_, _, case)) = self.union_list_case(sigs, step.name) else {
                continue;
            };
            // `[case.type-var]`: the lambda that gives the new name's `<T>` fixes it by its result.
            let lead = case
                .fields
                .iter()
                .position(|f| f.declares && !matches!(self.kind(f.ty), TyKind::List { .. } | TyKind::Map(..)));
            if let Some(i) = lead
                && let Some((g, kind)) = self.type_var_lambda(&case.fields, i)
                && let Some(first) = step.args.first().filter(|a| a.label.is_none())
                && let Some(l) = step
                    .args
                    .iter()
                    .find(|b| b.label.as_deref() == Some(case.fields[g].name.as_str()))
                && let Some(n) = ident(self, first.value)
                && let Some(r) = self.probe_result(l.value, case.fields[g].ty)
            {
                self.note_name_type(kind, n, r);
            }
            for (i, f) in case.fields.iter().enumerate() {
                if !f.declares {
                    continue;
                }
                let arg = match step.args {
                    [a] if case.fields.len() == 1 => Some(a),
                    args => args
                        .iter()
                        .find(|a| a.label.as_deref() == Some(f.name.as_str()))
                        .or_else(|| args.get(i).filter(|a| a.label.is_none())),
                };
                let Some(arg) = arg else { continue };
                let e = arg.value;
                match (self.kind(f.ty).clone(), self.ast()[e].kind.clone()) {
                    (TyKind::TypedName(d, x), ExprKind::Ident(n)) => self.note_typed(d, x, n),
                    (TyKind::List { elem, .. }, ExprKind::List(items)) => {
                        if let TyKind::TypedName(d, x) = self.kind(elem).clone() {
                            for it in items {
                                if let Some(n) = ident(self, it) {
                                    self.note_typed(d, x, n);
                                }
                            }
                        }
                    }
                    (TyKind::Map(k, v, _), ExprKind::Map(items)) => {
                        let typed = match self.kind(k).clone() {
                            TyKind::TypedName(d, x) => Some((d, Some(x))),
                            TyKind::NameKind(d) => Some((d, None)),
                            _ => None,
                        };
                        if let Some((d, x)) = typed {
                            let kind = self.sema.types.intern(TyKind::NameKind(d));
                            for (key, value) in items {
                                let Some(n) = ident(self, key) else { continue };
                                match x {
                                    Some(x) if !matches!(self.kind(x), TyKind::Entry(_)) => self.note_typed(d, x, n),
                                    _ => {
                                        if let Some(r) = self.probe_result(value, v) {
                                            self.note_name_type(kind, n, r);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn note_typed(&mut self, d: DeclRef, x: TyId, name: String) {
        if !matches!(self.kind(x), TyKind::Entry(_)) {
            let kind = self.sema.types.intern(TyKind::NameKind(d));
            self.note_name_type(kind, name, x);
        }
    }

    fn note_name_type(&mut self, kind: TyId, name: String, ty: TyId) {
        if !matches!(self.kind(ty), TyKind::Entry(_))
            && !self.name_types.iter().any(|(k, m, _)| *k == kind && *m == name)
        {
            self.name_types.push((kind, name, ty));
        }
    }

    /// The union-list field whose union has a case called `name` (`[builder.union-list]`).
    fn union_list_case(&mut self, sigs: &[StepSig], name: &str) -> Option<(usize, u32, CaseSig)> {
        for (i, sig) in sigs.iter().enumerate() {
            if sig.form != StepForm::UnionList {
                continue;
            }
            let TyKind::Union(u) = self.kind(sig.item?).clone() else {
                continue;
            };
            crate::decls::resolve_decl(self.src, self.sema, u);
            if let Some(DeclInfo::Union { cases }) = self.sema.info(u).cloned()
                && let Some(ci) = cases.iter().position(|c| c.name == name)
            {
                return Some((i, ci as u32, cases[ci].clone()));
            }
        }
        None
    }

    /// One call of a case in a union-list field (`[builder.union-list]`, `[arg.one-field]`,
    /// `[case.new-name]`, `[case.default]`).
    fn check_case(&mut self, case: &CaseSig, step: &Step) {
        let span = self.span(step.call);
        match case.fields.as_slice() {
            [] => {
                if !step.args.is_empty() {
                    self.step_arity(step, "takes no arguments");
                }
            }
            [f] => match step.args {
                [a] => {
                    if let Some(label) = &a.label {
                        let value_start = self.span(a.value).start;
                        self.err_edits(
                            a.span,
                            codes::LABEL,
                            format!(
                                "`{label}:` is not written: `{}` has one field, taken with no label.",
                                step.name
                            ),
                            "Write the value alone.",
                            vec![wb_base::Edit {
                                range: Span::new(a.span.start, value_start),
                                text: String::new(),
                            }],
                            wb_base::Applicability::Safe,
                        );
                    }
                    self.case_field_value(f, a.value);
                }
                _ => self.step_arity(step, "takes its one field, with no label"),
            },
            fields => {
                self.make_fields(fields, step.args, &format!("`{}`", step.name), span);
            }
        }
    }

    /// What a call gives a case's field: a declared name (or names) when the field declares them.
    pub(crate) fn case_field_value(&mut self, f: &FieldSig, e: ExprId) {
        // A field that is a name union takes the bare name; its kind picks the case (`[arg.name-union]`).
        if self.chain_depth > 0
            && let TyKind::Union(u) = self.kind(f.ty).clone()
            && self.name_union_cases(u).is_some()
            && let ExprKind::Ident(n) = self.ast()[e].kind.clone()
            && self.find_local(&n).is_none()
        {
            self.record(e, f.ty, Res::None);
            let span = self.span(e);
            self.union_names.push((f.ty, n, span, e));
            return;
        }
        if !f.declares || self.chain_depth == 0 {
            self.expr_as(e, f.ty);
            return;
        }
        let (a, ast) = (
            Arg {
                span: self.span(e),
                label: None,
                inout: false,
                value: e,
            },
            self.ast(),
        );
        match (self.kind(f.ty).clone(), &ast[e].kind) {
            (TyKind::NameKind(_), _) => self.declare_name(f.ty, None, &a),
            (TyKind::TypedName(d, x), _) => {
                let kind = self.sema.types.intern(TyKind::NameKind(d));
                let known = (!matches!(self.kind(x), TyKind::Entry(_))).then_some(x);
                self.declare_name(kind, known, &a);
            }
            (TyKind::List { elem, .. }, ExprKind::List(items)) => {
                self.record(e, f.ty, Res::None);
                for &item in items {
                    let it = Arg {
                        span: self.span(item),
                        label: None,
                        inout: false,
                        value: item,
                    };
                    self.declare_name(elem, None, &it);
                }
            }
            (TyKind::Map(k, v, _), ExprKind::Map(items)) => {
                self.record(e, f.ty, Res::None);
                for &(key, value) in items {
                    let ka = Arg {
                        span: self.span(key),
                        label: None,
                        inout: false,
                        value: key,
                    };
                    if self.declare_by_result(k, &ka, value, v) {
                        continue;
                    }
                    // A typed key (`[Col<f64>: V]`) declares names of the kind, each of the key's type.
                    if let TyKind::TypedName(d, x) = self.kind(k).clone() {
                        let kind = self.sema.types.intern(TyKind::NameKind(d));
                        let known = (!matches!(self.kind(x), TyKind::Entry(_))).then_some(x);
                        self.declare_name(kind, known, &ka);
                    } else {
                        self.declare_name(k, None, &ka);
                    }
                    self.expr_as(value, v);
                }
            }
            _ => {
                self.expr_as(e, f.ty);
            }
        }
    }

    /// The lambda of a `[<Name><T>: (<P>) -> <T>]` field, checked against the field's function type with
    /// `<T>` free: the kind it declares for and its result type
    /// (`ERROR` when the lambda has none). `None` when the value is no such lambda.
    fn lambda_result(&mut self, value: ExprId, item: TyId) -> Option<(DeclRef, TyId)> {
        let TyKind::Func {
            params,
            ret,
            fails,
            gpu,
        } = self.kind(item).clone()
        else {
            return None;
        };
        // `(<P>) -> <T>?` declares as `(<P>) -> <T>` does: a lambda that may give nothing.
        let maybe = self.sema.types.optional_inner(ret);
        let TyKind::Entry(d) = self.kind(maybe.unwrap_or(ret)).clone() else {
            return None;
        };
        if !matches!(self.ast()[value].kind, ExprKind::Lambda { .. }) {
            return None;
        }
        let free = self.sema.types.fresh_param("T");
        let want_ret = if maybe.is_some() {
            self.sema.types.optional(free).unwrap_or(free)
        } else {
            free
        };
        let want = self.sema.types.func_gpu(params, want_ret, fails, gpu);
        let t = self.expr(value, Some(want));
        let mut result = ERROR;
        if let TyKind::Func { ret: r, .. } = self.kind(t).clone()
            && r != ERROR
            && r != NEVER
        {
            result = if maybe.is_some() {
                self.sema.types.optional_inner(r).unwrap_or(r)
            } else {
                r
            };
        }
        Some((d, result))
    }

    /// A name declared by a lambda in a `[<Name><T>: (<P>) -> <T>]` field: each name's type is
    /// its own lambda's result type, which the kind must list (`[typed.declaring-field]`,
    /// `[settle.typed-literal]`: a literal result takes the core's default). False when the
    /// value is no such lambda.
    pub(crate) fn declare_by_result(&mut self, kind: TyId, first: &Arg, value: ExprId, item: TyId) -> bool {
        let Some((d, r)) = self.lambda_result(value, item) else {
            return false;
        };
        let mut known = None;
        if r != ERROR {
            if self.listed_types(d).contains(&r) {
                known = Some(r);
            } else {
                let (span, shown) = (self.span(value), self.show(r));
                self.err(
                    span,
                    codes::LITERAL_RANGE,
                    format!("This lambda gives `{shown}`, which the kind does not list."),
                    "Write the type you mean: `0.0`, or `f64(<x>)`.",
                );
            }
        }
        self.declare_name(kind, known, first);
        true
    }

    /// The type a lambda declares its name with, found ahead of the step that declares it so a read before
    /// that step has it (`[typed.declaring-field]`). The lambda is checked and the check forgotten; the
    /// type counts only when the lambda checked clean on what is known by now (a read of a name typed
    /// by a later result waits for its own step).
    fn probe_result(&mut self, value: ExprId, item: TyId) -> Option<TyId> {
        let snap = self.snapshot();
        let (used, unions, declared, declared_ty) = (
            self.used.len(),
            self.union_names.len(),
            self.declared.len(),
            self.declared_ty.len(),
        );
        let found = self.lambda_result(value, item);
        let clean = self.sema.diags.len() == snap.diags;
        self.restore(&snap);
        self.used.truncate(used);
        self.union_names.truncate(unions);
        self.declared.truncate(declared);
        self.declared_ty.truncate(declared_ty);
        let (d, r) = found?;
        (clean && r != ERROR && self.listed_types(d).contains(&r)).then_some(r)
    }

    /// `[builder.optional]`: `.<f>(none)` on an optional field (`<f>: <T>?`) writes its `none`, the value an uncalled step
    /// leaves and the literal an auto Control writes (VIEWS.md `[control.auto]`). Whether the step was that, checked.
    fn optional_none_step(&mut self, builder: TyId, sig: &StepSig, step: &Step) -> bool {
        let ([a], StepForm::Once) = (step.args, sig.form) else {
            return false;
        };
        if a.label.is_some() || !matches!(self.ast()[a.value].kind, ExprKind::None) {
            return false;
        }
        let TyKind::Record(d) = self.kind(builder).clone() else {
            return false;
        };
        let read = match self.sema.info(d) {
            Some(DeclInfo::Record { fields }) => fields.iter().find(|f| f.name == sig.name).map(|f| f.ty),
            _ => None,
        };
        let Some(read) = read.filter(|t| self.sema.types.optional_inner(*t).is_some()) else {
            return false;
        };
        self.expr_as(a.value, read);
        true
    }

    fn check_step(&mut self, builder: DeclRef, sig: &StepSig, step: &Step) {
        match sig.form {
            StepForm::UnionList => {
                // `[builder.union-list]`: the field holds the cases, and each case is a step.
                let span = self.span(step.callee);
                let cases = self.union_case_names(sig.item).join(", ");
                // The argument may already name the case (`.step(.drop)`): spell its step.
                let given = match step.args {
                    [a] => match &self.ast()[a.value].kind {
                        ExprKind::Dot { name, .. } => self.union_case(sig.item, name),
                        _ => None,
                    },
                    _ => None,
                };
                let tip = match given {
                    Some(case) => {
                        let inner = match case.fields.as_slice() {
                            [] => String::new(),
                            [_] => "<value>".to_string(),
                            fields => fields
                                .iter()
                                .map(|f| format!("{}: <value>", f.name))
                                .collect::<Vec<_>>()
                                .join(", "),
                        };
                        format!(
                            "Call the case as the step: `{}().{}({inner})`. The cases: {cases}.",
                            decl_name(self.src, builder),
                            case.name
                        )
                    }
                    None => format!("Call one of its cases: {cases}."),
                };
                self.err(
                    span,
                    codes::BUILDER_STEP,
                    format!("`{}` holds cases and is not a step itself.", sig.name),
                    &tip,
                );
                self.loose_args(step.args);
            }
            StepForm::Once | StepForm::List => {
                self.check_item(sig.item.unwrap_or(ERROR), step.args, step);
            }
            StepForm::Lambda => {
                let want = sig.item.unwrap_or(ERROR);
                match step.args {
                    [a] if a.label.is_none() => {
                        self.expr_as(a.value, want);
                    }
                    _ => self.step_arity(step, "takes one lambda"),
                }
            }
            StepForm::Names | StepForm::New => match step.args {
                [a] if a.label.is_none() => {
                    let kind = sig.kind.unwrap_or(ERROR);
                    if sig.form == StepForm::New {
                        self.declare_name(kind, sig.named_ty, a);
                    } else {
                        self.use_name(kind, a);
                    }
                }
                _ => self.step_arity(step, "takes one name"),
            },
            StepForm::Map => {
                let Some((first, rest)) = step.args.split_first() else {
                    self.step_arity(step, "takes the new name first");
                    return;
                };
                if let ([a], Some(item)) = (rest, sig.item)
                    && a.label.is_none()
                    && self.declare_by_result(sig.kind.unwrap_or(ERROR), first, a.value, item)
                {
                    return;
                }
                self.declare_name(sig.kind.unwrap_or(ERROR), sig.named_ty, first);
                self.check_item(sig.item.unwrap_or(ERROR), rest, step);
            }
        }
    }

    /// The names of a union's cases, in order.
    fn union_case(&mut self, item: Option<TyId>, name: &str) -> Option<CaseSig> {
        let Some(TyKind::Union(u)) = item.map(|t| self.kind(t).clone()) else {
            return None;
        };
        crate::decls::resolve_decl(self.src, self.sema, u);
        match self.sema.info(u) {
            Some(DeclInfo::Union { cases }) => cases.iter().find(|c| c.name == name).cloned(),
            _ => None,
        }
    }

    fn union_case_names(&mut self, item: Option<TyId>) -> Vec<String> {
        let Some(TyKind::Union(u)) = item.map(|t| self.kind(t).clone()) else {
            return Vec::new();
        };
        crate::decls::resolve_decl(self.src, self.sema, u);
        match self.sema.info(u) {
            Some(DeclInfo::Union { cases }) => cases.iter().map(|c| c.name.clone()).collect(),
            _ => Vec::new(),
        }
    }

    fn step_arity(&mut self, step: &Step, what: &str) {
        let span = self.span(step.call);
        self.err(
            span,
            codes::ARITY,
            format!("The step `{}` {what}.", step.name),
            "Each call gives one item; its fields go by label when the item is a record.",
        );
        self.loose_args(step.args);
    }

    /// One call's item (`[arg.labels]`, `[arg.one-field]`, `[arg.tuple]`, `[arg.single]`).
    fn check_item(&mut self, item: TyId, args: &[Arg], step: &Step) {
        if item == ERROR {
            self.loose_args(args);
            return;
        }
        let span = self.span(step.call);
        match self.kind(item).clone() {
            // A param is one value made by `param(...)`, not a record with a field to fill.
            TyKind::Record(r)
                if r.file == self.sema.core_file
                    && matches!(decl_of(self.src, r).head().name.as_str(), "ParamF64" | "ParamInt") =>
            {
                for a in args {
                    self.param_allowed.push(a.value);
                }
                match args {
                    [a] if a.label.is_none() => {
                        self.expr_as(a.value, item);
                    }
                    _ => self.step_arity(step, "takes one value"),
                }
            }
            TyKind::Record(r)
                if matches!(decl_of(self.src, r), Decl::Record { .. })
                    && !(r.file == self.sema.core_file
                        && matches!(decl_of(self.src, r).head().name.as_str(), "ParamF64" | "ParamInt")) =>
            {
                let fields = match self.sema.info(r).cloned() {
                    Some(DeclInfo::Record { fields }) => fields,
                    _ => return self.loose_args(args),
                };
                let what = format!("`{}`", self.show(item));
                if let [a] = args
                    && let [f] = fields.as_slice()
                {
                    if let Some(label) = &a.label {
                        let value_start = self.span(a.value).start;
                        self.err_edits(
                            a.span,
                            codes::LABEL,
                            format!("`{label}:` is not written: {what} has one field, taken with no label."),
                            "Write the value alone.",
                            vec![wb_base::Edit {
                                range: Span::new(a.span.start, value_start),
                                text: String::new(),
                            }],
                            wb_base::Applicability::Safe,
                        );
                    }
                    self.expr_as(a.value, f.ty);
                    return;
                }
                self.make_fields(&fields, args, &what, span);
            }
            TyKind::Tuple(parts) => {
                if args.len() != parts.len() || args.iter().any(|a| a.label.is_some()) {
                    self.loose_args(args);
                    self.err(
                        span,
                        codes::ARITY,
                        format!("The step `{}` takes {} parts, by position.", step.name, parts.len()),
                        "Write the parts in order, with no labels.",
                    );
                    return;
                }
                for (a, p) in args.iter().zip(&parts) {
                    self.expr_as(a.value, *p);
                }
            }
            TyKind::Union(u) if self.name_union_cases(u).is_some() => match args {
                [a] if a.label.is_none() && matches!(self.ast()[a.value].kind, ExprKind::Ident(_)) => {
                    // `[arg.name-union]`: the bare name's kind, found when the Program is whole,
                    // picks the case.
                    let ExprKind::Ident(n) = &self.ast()[a.value].kind else {
                        return;
                    };
                    self.record(a.value, item, Res::None);
                    let span = self.span(a.value);
                    self.union_names.push((item, n.clone(), span, a.value));
                }
                [a] if a.label.is_none() => {
                    self.name_union_case_form(a.value);
                    self.expr_as(a.value, item);
                }
                _ => self.step_arity(step, "takes one value"),
            },
            _ => match args {
                [a] if a.label.is_none() => {
                    if !self.bad_name_union_shape(a.value, item) {
                        self.expr_as(a.value, item);
                    }
                }
                _ => self.step_arity(step, "takes one value"),
            },
        }
    }

    /// `[settle.name-union-shape]`: a bare name given where a union takes it, but the union has a
    /// case of a name kind and is not a union of names. Says so, rather than "not defined".
    fn bad_name_union_shape(&mut self, e: ExprId, item: TyId) -> bool {
        let ExprKind::Ident(n) = self.ast()[e].kind.clone() else {
            return false;
        };
        let TyKind::Union(u) = self.kind(item).clone() else {
            return false;
        };
        if self.find_local(&n).is_some() || !matches!(self.src.scopes[self.file.0 as usize].lookup(&n), Lookup::None) {
            return false;
        }
        crate::decls::resolve_decl(self.src, self.sema, u);
        let Some(DeclInfo::Union { cases }) = self.sema.info(u).cloned() else {
            return false;
        };
        let takes_names = cases.iter().any(|c| {
            c.fields
                .iter()
                .any(|f| matches!(self.kind(f.ty), TyKind::NameKind(_) | TyKind::TypedName(..)))
        });
        if !takes_names {
            return false;
        }
        let span = self.span(e);
        self.err(
            span,
            codes::NAME_CASE,
            format!(
                "`{n}` cannot stand for a case of `{}`: a bare name is taken only by a union of names ([settle.name-union-shape]).",
                self.show(item)
            ),
            "A union of names has exactly one field per case, and the cases' kinds all differ.",
        );
        self.record(e, item, Res::None);
        true
    }

    /// `[settle.name-union-shape]`: a union of names is written with the bare name, never with
    /// its case, so `.<case>(<n>)` and `.<case>(<field>: <n>)` are refused, with edits that
    /// leave the bare name.
    fn name_union_case_form(&mut self, e: ExprId) {
        let ast = self.ast();
        let ExprKind::Dot {
            name,
            args: Some(inner),
        } = &ast[e].kind
        else {
            return;
        };
        let [arg] = inner.as_slice() else { return };
        if !matches!(ast[arg.value].kind, ExprKind::Ident(_)) {
            return;
        }
        let (whole, part) = (self.span(e), self.span(arg.value));
        self.err_edits(
            whole,
            codes::NAME_CASE,
            format!("`.{name}(...)` is not written: a name of one of several kinds is the bare name."),
            "Write the bare name; its kind picks the case.",
            vec![
                wb_base::Edit {
                    range: Span::new(whole.start, part.start),
                    text: String::new(),
                },
                wb_base::Edit {
                    range: Span::new(part.end, whole.end),
                    text: String::new(),
                },
            ],
            wb_base::Applicability::Safe,
        );
    }

    /// Whether some `language` in the sources names `b` as its root.
    pub(crate) fn is_root_builder(&self, b: DeclRef) -> bool {
        self.src.files.iter().enumerate().any(|(i, f)| {
            f.parsed.file.decls.iter().any(|d| {
                matches!(d, Decl::Language { head, .. }
                    if self.src.scopes[i].own.get(&head.name).copied() == Some(b))
            })
        })
    }

    fn bare_name(&mut self, a: &Arg) -> Option<String> {
        if let ExprKind::Ident(n) = &self.ast()[a.value].kind
            && a.label.is_none()
        {
            return Some(n.clone());
        }
        self.expr(a.value, None);
        let span = self.span(a.value);
        self.err(
            span,
            codes::NAME_DECLARED,
            "A name is written as a bare identifier, with no quotes.".to_string(),
            "Write `<name>`, not a string or an expression.",
        );
        None
    }

    pub(crate) fn declare_name(&mut self, kind: TyId, ty: Option<TyId>, a: &Arg) {
        let Some(n) = self.bare_name(a) else { return };
        self.record(a.value, kind, Res::Name);
        let span = self.span(a.value);
        if self.names_refused {
            let message =
                format!("`{n}` cannot be declared here: names are declared only in a Program, a top-level `pub let`.");
            let tip = "A Program is a top-level `pub let` of a language's root builder (`[settle.program-def]`), or any top-level `let` of one in a workbench file (`[wb.part-let]`); a function, a `let` without `pub` or another builder's `let` declares no names.";
            // The first refused name carries the `pub` edit; the others would repeat it.
            match self.names_need_pub.take() {
                Some(at) => self.err_edits(
                    span,
                    codes::NAME_DECLARED,
                    message,
                    &format!("{tip} Write `pub let` to make this `let` a Program."),
                    vec![wb_base::Edit {
                        range: wb_base::Span::new(at, at),
                        text: "pub ".to_string(),
                    }],
                    wb_base::Applicability::Suggested,
                ),
                None => self.err(span, codes::NAME_DECLARED, message, tip),
            }
            return;
        }
        let shared = matches!(self.kind(kind), TyKind::NameKind(d)
            if matches!(decl_of(self.src, *d), Decl::Name { kind: nk, .. } if nk.shared));
        if shared && self.declared.iter().any(|(k, m, _)| *k == kind && *m == n) {
            // [typed.shared]: the same name again is the one name, with the same type.
            let earlier = self
                .declared_ty
                .iter()
                .find(|(k, m, _)| *k == kind && *m == n)
                .and_then(|x| x.2);
            if let (Some(a), Some(b)) = (earlier, ty)
                && a != b
            {
                let (x, y) = (self.show(a), self.show(b));
                self.err(
                    span,
                    codes::NAME_DECLARED,
                    format!("`{n}` is declared as `{x}` before and `{y}` here."),
                    "A shared name carries one type everywhere.",
                );
            }
            return;
        }
        self.declared_ty.push((kind, n.clone(), ty));
        if let Some(t) = ty
            && !self.name_types.iter().any(|(k, m, _)| *k == kind && *m == n)
        {
            self.name_types.push((kind, n.clone(), t));
        }
        if self.declared.iter().any(|(k, m, _)| *k == kind && *m == n) {
            self.err(
                span,
                codes::NAME_DECLARED,
                format!("`{n}` is declared twice in this Program."),
                "Each name is declared once.",
            );
            return;
        }
        self.declared.push((kind, n, span));
    }

    fn use_name(&mut self, kind: TyId, a: &Arg) {
        let Some(n) = self.bare_name(a) else { return };
        self.record(a.value, kind, Res::Name);
        let span = self.span(a.value);
        self.used.push((kind, n, span));
    }

    /// The kinds of a union of names: every case has one field, a name of a different kind
    /// (`[settle.name-union-shape]`), in case order.
    fn name_union_cases(&mut self, u: DeclRef) -> Option<Vec<TyId>> {
        crate::decls::resolve_decl(self.src, self.sema, u);
        let Some(DeclInfo::Union { cases }) = self.sema.info(u).cloned() else {
            return None;
        };
        let mut kinds: Vec<TyId> = Vec::new();
        for c in &cases {
            let [f] = c.fields.as_slice() else { return None };
            let k = match self.kind(f.ty).clone() {
                TyKind::NameKind(_) => f.ty,
                TyKind::TypedName(d, _) => self.sema.types.intern(TyKind::NameKind(d)),
                _ => return None,
            };
            if kinds.contains(&k) {
                return None;
            }
            kinds.push(k);
        }
        (!kinds.is_empty()).then_some(kinds)
    }

    /// The names of `kind` when it is a data kind whose file was read (`[settle.data-checked]`).
    fn data_names_of_kind(&mut self, kind: TyId) -> Option<Vec<String>> {
        match self.kind(kind).clone() {
            TyKind::NameKind(d) if self.is_data_kind(d) => self.data_names_of(d),
            _ => None,
        }
    }

    /// Whether a bare name is one `kind`'s data lists, or takes it unread: a data kind whose file the
    /// host did not hold lists names the build will read, so any identifier stands (`[dataname.typo]`).
    fn data_has(&mut self, kind: TyId, n: &str) -> bool {
        match self.kind(kind).clone() {
            TyKind::NameKind(d) if self.is_data_kind(d) => match self.data_names_of(d) {
                Some(names) => names.iter().any(|m| m == n),
                None => true,
            },
            _ => false,
        }
    }

    /// Settles each bare name written for a union of names.
    fn finish_union_names(&mut self, declared: &[NameSite]) {
        for (union_ty, n, span, expr) in std::mem::take(&mut self.union_names) {
            let TyKind::Union(u) = self.kind(union_ty).clone() else {
                continue;
            };
            let Some(kinds) = self.name_union_cases(u) else {
                continue;
            };
            let hits: Vec<usize> = (0..kinds.len())
                .filter(|&i| declared.iter().any(|(k, m, _)| *k == kinds[i] && *m == n) || self.data_has(kinds[i], &n))
                .collect();
            match hits.as_slice() {
                [i] => {
                    self.record(expr, union_ty, Res::NameCase { case: *i as u32 });
                }
                [] => {
                    let mut all: Vec<String> = declared
                        .iter()
                        .filter(|(k, _, _)| kinds.contains(k))
                        .map(|(_, m, _)| m.clone())
                        .collect();
                    for &k in &kinds {
                        all.extend(self.data_names_of_kind(k).unwrap_or_default());
                    }
                    self.err(
                        span,
                        codes::NAME_UNKNOWN,
                        format!("`{n}` is not a name this Program declares."),
                        &nearest_tip(&n, &all),
                    );
                }
                _ => self.err(
                    span,
                    codes::NAME_AMBIGUOUS,
                    format!("`{n}` is a name of more than one kind this place takes."),
                    "Rename one of the names.",
                ),
            }
        }
    }

    /// At the end of a Program, every name used is one the Program declares (`[name.scope]`:
    /// names may be used before the call that declares them).
    fn finish_names(&mut self) {
        let used = std::mem::take(&mut self.used);
        let declared = std::mem::take(&mut self.declared);
        if !self.names_refused {
            let names: Vec<(TyId, String)> = declared.iter().map(|(k, m, _)| (*k, m.clone())).collect();
            self.sema.program_names.insert(self.decl, names);
        }
        let poisoned = std::mem::take(&mut self.names_poisoned);
        self.declared_ty.clear();
        self.name_types.clear();
        self.finish_union_names(&declared);
        for (kind, n, span) in used {
            if poisoned || declared.iter().any(|(k, m, _)| *k == kind && *m == n) || self.data_has(kind, &n) {
                continue;
            }
            let mut all: Vec<String> = declared
                .iter()
                .filter(|(k, _, _)| *k == kind)
                .map(|(_, m, _)| m.clone())
                .collect();
            all.extend(self.data_names_of_kind(kind).unwrap_or_default());
            let shown = self.show(kind);
            self.err(
                span,
                codes::NAME_UNKNOWN,
                format!("`{n}` is not a `{shown}` this Program declares."),
                &nearest_tip(&n, &all),
            );
        }
    }
}

/// The tip for a name no one declared: the nearest, and all of them when there are 20 or fewer
/// (`[decide.did-you-mean]`).
pub(crate) fn nearest_tip(name: &str, names: &[String]) -> String {
    if names.is_empty() {
        return "No name of this kind is declared yet.".to_string();
    }
    let best = names.iter().min_by_key(|n| distance(name, n)).expect("nonempty");
    let mut tip = format!("Did you mean `{best}`?");
    if names.len() <= 20 {
        tip.push_str(&format!(" The names are: {}.", names.join(", ")));
    }
    tip
}

/// The edit distance between two spellings.
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}
