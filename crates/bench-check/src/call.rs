//! Calls: which function a call means (`[call.ufcs]`, `[call.no-overloading]`,
//! `[call.local-shadows]`, `[decide.core-builtins]`, `[lines.core-prelude]`, `[lines.clash]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::infer::Subst;
use crate::member::Named;
use crate::scope::{Lookup, exported};
use crate::sema::{decl_name, decl_of};
use crate::sigcall::{ArgIn, SigOpts, SigResult};
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// Names that read as properties: calling one with parentheses is refused.
const PROPERTY_NAMES: &[&str] = &[
    "count", "first", "last", "keys", "values", "items", "chars", "units", "utf8", "code", "isSpace", "isDigit",
    "isNan", "isFinite",
];

pub(crate) struct Receiver {
    pub(crate) expr: ExprId,
    /// The type the receiver is used as (opened from a narrowable optional when needed).
    pub(crate) ty: TyId,
    pub(crate) short: bool,
}

impl Cx<'_> {
    pub(crate) fn call(&mut self, e: ExprId, callee: ExprId, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        if let Some(out) = self.try_chain(e) {
            return out;
        }
        let ast = self.ast();
        if let ExprKind::Member {
            object,
            name,
            optional: false,
        } = &ast[callee].kind
            && name == "clamped"
            && args.is_empty()
            && matches!(self.src.scopes[self.file.0 as usize].lookup("clamped"), Lookup::None)
            && !matches!(self.named_peek(*object), Some(Named::Type(_) | Named::Qualifier(_)))
        {
            return self.clamped_call(callee, *object, span, exp);
        }
        if matches!(&ast[callee].kind, ExprKind::Ident(n) if n == "param")
            && !self.param_allowed.contains(&e)
            && !matches!(self.src.scopes[self.file.0 as usize].lookup("param"), Lookup::One(_))
            && self.find_local("param").is_none()
        {
            self.loose_args(args);
            self.err(
                span,
                codes::BAD_OPERAND,
                "`param(...)` is the whole value of a top-level `let`, or the argument of a `Param` field.".to_string(),
                "Write `let <name> = param(<value>, in: <lo>...<hi>)`; a field default and an expression around it are refused.",
            );
            return Out::plain(ERROR);
        }
        match &ast[callee].kind {
            ExprKind::Ident(name) => self.call_named(callee, name, args, span, exp),
            ExprKind::Member { object, name, optional } => {
                self.call_member(callee, *object, name, *optional, args, span, exp)
            }
            _ => {
                let t = self.expr(callee, None);
                let t = self.open(callee, t);
                self.call_function_value(t, args, span)
            }
        }
    }

    /// Arguments of a call that has already been refused (an unknown callee, a wrong arity): they are
    /// checked with no place to give them a type, so what they find (a lambda's parameter of no type, a
    /// name its callee would have declared) is the refusal's consequence and is not reported.
    pub(crate) fn loose_args(&mut self, args: &[Arg]) {
        let before = self.sema.diags.len();
        for a in args {
            self.expr(a.value, None);
        }
        self.sema.diags.truncate(before);
        if self.chain_depth > 0 {
            self.names_poisoned = true;
        }
    }

    pub(crate) fn arg_ins(args: &[Arg]) -> Vec<ArgIn> {
        args.iter()
            .map(|a| ArgIn {
                expr: a.value,
                span: a.span,
                inout: a.inout,
                label: a.label.clone(),
            })
            .collect()
    }

    fn call_named(&mut self, callee: ExprId, name: &str, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        let cspan = self.span(callee);
        if let Some(id) = self.find_local(name) {
            self.use_local(id);
            let t = self.locals[id.0 as usize].ty;
            self.record(callee, t, Res::Local(id));
            // An optional function is called after the test that opens it (`[absent.narrowing]`).
            let t = self.open(callee, t);
            return self.call_function_value(t, args, span);
        }
        match self.src.scopes[self.file.0 as usize].lookup(name) {
            Lookup::One(d) => return self.call_decl(callee, d, name, args, span, cspan),
            Lookup::Clash => {
                self.loose_args(args);
                self.err(
                    cspan,
                    codes::CLASH,
                    format!("`{name}` comes from more than one source."),
                    "Write `<package>.<name>(...)`, or rename one with `as` in its `use`.",
                );
                return Out::plain(ERROR);
            }
            Lookup::None => {}
        }
        if let Some(target) = numeric_type(name) {
            self.record(callee, target, Res::Ctor);
            return self.convert_call(target, args, span);
        }
        if name == "site" {
            let out = self.site_call(args, span);
            self.record(callee, out.ty, Res::Ctor);
            return out;
        }
        if name == "reads" {
            let out = self.reads_call(args, span);
            self.record(callee, out.ty, Res::Ctor);
            return out;
        }
        if name == "param" {
            let out = self.param_call(args, span, exp);
            self.record(callee, out.ty, Res::Ctor);
            return out;
        }
        if let Some(out) = self.builtin_ctor(name, args, span, exp) {
            self.record(callee, out.ty, Res::Ctor);
            return out;
        }
        match name {
            "List" => {
                let out = self.list_ctor(args, span, exp);
                self.record(callee, out.ty, Res::Ctor);
                return out;
            }
            "unwrap" => {
                let out = self.unwrap_call(args, span);
                self.record(callee, out.ty, Res::Ctor);
                return out;
            }
            _ => {}
        }
        if let Some(cands) = self.sema.core.fns.get(name).cloned() {
            return self.call_core(callee, &cands, name, None, args, span);
        }
        self.loose_args(args);
        self.report_unknown_name(cspan, name);
        Out::plain(ERROR)
    }

    /// A call of a declaration named by `name` or `<qualifier>.<name>`.
    fn call_decl(&mut self, callee: ExprId, d: DeclRef, name: &str, args: &[Arg], span: Span, cspan: Span) -> Out {
        match decl_of(self.src, d) {
            Decl::Fn(_) => self.call_user_fn(callee, d, None, args, span),
            Decl::Record { type_params, .. } if !type_params.is_empty() => {
                let out = self.generic_record_call(d, args, span);
                self.record(callee, out.ty, Res::Ctor);
                out
            }
            Decl::Record { .. } | Decl::Alias { .. } | Decl::Union { .. } | Decl::Enum { .. } | Decl::Frame { .. } => {
                let t = crate::typeres::decl_type(self.src, self.sema, d, self.file, name, cspan);
                self.record(callee, t, Res::Ctor);
                match self.kind(t).clone() {
                    TyKind::Record(_) => self.record_call(t, args, span),
                    TyKind::Range { .. } => self.range_conversion(t, args, span),
                    TyKind::Error => {
                        self.loose_args(args);
                        Out::plain(ERROR)
                    }
                    _ => {
                        self.loose_args(args);
                        self.err(cspan, codes::NO_FUNCTION, format!("`{name}` is not a function or a record."), "Make a union value with its case: `<Union>.<case>(...)`, an enum member with `<Enum>.<member>`.");
                        Out::plain(ERROR)
                    }
                }
            }
            Decl::Const { .. } | Decl::File { .. } => {
                let t = self.const_ty(d);
                self.record(callee, t, Res::Const(d));
                self.call_function_value(t, args, span)
            }
            Decl::Name { .. } => {
                let t = self.sema.types.intern(TyKind::NameKind(d));
                self.record(callee, t, Res::Ctor);
                self.name_from_text(t, name, args, span)
            }
            Decl::Builder { .. } | Decl::Language { .. } | Decl::Ui { .. } => {
                self.loose_args(args);
                self.err(
                    cspan,
                    codes::NO_FUNCTION,
                    format!("`{name}` is not a function or a record."),
                    "A name kind, a builder and a language are not called here.",
                );
                Out::plain(ERROR)
            }
        }
    }

    /// `param(<value>, in: <lo>...<hi>)`: a number a person can change while the Program plays
    /// (`[param.make]`). It is made at build time only: a top-level `let` or a `Param< <T> >` field.
    fn param_call(&mut self, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        let shape_ok = args.len() >= 2
            && args.len() <= 4
            && args[0].label.is_none()
            && args[1].label.as_deref() == Some("in")
            && matches!(self.ast()[args[1].value].kind, ExprKind::Bounds { .. })
            && self.param_options_ok(&args[2..]);
        if !shape_ok {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                "`param` takes a value, an `in:` range and optionally a `unit:` and a `curve:`.".to_string(),
                "Write `param(<value>, in: <lo>...<hi>)`, with `unit: \"<text>\"` and `curve: .log` after the range if wanted, each once.",
            );
            return Out::plain(ERROR);
        }
        for a in &args[2..] {
            if a.label.as_deref() == Some("unit") {
                self.param_unit(a.value);
            } else {
                // the curve member is a word of the call, not a value: it has no type of its own
                self.record(a.value, UNIT, Res::None);
            }
        }
        if let (Some(c), ExprKind::Bounds { lo, hi }) = (
            args[2..].iter().find(|a| a.label.as_deref() == Some("curve")),
            self.ast()[args[1].value].kind.clone(),
        ) && matches!(&self.ast()[c.value].kind, ExprKind::Dot { name, .. } if name == "log")
        {
            self.param_log_range(lo, hi);
        }
        if matches!(self.ctx, crate::cx::Ctx::Fn) {
            self.loose_args(args);
            self.err(
                span,
                codes::BAD_OPERAND,
                "A param is made at build time, not inside a function.".to_string(),
                "Make it as a top-level `let` in a Program file, or as the argument of a `Param<...>` field.",
            );
            return Out::plain(ERROR);
        }
        // A `Param<f64>` place makes whole numbers a `Param<f64>` (`[settle.param-call]`, `[num.literal-place]`).
        let f64_place = exp == Some(crate::typeres::param_record(self.src, self.sema, false));
        let first = self.expr(args[0].value, f64_place.then_some(F64));
        let first = self.sema.types.decay(first);
        // A `Param<int>` place makes an integer value an int param, so its bounds may be `int` constants.
        // A float literal among the bounds still makes an `f64` param, which the place then refuses (A007).
        let int_place = first == INT
            && !self.has_float_literal(args[1].value)
            && exp == Some(crate::typeres::param_record(self.src, self.sema, true));
        let int = (crate::decls::param_is_int(self.ast(), args) || int_place) && !f64_place;
        let base = if first == INT || first == F64 {
            if int { INT } else { F64 }
        } else {
            first
        };
        if base == ERROR {
            return Out::plain(ERROR);
        }
        let base = if base == INT || base == F64 {
            base
        } else {
            if base != ERROR {
                let shown = self.show(base);
                self.err(
                    self.span(args[0].value),
                    codes::MISMATCH,
                    format!("A param holds an `f64` or an `int`, found `{shown}`."),
                    "Write `param(0.5, in: 0...1)` or `param(3, in: 1...8)`.",
                );
            }
            return Out::plain(ERROR);
        };
        if let ExprKind::Bounds { lo, hi } = self.ast()[args[1].value].kind.clone() {
            self.param_bound(lo, base);
            self.param_bound(hi, base);
            self.record(args[1].value, base, Res::None);
            self.param_range(args[0].value, lo, hi);
        }
        let ty = crate::typeres::param_record(self.src, self.sema, int);
        // At build time a param is its starting value (`[settle.param-call]`): a `Param` record
        // the evaluator makes as any record.
        match self.sema.types.kind(ty).clone() {
            TyKind::Record(d) => Out::new(
                ty,
                Res::Make(Make {
                    kind: MakeKind::Record(d),
                    fields: vec![(0, args[0].value)],
                }),
            ),
            _ => Out::plain(ty),
        }
    }

    /// The labeled arguments after `in:`: `unit:` and `curve:` (`.log` or `.linear`), each at most once (`[param.curve]`).
    fn param_options_ok(&self, rest: &[Arg]) -> bool {
        let mut seen: Vec<&str> = Vec::new();
        rest.iter().all(|a| {
            let Some(label) = a.label.as_deref() else { return false };
            let fine = match label {
                "unit" => true,
                "curve" => matches!(
                    &self.ast()[a.value].kind,
                    ExprKind::Dot { name, args: None } if name == "log" || name == "linear"
                ),
                _ => false,
            };
            let fresh = !seen.contains(&label);
            seen.push(label);
            fine && fresh
        })
    }

    /// A log slider's range stays above zero, where a ratio means something (`[param.curve]`). Only literal bounds are seen.
    fn param_log_range(&mut self, lo: ExprId, hi: ExprId) {
        let num = |s: &Self, e: ExprId| match &s.ast()[e].kind {
            ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
            _ => None,
        };
        if num(self, lo).is_some_and(|l| l <= 0.0) || num(self, hi).is_some_and(|h| h <= 0.0) {
            self.err(
                self.span(lo),
                codes::BAD_OPERAND,
                "A `curve: .log` param's range lies above zero.".to_string(),
                "Write `in: <lo>...<hi>` with `<lo>` greater than 0, or use the linear curve.",
            );
        }
    }

    /// A param's `unit:` is a plain text (`[param.unit]`): what it measures, shown beside its slider's value.
    fn param_unit(&mut self, e: ExprId) {
        let t = self.expr(e, Some(STRING));
        let t = self.sema.types.decay(t);
        if t == ERROR {
            return;
        }
        if t != STRING {
            let found = self.show(t);
            self.err(
                self.span(e),
                codes::MISMATCH,
                format!("A param's `unit:` is a `String`, found `{found}`."),
                "Write the unit as a text, `unit: \"mm\"`.",
            );
        } else if !matches!(&self.ast()[e].kind, ExprKind::String(parts) if parts.iter().all(|p| matches!(p, bench_syntax::ast::StringPart::Text { .. })))
        {
            self.err(
                self.span(e),
                codes::BAD_OPERAND,
                "A param's `unit:` is a plain text with nothing interpolated.".to_string(),
                "Write the unit as a literal, `unit: \"mm\"`.",
            );
        }
    }

    fn has_float_literal(&self, bounds: ExprId) -> bool {
        fn float(ast: &bench_syntax::ast::Ast, e: ExprId) -> bool {
            match &ast[e].kind {
                ExprKind::Float { .. } => true,
                ExprKind::Unary { operand, .. } => float(ast, *operand),
                ExprKind::Paren(x) => float(ast, *x),
                _ => false,
            }
        }
        let ast = self.ast();
        matches!(&ast[bounds].kind, ExprKind::Bounds { lo, hi } if float(ast, *lo) || float(ast, *hi))
    }

    /// One bound of a param's `in:` range, which takes the param's own type (`[settle.param-call]`).
    fn param_bound(&mut self, e: ExprId, base: TyId) {
        let t = self.expr(e, Some(base));
        let t = self.sema.types.decay(t);
        if (t == INT || t == F64) && t != base {
            let (want, found) = (self.show(base), self.show(t));
            self.err(
                self.span(e),
                codes::MISMATCH,
                format!("A param's bounds must match the param's type: expected `{want}`, found `{found}`."),
                "Write bounds of the value's type: whole numbers for an `int` param, `.0` numbers for an `f64` one. A top-level `let` takes its type from its literals alone, so give an `int` param constant bounds a place: `let <p>: Param<int> = param(…)`.",
            );
        } else {
            self.coerce(e, t, base);
        }
    }

    /// The value of a param lies in its range, and the range is the right way round
    /// (`[settle.param-call]`), when the three are literals.
    fn param_range(&mut self, value: ExprId, lo: ExprId, hi: ExprId) {
        let num = |s: &Self, e: ExprId| -> Option<f64> {
            match &s.ast()[e].kind {
                ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    operand,
                } => match &s.ast()[*operand].kind {
                    ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(-*value),
                    _ => None,
                },
                _ => None,
            }
        };
        let (Some(v), Some(l), Some(h)) = (num(self, value), num(self, lo), num(self, hi)) else {
            return;
        };
        if l > h {
            self.err(
                self.span(lo),
                codes::BAD_OPERAND,
                "A param's range runs from low to high.".to_string(),
                "Write `in: <lo>...<hi>` with `<lo>` at most `<hi>`.",
            );
        } else if v < l || v > h {
            self.err(
                self.span(value),
                codes::LITERAL_RANGE,
                "A param's value lies in its range.".to_string(),
                "Start the param inside `in: <lo>...<hi>`.",
            );
        }
    }

    /// `<Name>(<text>)`: the name the text spells, or `none` (`[dataname.from-text]`).
    fn name_from_text(&mut self, kind: TyId, name: &str, args: &[Arg], span: Span) -> Out {
        let ok = args.len() == 1 && args[0].label.is_none() && !args[0].inout;
        if !ok {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                format!("`{name}(<text>)` takes one `String`."),
                "Give the text to look up: `<Name>(<text>)`.",
            );
            return Out::plain(ERROR);
        }
        self.expr_as(args[0].value, STRING);
        match self.sema.types.optional(kind) {
            Some(o) => Out::new(o, Res::NameFromText),
            None => Out::plain(ERROR),
        }
    }

    fn call_user_fn(&mut self, callee: ExprId, d: DeclRef, recv: Option<Receiver>, args: &[Arg], span: Span) -> Out {
        if let Some(DeclInfo::Fn(sig)) = self.sema.info(d)
            && sig.params.iter().any(|p| p.declares)
        {
            let name = decl_name(self.src, d).to_string();
            self.loose_args(args);
            self.err(
                span,
                codes::NAME_DECLARED,
                format!("`{name}` has a `new` parameter, so it is a step: it is called only in a Program's chain."),
                "Write it in the chain of a Program: `<B>().<step>(<new name>, ...)`.",
            );
            return Out::plain(ERROR);
        }
        let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
            if let Some(r) = &recv {
                let _ = r;
            }
            self.loose_args(args);
            return Out::plain(ERROR);
        };
        self.sema.note_dep(self.decl, d);
        let name = decl_name(self.src, d).to_string();
        let fty = self.fn_type(&sig);
        self.record(callee, fty, if recv.is_some() { Res::Callee } else { Res::Func(d) });
        let mut ins = Vec::new();
        if let Some(r) = &recv {
            ins.push(ArgIn {
                expr: r.expr,
                span: self.span(r.expr),
                inout: false,
                label: None,
            });
        }
        ins.extend(Self::arg_ins(args));
        let opts = SigOpts {
            name: &name,
            passthrough: false,
            variadic: false,
            core: false,
            receiver: recv.as_ref().map(|r| r.ty),
            pre: Vec::new(),
        };
        let r = self.check_sig_call(&sig, &ins, &opts, span);
        if name == "play"
            && self.src.files[d.file.0 as usize].pkg.as_deref() == Some("view")
            && let [rec, shown] = r.type_args[..]
        {
            self.check_play_value(args, rec, shown);
        }
        if name == "hold"
            && self.src.files[d.file.0 as usize].pkg.as_deref() == Some("view")
            && let [rec] = r.type_args[..]
        {
            self.check_hold(args, rec);
        }
        if (name == "pick" || name == "drop") && self.src.files[d.file.0 as usize].pkg.as_deref() == Some("view") {
            self.check_file_gesture(args, &name);
        }
        if !self.tparams.is_empty() && !r.type_args.is_empty() {
            let at = self.span(callee);
            self.sema.generic_calls.push(crate::recur::GenericCall {
                caller: self.decl,
                callee: d,
                type_args: r.type_args.clone(),
                file: self.file,
                span: at,
                name: name.clone(),
            });
        }
        self.finish_call(CallTarget::Fn(d), r, recv.as_ref(), span)
    }

    pub(crate) fn fn_type(&mut self, sig: &FnSig) -> TyId {
        let ps: Vec<TyId> = sig.params.iter().map(|p| p.ty).collect();
        self.sema.types.func(ps, sig.ret, sig.fails)
    }

    pub(crate) fn finish_call(&mut self, target: CallTarget, r: SigResult, recv: Option<&Receiver>, span: Span) -> Out {
        let info = CallInfo {
            target,
            args: r.args,
            ufcs: recv.is_some(),
            type_args: r.type_args,
            fails: r.fails,
        };
        let out = Out::new(r.ret, Res::Call(Box::new(info)));
        match recv {
            Some(Receiver { short: true, .. }) => {
                let Out { ty, res, .. } = out;
                self.wrap_chain(ty, res, true, span)
            }
            _ => out,
        }
    }

    fn is_function_or_optional(&self, t: TyId) -> bool {
        let t = self.sema.types.optional_inner(t).unwrap_or(t);
        matches!(self.kind(t), TyKind::Func { .. })
    }

    /// A call whose callee is a value of a function type.
    fn call_function_value(&mut self, ft: TyId, args: &[Arg], span: Span) -> Out {
        let TyKind::Func { params, ret, fails, .. } = self.kind(ft).clone() else {
            self.loose_args(args);
            if ft != ERROR && ft != NEVER {
                let shown = self.show(ft);
                self.err(
                    span,
                    codes::NO_FUNCTION,
                    format!("A value of type `{shown}` cannot be called."),
                    "",
                );
            }
            return Out::plain(ERROR);
        };
        if args.len() != params.len() {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                format!(
                    "This function takes {} argument(s), found {}.",
                    params.len(),
                    args.len()
                ),
                "",
            );
            return Out::plain(ret);
        }
        for (a, p) in args.iter().zip(&params) {
            if a.label.is_some() {
                self.err(
                    a.span,
                    codes::LABEL,
                    "A function value takes its arguments by position.".to_string(),
                    "Remove the label.",
                );
            }
            if a.inout {
                self.err(
                    a.span,
                    codes::INOUT_MARK,
                    "A function type cannot carry `inout`: remove the `&`.".to_string(),
                    "",
                );
            }
            self.expr_as(a.value, *p);
        }
        if fails != Fails::No && self.ctx == crate::cx::Ctx::Const {
            self.err(
                span,
                codes::CONST_RULE,
                "A constant or default may not call a failing function.".to_string(),
                "",
            );
        }
        let info = CallInfo {
            target: CallTarget::Value,
            args: args
                .iter()
                .map(|a| CallArg {
                    expr: a.value,
                    inout: false,
                })
                .collect(),
            ufcs: false,
            type_args: Vec::new(),
            fails,
        };
        Out::new(ret, Res::Call(Box::new(info)))
    }

    /// Whether a literal receiver of the core function `name` is a float: the function takes a
    /// float first and no integer, or it takes a float first and a literal argument is a float
    /// (`5.min(2.5)` is `min(5, 2.5)`, `[decide.literal-operands]`).
    fn float_literal_receiver(&mut self, name: &str, args: &[Arg]) -> bool {
        if !matches!(self.src.scopes[self.file.0 as usize].lookup(name), Lookup::None) {
            return false;
        }
        let Some(cands) = self.sema.core.fns.get(name).cloned() else {
            return false;
        };
        if !cands.iter().any(|&d| self.core_first_fits(d, F64)) {
            return false;
        }
        let float_arg = args
            .iter()
            .any(|a| self.is_literal_tree(a.value) && self.contains_float_literal(a.value));
        float_arg || !cands.iter().any(|&d| self.core_first_fits(d, INT))
    }

    #[allow(clippy::too_many_arguments)]
    fn call_member(
        &mut self,
        callee: ExprId,
        object: ExprId,
        name: &str,
        optional: bool,
        args: &[Arg],
        span: Span,
        exp: Option<TyId>,
    ) -> Out {
        let cspan = self.span(callee);
        match self.named(object) {
            Some(Named::Type(t)) => {
                self.record(callee, t, Res::Ctor);
                return match self.kind(t).clone() {
                    TyKind::Union(_) => self.make_case(t, name, args, span, true),
                    TyKind::Error => {
                        self.loose_args(args);
                        Out::plain(ERROR)
                    }
                    _ => {
                        self.loose_args(args);
                        let shown = self.show(t);
                        self.err(
                            cspan,
                            codes::NO_MEMBER,
                            format!("`{shown}.{name}(...)` is not a function or a union case."),
                            "",
                        );
                        Out::plain(ERROR)
                    }
                };
            }
            Some(Named::Qualifier(f)) => return self.call_qualified(callee, f, name, args, span, exp),
            None => {}
        }
        // A call on a value.
        let mut ot = self.expr(object, None);
        if ot == INT && self.is_literal_tree(object) && self.float_literal_receiver(name, args) {
            // `[decide.literal-operands]`: `4.sqrt()` has the receiver a float place needs.
            ot = self.expr(object, Some(F64));
        }
        if ot == ERROR || ot == NEVER {
            self.loose_args(args);
            self.record(callee, ERROR, Res::Callee);
            return Out::plain(ERROR);
        }
        let chain_in = self.info(object).is_some_and(|i| i.short);
        let short = optional || chain_in;
        let mut recv_tys: Vec<(TyId, bool)> = vec![(ot, false)];
        if let Some(inner) = self.sema.types.optional_inner(ot) {
            if short {
                recv_tys = vec![(inner, false)];
            } else if self.narrowable(object) {
                recv_tys.push((inner, true));
            }
        } else if optional {
            let shown = self.show(ot);
            self.loose_args(args);
            self.err(
                cspan,
                codes::NOT_OPTIONAL,
                format!("`?.` needs an optional, found `{shown}`."),
                "A value that is never `none` takes a plain `.`.",
            );
            return Out::plain(ERROR);
        }
        let base = recv_tys.last().map_or(ot, |x| x.0);
        // A builder value's lambda field is called as `<p>.<f>(<args>)` (`[value.holds-functions]`).
        if !short
            && let TyKind::Record(r) = self.kind(base).clone()
            && let Some(DeclInfo::Record { fields }) = self.sema.info(r).cloned()
            && fields
                .iter()
                .any(|f| f.name == name && self.is_function_or_optional(f.ty))
        {
            // An optional lambda field is called after the test that opens it (`[value.fields]`).
            let ft = self.expr(callee, None);
            let ft = self.open(callee, ft);
            return self.call_function_value(ft, args, span);
        }
        // `with` on a record or vector.
        if name == "with" && matches!(self.kind(base), TyKind::Record(_) | TyKind::Vec(_) | TyKind::VecF(_)) {
            if let TyKind::Record(d) = self.kind(base).clone()
                && let Some(by) =
                    crate::ctor::opaque_kit(self.sema.is_core(d), &crate::sema::decl_of(self.src, d).head().name)
            {
                let shown = self.show(base);
                self.loose_args(args);
                self.err(
                    span,
                    codes::KIT_OPAQUE,
                    format!("`{shown}` is opaque: it is {by}, and `.with` would write its fields."),
                    "Take one from where it is given; it has no fields to write.",
                );
                return Out::plain(ERROR);
            }
            self.record(callee, base, Res::Callee);
            if recv_tys.last().is_some_and(|x| x.1) {
                self.note_narrow(object);
            }
            let (ty, target) = self.with_call(object, base, args, span);
            let info = CallInfo {
                target,
                args: vec![CallArg {
                    expr: object,
                    inout: false,
                }],
                ufcs: true,
                type_args: Vec::new(),
                fails: Fails::No,
            };
            let out = Out::new(ty, Res::Call(Box::new(info)));
            return if short {
                self.wrap_chain(out.ty, out.res, true, span)
            } else {
                out
            };
        }
        // Your own function of that name shadows the core's.
        match self.src.scopes[self.file.0 as usize].lookup(name) {
            Lookup::One(d) => {
                if let Decl::Fn(_) = decl_of(self.src, d) {
                    return self.call_ufcs_user(callee, d, object, &recv_tys, short, args, span);
                }
                self.loose_args(args);
                self.err(cspan, codes::NO_FUNCTION, format!("`{name}` is not a function."), "");
                return Out::plain(ERROR);
            }
            Lookup::Clash => {
                self.loose_args(args);
                self.err(
                    cspan,
                    codes::CLASH,
                    format!("`{name}` comes from more than one source."),
                    "Write `<package>.<name>(...)`, or rename one with `as` in its `use`.",
                );
                return Out::plain(ERROR);
            }
            Lookup::None => {}
        }
        if name == "length" && matches!(self.kind(base), TyKind::String) {
            self.loose_args(args);
            self.err(
                cspan,
                codes::STRING_LENGTH,
                "A string has no `length`: say which unit you mean.".to_string(),
                "Use `<s>.chars.count` for code points or `<s>.units.count` for UTF-16 units.",
            );
            return Out::plain(ERROR);
        }
        if PROPERTY_NAMES.contains(&name) && self.has_property(base, name) {
            self.loose_args(args);
            let edits = if args.is_empty() {
                vec![wb_base::Edit {
                    range: wb_base::Span::new(cspan.end, span.end),
                    text: String::new(),
                }]
            } else {
                Vec::new()
            };
            self.err_edits(
                cspan,
                codes::PROPERTY_CALLED,
                format!("`{name}` is a property: write `<x>.{name}` without parentheses."),
                "Remove the parentheses.",
                edits,
                wb_base::Applicability::Safe,
            );
            return Out::plain(ERROR);
        }
        if let Some(cands) = self.sema.core.fns.get(name).cloned() {
            let (rt, opened) = self.pick_receiver(&cands, &recv_tys);
            if opened {
                self.note_narrow(object);
            }
            let recv = Receiver {
                expr: object,
                ty: rt,
                short,
            };
            return self.call_core(callee, &cands, name, Some(recv), args, span);
        }
        self.loose_args(args);
        if name == "length" && matches!(self.kind(base), TyKind::String) {
            self.err(
                cspan,
                codes::STRING_LENGTH,
                "A string has no `length`: say which unit you mean.".to_string(),
                "Use `<s>.chars.count` for code points or `<s>.units.count` for UTF-16 units.",
            );
        } else {
            let shown = self.show(base);
            // A method-style call of a name a used package exports but this file did not import
            // (the paper dogfood's `asBytes`): the tip names the import (`[call.ufcs]`).
            let tip = match self.used_export(name) {
                Some((q, _)) => {
                    format!("`{q}` exports it: write `{q}.{name}`, or import it with `use {q} {{ {name} }}`.")
                }
                None => String::new(),
            };
            self.err(
                cspan,
                codes::NO_FUNCTION,
                format!("No function `{name}` takes `{shown}` as its first argument."),
                &tip,
            );
        }
        Out::plain(ERROR)
    }

    fn has_property(&mut self, base: TyId, name: &str) -> bool {
        let k = self.kind(base).clone();
        matches!(
            (&k, name),
            (
                TyKind::List { .. } | TyKind::Bytes | TyKind::Map(..) | TyKind::Set(_),
                "count"
            ) | (TyKind::List { .. } | TyKind::Bytes, "first" | "last")
                | (TyKind::String, "chars" | "units" | "utf8")
                | (TyKind::Map(..), "keys" | "values")
                | (TyKind::Set(_), "items")
                | (TyKind::Char, "code" | "isSpace" | "isDigit")
                | (TyKind::Float(_), "isNan" | "isFinite")
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn call_ufcs_user(
        &mut self,
        callee: ExprId,
        d: DeclRef,
        object: ExprId,
        recv_tys: &[(TyId, bool)],
        short: bool,
        args: &[Arg],
        span: Span,
    ) -> Out {
        let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
            self.loose_args(args);
            return Out::plain(ERROR);
        };
        let name = decl_name(self.src, d).to_string();
        let fits = |cx: &mut Self, t: TyId| -> bool {
            let Some(p0) = sig.params.first() else { return false };
            let mut s = Subst::new(&sig.type_params);
            cx.unify(p0.ty, t, &mut s)
        };
        let mut chosen = None;
        for (t, opened) in recv_tys {
            if fits(self, *t) {
                chosen = Some((*t, *opened));
                break;
            }
        }
        let Some((rt, opened)) = chosen else {
            self.loose_args(args);
            let shown = self.show(recv_tys.last().map_or(ERROR, |x| x.0));
            let first = sig.params.first().map_or("nothing".to_string(), |p| self.show(p.ty));
            let cspan = self.span(callee);
            self.err(
                cspan,
                codes::NO_FUNCTION,
                format!("`{name}` takes `{first}` as its first parameter, not `{shown}`."),
                "A call on a value passes it as the first argument.",
            );
            return Out::plain(ERROR);
        };
        if opened {
            self.note_narrow(object);
        }
        if sig.params.first().is_some_and(|p| p.inout) {
            self.loose_args(args);
            let cspan = self.span(callee);
            self.err(
                cspan,
                codes::INOUT_MARK,
                format!("`{name}` changes its first parameter, so it cannot be called on a value."),
                &format!("Write `{name}(&<value>, ...)`; only the changing functions of lists, maps and sets (`push`, `insert`, ...) are called on the `var`."),
            );
            return Out::plain(ERROR);
        }
        let recv = Receiver {
            expr: object,
            ty: rt,
            short,
        };
        self.call_user_fn(callee, d, Some(recv), args, span)
    }

    fn call_qualified(
        &mut self,
        callee: ExprId,
        f: FileId,
        name: &str,
        args: &[Arg],
        span: Span,
        exp: Option<TyId>,
    ) -> Out {
        let cspan = self.span(callee);
        if f == self.sema.core_file {
            if let Some(cands) = self.sema.core.fns.get(name).cloned() {
                return self.call_core(callee, &cands, name, None, args, span);
            }
            if numeric_type(name).is_some() || matches!(name, "List" | "unwrap") {
                return self.call_named_builtin(callee, name, args, span, exp);
            }
            // The kit's records (`core.Report(...)`).
            if let Some(d) = exported(&self.src.files, &self.src.scopes, self.file, f, name)
                && crate::scope::is_type_decl(decl_of(self.src, d))
            {
                return self.call_decl(callee, d, name, args, span, cspan);
            }
            self.loose_args(args);
            self.err(
                cspan,
                codes::UNKNOWN_NAME,
                format!("The core has no function `{name}`."),
                "",
            );
            return Out::plain(ERROR);
        }
        match exported(&self.src.files, &self.src.scopes, self.file, f, name) {
            Some(d) => self.call_decl(callee, d, name, args, span, cspan),
            None => {
                self.loose_args(args);
                let (msg, tip) = self.unexported(f, name);
                self.err(cspan, codes::UNKNOWN_NAME, msg, &tip);
                Out::plain(ERROR)
            }
        }
    }

    fn call_named_builtin(&mut self, callee: ExprId, name: &str, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        if let Some(t) = numeric_type(name) {
            self.record(callee, t, Res::Ctor);
            return self.convert_call(t, args, span);
        }
        let out = if name == "List" {
            self.list_ctor(args, span, exp)
        } else {
            self.unwrap_call(args, span)
        };
        self.record(callee, out.ty, Res::Ctor);
        out
    }
}

/// `int`, `u8`, ...: a number type written as a conversion.
fn numeric_type(name: &str) -> Option<TyId> {
    Some(match name {
        "int" => INT,
        "u8" => U8,
        "u16" => U16,
        "i16" => I16,
        "u32" => U32,
        "i64" => I64,
        "u64" => U64,
        "f64" => F64,
        "f32" => F32,
        _ => return None,
    })
}
