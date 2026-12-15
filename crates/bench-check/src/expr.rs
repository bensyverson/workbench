//! Expressions: the dispatcher, literals, names, strings, collections and branches.

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::scope::Lookup;
use crate::sema::{decl_name, decl_of};
use crate::ty::*;
use bench_syntax::ast::*;

/// What one expression rule gives back: the type and what it resolved to. `short` marks a link
/// of a `?.` chain.
pub(crate) struct Out {
    pub ty: TyId,
    pub res: Res,
    pub short: bool,
}

impl Out {
    pub fn new(ty: TyId, res: Res) -> Out {
        Out { ty, res, short: false }
    }
    pub fn plain(ty: TyId) -> Out {
        Out::new(ty, Res::None)
    }
}

fn strip_optional(cx: &Cx, exp: Option<TyId>) -> Option<TyId> {
    let t = exp?;
    Some(cx.sema.types.optional_inner(t).unwrap_or(t))
}

impl Cx<'_> {
    /// Checks `e`, with `exp` the type its place gives it when it has one, records and returns
    /// its type. The caller decides whether the type is acceptable (`coerce`).
    pub fn expr(&mut self, e: ExprId, exp: Option<TyId>) -> TyId {
        if self.nest >= crate::cx::MAX_NEST {
            let span = self.span(e);
            self.err(
                span,
                codes::TOO_DEEP,
                "This is nested more than 150 levels deep.".to_string(),
                "Split it into several `let`s or functions.",
            );
            self.record(e, ERROR, Res::None);
            return ERROR;
        }
        self.nest += 1;
        let t = self.expr_inner(e, exp);
        self.nest -= 1;
        t
    }

    fn expr_inner(&mut self, e: ExprId, exp: Option<TyId>) -> TyId {
        let ast = self.ast();
        let span = ast[e].span;
        let out = match &ast[e].kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::Char(_)
            | ExprKind::String(_)
                if self.entry_place(exp).is_some() =>
            {
                Out::plain(self.entry_literal(e, exp))
            }
            ExprKind::Int { value, raw } => match self.range_literal(e, *value, raw, exp) {
                Some(t) => Out::plain(t),
                None => self.int_literal(*value, raw, span, exp),
            },
            ExprKind::Float { value, raw } => match self.range_literal(e, *value, raw, exp) {
                Some(t) => Out::plain(t),
                None => self.float_literal(*value, raw, span, exp),
            },
            ExprKind::String(parts) => self.string_literal(parts),
            ExprKind::Char(c) => Out::plain(if c.is_some() { CHAR } else { ERROR }),
            ExprKind::Bool(_) => Out::plain(BOOL),
            ExprKind::None => self.none_literal(span, exp),
            ExprKind::Ident(name) => self.ident(e, name, span, exp),
            ExprKind::Dot { name, args } => self.dot_expr(e, name, args.as_deref(), span, exp),
            ExprKind::AnonRecord(args) => self.anon_record(args, span, exp),
            ExprKind::List(items) => self.list_literal(items, span, exp),
            ExprKind::Map(items) => self.map_literal(items, span, exp),
            ExprKind::Collection(t) => {
                let ty = self.resolve_type(*t);
                Out::plain(ty)
            }
            ExprKind::Tuple(items) => self.tuple_literal(items, exp),
            ExprKind::Paren(inner) => Out::plain(self.expr(*inner, exp)),
            ExprKind::Lambda { params, ret, body } => self.lambda_expr(e, params, *ret, *body, span, exp, false),
            ExprKind::Unary { op, operand } => self.unary(*op, *operand, span, exp),
            ExprKind::Try(inner) => self.try_expr(*inner, span, exp),
            ExprKind::Binary { op, left, right } => self.binary(*op, *left, *right, span, exp),
            ExprKind::Is { operand, pattern } => self.is_expr(*operand, *pattern),
            ExprKind::Member { object, name, optional } => self.member(e, *object, name, *optional, span),
            ExprKind::Call { callee, args } => self.call(e, *callee, args, span, exp),
            ExprKind::Index { object, index, default } => match self.page_index(e, *object, *index, *default) {
                Some(o) => o,
                None => self.index_expr(*object, *index, *default, span),
            },
            ExprKind::Fail(arg) => self.fail_expr(*arg, span),
            ExprKind::IfExpr { cond, then, otherwise } => self.if_expr(*cond, *then, *otherwise, exp),
            ExprKind::MatchExpr { subject, arms } => self.match_expr(*subject, arms, span, exp),
            ExprKind::Bounds { lo, hi } => {
                self.err(
                    span,
                    codes::BAD_OPERAND,
                    "`lo...hi` is only the value of `param`'s `in:` label.".to_string(),
                    "Write `param(<value>, in: <lo>...<hi>)`.",
                );
                self.expr(*lo, None);
                self.expr(*hi, None);
                Out::plain(ERROR)
            }
            ExprKind::Range { start, end } => {
                self.err(
                    span,
                    codes::BAD_OPERAND,
                    "A range `..<` is only the source of a `for`.".to_string(),
                    "Write `for <i> in <a> ..< <b> { ... }`.",
                );
                self.expr(*start, None);
                self.expr(*end, None);
                Out::plain(ERROR)
            }
        };
        // An expression's type is its base; the range it still has is kept beside it.
        let ty = self.sema.types.decay(out.ty);
        if ty != out.ty {
            self.note_range(e, out.ty);
        }
        self.sema.set_expr(
            self.file,
            e,
            ExprInfo {
                ty,
                res: out.res,
                short: out.short,
            },
        );
        ty
    }

    /// `expr`, then require the result to fit `want`. Gives `want` when it fits (the place's
    /// type), and the expression's own type when it does not.
    pub fn expr_as(&mut self, e: ExprId, want: TyId) -> TyId {
        let t = self.expr(e, Some(want));
        if self.coerce(e, t, want) { want } else { t }
    }

    // ---- literals ----

    fn int_literal(&mut self, value: f64, raw: &str, span: wb_base::Span, exp: Option<TyId>) -> Out {
        let target = strip_optional(self, exp);
        let ty = match target.map(|t| self.kind(t).clone()) {
            Some(TyKind::Int(i)) => {
                let exact = bench_syntax::lexer::int_value(raw, value);
                if !(value.fract() == 0.0 && (i.min()..=i.max()).contains(&exact)) {
                    self.err(
                        span,
                        codes::LITERAL_RANGE,
                        format!("`{raw}` does not fit `{}` ({} to {}).", i.name(), i.min(), i.max()),
                        "Use a value in range, or a type that holds it.",
                    );
                }
                target.unwrap_or(INT)
            }
            Some(TyKind::Float(f)) => {
                let exact = match f {
                    FloatTy::F64 => value.abs() <= 9007199254740992.0,
                    FloatTy::F32 => f64::from(value as f32) == value,
                };
                if !exact {
                    self.err(
                        span,
                        codes::LITERAL_RANGE,
                        format!(
                            "`{raw}` is not exactly representable as `{}`.",
                            if f == FloatTy::F64 { "f64" } else { "f32" }
                        ),
                        "An integer literal in a float place must be exact; write it as a float or convert a value.",
                    );
                }
                target.unwrap_or(F64)
            }
            _ => {
                if !(INT_MIN..=INT_MAX).contains(&value) {
                    self.err(
                        span,
                        codes::LITERAL_RANGE,
                        format!("`{raw}` does not fit `int`."),
                        "Give it a place that says its type, such as `let x: u32 = ...`.",
                    );
                }
                INT
            }
        };
        Out::plain(ty)
    }

    fn float_literal(&mut self, _value: f64, raw: &str, span: wb_base::Span, exp: Option<TyId>) -> Out {
        let target = strip_optional(self, exp);
        let ty = match target.map(|t| self.kind(t).clone()) {
            Some(TyKind::Float(_)) => target.unwrap_or(F64),
            Some(TyKind::Int(_)) => {
                self.err(
                    span,
                    codes::LITERAL_RANGE,
                    format!("The float literal `{raw}` does not fit an integer place."),
                    "A float literal fits only `f64` and `f32`; write a whole number, or convert with `int(...)`.",
                );
                target.unwrap_or(INT)
            }
            _ => F64,
        };
        Out::plain(ty)
    }

    fn none_literal(&mut self, span: wb_base::Span, exp: Option<TyId>) -> Out {
        match exp {
            Some(t) if matches!(self.kind(t), TyKind::Optional(_)) => Out::plain(t),
            Some(t) if t != ERROR && !self.sema.types.has_param(t) => {
                let shown = self.show(t);
                self.err(
                    span,
                    codes::MISMATCH,
                    format!("Expected `{shown}`, found `none`."),
                    "Only an optional (`<T>?`) can be `none`.",
                );
                Out::plain(ERROR)
            }
            Some(t) if t == ERROR => Out::plain(ERROR),
            _ => {
                self.err(
                    span,
                    codes::NEEDS_TYPE,
                    "`none` needs a place that says its type.".to_string(),
                    "Write the type: `let <x>: <T>? = none`.",
                );
                Out::plain(ERROR)
            }
        }
    }

    // ---- strings ----

    fn string_literal(&mut self, parts: &[StringPart]) -> Out {
        for p in parts {
            let StringPart::Interp { span, expr, format } = p else {
                continue;
            };
            let t = self.expr(*expr, None);
            let t = self.open(*expr, t);
            self.interp_type(*span, t, format.as_deref());
        }
        Out::plain(STRING)
    }

    fn interp_type(&mut self, span: wb_base::Span, t: TyId, format: Option<&str>) {
        // The kit's `view` package keeps a gesture's record or value as the text it prints (a
        // generic gesture function cannot name its type), so it alone may print a type parameter.
        if matches!(self.kind(t), TyKind::Param(_))
            && self.src.files[self.file.0 as usize].pkg.as_deref() == Some("view")
        {
            return;
        }
        let ok = matches!(
            self.kind(t),
            TyKind::Int(_)
                | TyKind::Float(_)
                | TyKind::String
                | TyKind::Char
                | TyKind::Bool
                | TyKind::Enum(_)
                | TyKind::NameKind(_)
                | TyKind::TypedName(..)
                | TyKind::NameValue(_)
                | TyKind::Path(_)
                | TyKind::Control(_)
                | TyKind::Error
                | TyKind::Never
        );
        if let TyKind::Record(d) = self.kind(t).clone()
            && crate::ctor::opaque_kit(
                self.sema.is_core(d),
                &crate::sema::decl_of(self.src, d).head().name.clone(),
            )
            .is_some()
        {
            let shown = self.show(t);
            self.err(
                span,
                codes::KIT_OPAQUE,
                format!("`{shown}` is opaque: it cannot be put in a string."),
                "A kit value is passed on or compared; it has no text.",
            );
            return;
        }
        if !ok {
            let shown = self.show(t);
            let tip = if self.sema.types.optional_inner(t).is_some() {
                "It may be `none`: use `??` to give a fallback, or test it first."
            } else if matches!(self.kind(t), TyKind::Param(_)) {
                "A type parameter can only be moved and compared."
            } else {
                "`{...}` prints numbers, `String`, `Char`, `bool` and enum members; build the text yourself, for example with `.join(\", \")`."
            };
            self.err(
                span,
                codes::INTERP_TYPE,
                format!("A value of type `{shown}` cannot be put in a string."),
                tip,
            );
            return;
        }
        if let Some(f) = format
            && !self.sema.types.is_numeric(t)
            && t != ERROR
        {
            self.err(
                span,
                codes::INTERP_TYPE,
                format!("The format `:{f}` is for numbers."),
                "Remove the format, or convert the value to a number.",
            );
        } else if let Some(f) = format
            && let Some(w) = crate::Format::parse(f).hex_too_wide()
        {
            self.err(
                span,
                codes::INTERP_TYPE,
                format!(
                    "The format `:{f}` pads to {w} digits: use 1 to {}.",
                    crate::MAX_HEX_WIDTH
                ),
                "Pad to at most 16 digits.",
            );
        } else if let Some(f) = format
            && crate::Format::parse(f).hex.is_some()
            && matches!(self.kind(t), TyKind::Float(_))
        {
            self.err(
                span,
                codes::INTERP_TYPE,
                format!("The format `:{f}` prints integers in hexadecimal."),
                "Use a decimal format, or convert the value to an integer.",
            );
        } else if let Some(f) = format
            && let Some(n) = crate::Format::parse(f).too_many_decimals()
        {
            let shown = if n == usize::MAX {
                f.to_string()
            } else {
                format!(".{n}")
            };
            self.err(
                span,
                codes::INTERP_TYPE,
                format!(
                    "The format `:{f}` asks for too many decimal places: `{shown}` takes 0 to {} places, as `toFixed`.",
                    crate::MAX_DECIMALS
                ),
                "Use at most 100 places.",
            );
        }
    }

    // ---- names ----

    fn ident(&mut self, e: ExprId, name: &str, span: wb_base::Span, exp: Option<TyId>) -> Out {
        if let Some((kind, place)) = self.name_place(name, exp) {
            return self.name_use(name, span, kind, place);
        }
        if let Some(id) = self.find_local(name) {
            self.use_local(id);
            let ty = self.locals[id.0 as usize].ty;
            return Out::new(ty, Res::Local(id));
        }
        if let Some((block, views)) = self.sema.page_views.clone()
            && views.iter().any(|v| v == name)
        {
            let ty = self.sema.types.intern(TyKind::Handle(Handle::Pane));
            let info = HandleInfo {
                part: block,
                kind: HandleKind::View,
                port: name.to_string(),
                name: None,
                field: None,
            };
            return Out::new(ty, Res::Handle(Box::new(info)));
        }
        match self.src.scopes[self.file.0 as usize].lookup(name) {
            Lookup::One(d) => return self.decl_value(d, name, span, exp),
            Lookup::Clash => {
                self.err(
                    span,
                    codes::CLASH,
                    format!("`{name}` comes from more than one source."),
                    "Write `<package>.<name>`, or rename one with `as` in its `use`.",
                );
                return Out::plain(ERROR);
            }
            Lookup::None => {}
        }
        if let Some(&d) = self.sema.core.consts.get(name) {
            let ty = self.const_ty(d);
            return Out::new(ty, Res::Const(d));
        }
        if let Some(cands) = self.sema.core.fns.get(name).cloned() {
            return self.core_fn_value(&cands, name, span, exp);
        }
        let _ = e;
        if self.src.scopes[self.file.0 as usize].qualifiers.contains_key(name) {
            self.err(
                span,
                codes::UNKNOWN_NAME,
                format!("`{name}` is a file or package, not a value."),
                &format!("Reach a name in it as `{name}.<name>`."),
            );
        } else {
            self.report_unknown_name(span, name);
        }
        Out::plain(ERROR)
    }

    /// An unknown name. When a file this one uses exports it, the tip says so and the fix adds it to
    /// that `use`'s braces, or writes a `use` line beside it; the fix serves every use of the name,
    /// so the name is reported once per file.
    pub(crate) fn report_unknown_name(&mut self, span: wb_base::Span, name: &str) {
        let message = format!("`{name}` is not defined here.");
        let mut tip = "Declare it with `let`, `fn` or another declaration, or import it with `use`.".to_string();
        let mut edits = Vec::new();
        // A name a builder chain in this file declares: the tip says which Program declared it,
        // that only its lambdas can name it, and the parameter pattern (2026-12-14 dmg dogfood).
        if let Some(t) = self.program_declared_tip(name) {
            self.err(span, codes::UNKNOWN_NAME, message, &t);
            return;
        }
        // A Control the `ui` block declares, spelled nearly (`[ui.names]`).
        let controls: Vec<String> = self.src.files[self.file.0 as usize]
            .parsed
            .file
            .decls
            .iter()
            .flat_map(|d| match d {
                Decl::Ui { entries, .. } => entries
                    .iter()
                    .filter_map(|e| match e {
                        UiEntry::Control { head, .. } => Some(head.name.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .collect();
        if let Some(best) = controls.iter().min_by_key(|c| crate::chain::distance(name, c))
            && crate::chain::distance(name, best) <= 2.max(best.len() / 3)
        {
            tip = crate::chain::nearest_tip(name, &controls);
        }
        if let Some((q, f)) = self.used_export(name) {
            tip = format!("`{q}` exports it: write `{q}.{name}`, or import it with `use <package> {{ {name} }}`.");
            edits = self.import_edits(f, name);
        }
        if !edits.is_empty()
            && self.sema.diags.iter().any(|d| {
                d.file == self.file && d.diagnostic.code == codes::UNKNOWN_NAME && d.diagnostic.message == message
            })
        {
            return;
        }
        if edits.is_empty() {
            self.err(span, codes::UNKNOWN_NAME, message, &tip);
        } else {
            self.err_edits(
                span,
                codes::UNKNOWN_NAME,
                message,
                &tip,
                edits,
                wb_base::Applicability::Suggested,
            );
        }
    }

    /// The tip when a Program of this file declares `name`: which Program declared it, that only
    /// its chain's lambdas can name it, and that a helper takes it as a parameter of the kind.
    /// `None` when no Program of this file declares it. The on-demand `check_decl` is what
    /// `part_names` does; the `checked` flag cuts any cycle.
    fn program_declared_tip(&mut self, name: &str) -> Option<String> {
        let count = self.src.files[self.file.0 as usize].parsed.file.decls.len();
        let mut programs: Vec<String> = Vec::new();
        let mut kinds: Vec<String> = Vec::new();
        for i in 0..count {
            let d = DeclRef {
                file: self.file,
                index: i as u32,
            };
            if !matches!(decl_of(self.src, d), Decl::Const { .. }) {
                continue;
            }
            crate::decls::check_decl(self.src, self.sema, d);
            if let Some(names) = self.sema.program_names.get(&d).cloned()
                && let Some((k, _)) = names.iter().find(|(_, m)| m == name)
            {
                let p = decl_name(self.src, d).to_string();
                if !programs.contains(&p) {
                    programs.push(p);
                }
                let shown = self.show(*k);
                if !kinds.contains(&shown) {
                    kinds.push(shown);
                }
            }
        }
        if programs.is_empty() {
            return None;
        }
        let list = |v: &[String]| -> String { v.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(", ") };
        let (who, chains) = if programs.len() == 1 {
            (
                format!("The Program {} in this file declares it.", list(&programs)),
                "that chain's lambdas",
            )
        } else {
            (
                format!("The Programs {} in this file declare it.", list(&programs)),
                "those chains' lambdas",
            )
        };
        Some(format!(
            "{who} Only {chains} can name it: a helper takes it as a parameter of kind {}, and the chain passes the name in.",
            list(&kinds)
        ))
    }

    /// A name a package this file `use`s exports: the qualifier, and a file of that package the
    /// name is exported from. The unknown-name tip and the A010 tip of a method-style call both read it.
    pub(crate) fn used_export(&self, name: &str) -> Option<(&str, FileId)> {
        let scope = &self.src.scopes[self.file.0 as usize];
        scope.qualifiers.iter().find_map(|(q, files)| {
            files
                .iter()
                .copied()
                .find(|f| crate::scope::exported(&self.src.files, &self.src.scopes, self.file, *f, name).is_some())
                .map(|f| (q.as_str(), f))
        })
    }

    /// The edit that imports `name` from `target`: into the braces of a `use` of it, else a new `use` line
    /// after the first one that reaches it.
    fn import_edits(&self, target: FileId, name: &str) -> Vec<wb_base::Edit> {
        crate::typeres::import_edits(self.src, self.file, target, name)
    }

    pub fn const_ty(&mut self, d: DeclRef) -> TyId {
        self.sema.note_dep(self.decl, d);
        match self.sema.info(d) {
            Some(DeclInfo::Const { ty }) => *ty,
            _ => ERROR,
        }
    }

    /// A declaration named as a value: a constant or a function.
    pub fn decl_value(&mut self, d: DeclRef, name: &str, span: wb_base::Span, exp: Option<TyId>) -> Out {
        match crate::sema::decl_of(self.src, d) {
            Decl::Const { .. } | Decl::File { .. } => {
                let ty = self.const_ty(d);
                Out::new(ty, Res::Const(d))
            }
            Decl::Fn(_) => {
                self.sema.note_dep(self.decl, d);
                self.fn_value(d, name, span, exp)
            }
            Decl::Ui { .. } => {
                let controls = crate::modui::controls_of(self.src, self.sema, d);
                match controls.iter().find(|(n, _)| n == name) {
                    Some((_, ty)) => Out::new(*ty, Res::Control(d)),
                    None => Out::plain(ERROR),
                }
            }
            _ => {
                self.err(
                    span,
                    codes::UNKNOWN_NAME,
                    format!("`{name}` is a type, not a value."),
                    "Make one by calling it: `{name}(...)`.",
                );
                Out::plain(ERROR)
            }
        }
    }

    fn fn_value(&mut self, d: DeclRef, name: &str, span: wb_base::Span, _exp: Option<TyId>) -> Out {
        let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
            return Out::plain(ERROR);
        };
        if !sig.type_params.is_empty() {
            self.err(
                span,
                codes::FN_VALUE,
                format!("`{name}` is generic and cannot be passed by name."),
                "Wrap it in a lambda: `(<x>) => {name}(<x>)`.",
            );
            return Out::plain(ERROR);
        }
        if sig.params.iter().any(|p| p.inout) {
            self.err(
                span,
                codes::FN_VALUE,
                format!("`{name}` has an `inout` parameter, which a function type cannot carry."),
                "Call it directly.",
            );
            return Out::plain(ERROR);
        }
        let ps: Vec<TyId> = sig.params.iter().map(|p| p.ty).collect();
        let ty = self.sema.types.func(ps, sig.ret, sig.fails);
        Out::new(ty, Res::Func(d))
    }

    fn core_fn_value(&mut self, cands: &[DeclRef], name: &str, span: wb_base::Span, exp: Option<TyId>) -> Out {
        if let Some(t) = exp
            && let TyKind::Func { params, .. } = self.kind(t).clone()
        {
            for &d in cands {
                let Some(DeclInfo::Fn(sig)) = self.sema.info(d).cloned() else {
                    continue;
                };
                let ps: Vec<TyId> = sig.params.iter().map(|p| p.ty).collect();
                if sig.type_params.is_empty() && ps == params {
                    let ty = self.sema.types.func(ps, sig.ret, sig.fails);
                    return Out::new(ty, Res::CoreFn(d));
                }
            }
        }
        self.err(
            span,
            codes::FN_VALUE,
            format!("`{name}` is overloaded: the place must say which type is meant."),
            "Wrap it in a lambda, or pass it where the parameter's type is known, as in `<xs>.map(abs)`.",
        );
        Out::plain(ERROR)
    }

    // ---- collections ----

    fn tuple_literal(&mut self, items: &[ExprId], exp: Option<TyId>) -> Out {
        let exps: Vec<Option<TyId>> = match exp.map(|t| self.kind(t).clone()) {
            Some(TyKind::Tuple(ts)) if ts.len() == items.len() => ts.into_iter().map(Some).collect(),
            _ => items.iter().map(|_| None).collect(),
        };
        let mut tys = Vec::new();
        for (i, it) in items.iter().enumerate() {
            let t = self.expr(*it, exps[i]);
            // A bare part or handle in a place that takes one picks it (`[wb.bare-handles]`).
            if let Some(x) = exps[i]
                && !self.assignable(t, x)
                && let Some(took) = self.coerce_handle(*it, t, x)
            {
                tys.push(if took { x } else { ERROR });
                continue;
            }
            // A component that fits a typed place keeps that place's type.
            let t = match exps[i] {
                Some(x) if self.assignable(t, x) && self.sema.types.optional_inner(x).is_some() => x,
                _ => t,
            };
            tys.push(t);
        }
        if tys.contains(&ERROR) {
            return Out::plain(ERROR);
        }
        if tys.iter().any(|t| self.is_func(*t)) {
            let span = items.first().map_or(wb_base::Span::new(0, 0), |i| self.span(*i));
            self.func_stored_here(span);
            return Out::plain(ERROR);
        }
        Out::plain(self.sema.types.tuple(tys))
    }

    fn list_literal(&mut self, items: &[ExprId], span: wb_base::Span, exp: Option<TyId>) -> Out {
        let target = strip_optional(self, exp);
        let tk = target.map(|t| self.kind(t).clone());
        if items.is_empty() {
            return match (target, tk) {
                (Some(t), Some(TyKind::List { .. })) | (Some(t), Some(TyKind::Map(..))) => Out::plain(t),
                (Some(t), Some(TyKind::Set(_))) => {
                    let shown = self.show(t);
                    self.err(
                        span,
                        codes::MISMATCH,
                        format!("Expected `{shown}`, found a list."),
                        "Make a set with `Set(<list>)` or `Set<T>()`.",
                    );
                    Out::plain(ERROR)
                }
                _ => {
                    self.err(
                        span,
                        codes::NEEDS_TYPE,
                        "`[]` needs a place that says its type.".to_string(),
                        "Write `[<T>]()`, or declare the type: `var <xs>: [<T>] = []`.",
                    );
                    Out::plain(ERROR)
                }
            };
        }
        let (elem_exp, max) = match tk {
            Some(TyKind::List { elem, max }) => (Some(elem), max),
            _ => (None, None),
        };
        let elem = self.join_exprs(items, elem_exp);
        if elem == ERROR {
            return Out::plain(ERROR);
        }
        if self.is_func(elem) {
            self.func_stored_here(span);
            return Out::plain(ERROR);
        }
        if let Some(m) = max
            && items.len() as u64 > m
        {
            self.err(
                span,
                codes::CAPACITY,
                format!("This list has {} items but its place allows at most {m}.", items.len()),
                "Raise the `max`, or write fewer items.",
            );
        }
        let ty = match (target, elem_exp) {
            (Some(t), Some(_)) if elem == elem_exp.unwrap_or(ERROR) => t,
            _ => self.sema.types.list(elem),
        };
        Out::plain(ty)
    }

    fn map_literal(&mut self, items: &[(ExprId, ExprId)], span: wb_base::Span, exp: Option<TyId>) -> Out {
        let target = strip_optional(self, exp);
        let (kexp, vexp, max) = match target.map(|t| self.kind(t).clone()) {
            Some(TyKind::Map(k, v, max)) => (Some(k), Some(v), max),
            _ => (None, None, None),
        };
        if let Some(m) = max
            && items.len() as u64 > m
        {
            self.err(
                span,
                codes::CAPACITY,
                format!("This map has {} entries but its place allows at most {m}.", items.len()),
                "Raise the `max`, or write fewer entries.",
            );
        }
        let keys: Vec<ExprId> = items.iter().map(|(k, _)| *k).collect();
        let vals: Vec<ExprId> = items.iter().map(|(_, v)| *v).collect();
        let k = self.join_exprs(&keys, kexp);
        let v = self.join_exprs(&vals, vexp);
        self.refuse_duplicate_keys(&keys);
        if k == ERROR || v == ERROR {
            return Out::plain(ERROR);
        }
        if self.is_func(k) || self.is_func(v) {
            self.func_stored_here(span);
            return Out::plain(ERROR);
        }
        match (target, kexp, vexp) {
            (Some(t), Some(ke), Some(ve)) if ke == k && ve == v => Out::plain(t),
            _ => Out::plain(self.sema.types.map(k, v)),
        }
    }

    /// The same constant key twice in one map literal (`[decide.map-duplicate-keys]`): literals,
    /// enum members and constants by name.
    fn refuse_duplicate_keys(&mut self, keys: &[ExprId]) {
        let mut seen: Vec<String> = Vec::new();
        for &k in keys {
            let Some(id) = self.constant_key(k) else { continue };
            if seen.contains(&id) {
                let span = self.span(k);
                self.err(
                    span,
                    codes::DUPLICATE_KEY,
                    "This key is already in the map literal.".to_string(),
                    "Remove one of the entries, or give it another key.",
                );
            } else {
                seen.push(id);
            }
        }
    }

    /// An identity for a key that is a constant, so two equal ones can be told apart from two
    /// that merely look alike.
    fn constant_key(&self, k: ExprId) -> Option<String> {
        if let Some(Res::EnumMember { decl, index }) = self.info(k).map(|i| &i.res) {
            // `.red` and `Color.red` are one key.
            return Some(format!("e{}:{}:{index}", decl.file.0, decl.index));
        }
        match &self.ast()[k].kind {
            ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => {
                let v = if *value == 0.0 { 0.0 } else { *value };
                Some(format!("n{}", v.to_bits()))
            }
            ExprKind::String(parts) => {
                let mut text = String::new();
                for p in parts {
                    match p {
                        StringPart::Text { value, .. } => text.push_str(value),
                        _ => return None,
                    }
                }
                Some(format!("s{text}"))
            }
            ExprKind::Char(Some(c)) => Some(format!("c{c}")),
            ExprKind::Bool(b) => Some(format!("b{b}")),
            ExprKind::Dot { name, args: None } => Some(format!("d{name}")),
            ExprKind::Paren(inner) => self.constant_key(*inner),
            ExprKind::Ident(_) => match self.info(k).map(|i| &i.res) {
                Some(Res::Const(d)) => Some(format!("k{}:{}", d.file.0, d.index)),
                _ => None,
            },
            _ => None,
        }
    }

    /// The type that several expressions (list items, the arms of an `if` or `match`) share.
    /// With `exp`, every one is checked against it. Without, the typed ones decide, and the
    /// literals and empties take their type (`[1, 2.5]` is `[f64]`); two different types are
    /// refused (`[decide.inference]`).
    pub fn join_exprs(&mut self, es: &[ExprId], exp: Option<TyId>) -> TyId {
        self.join_scoped(es, &[], exp)
    }

    /// `expr` for the `i`th of several expressions that each see their own names (`match` arms).
    fn expr_in(&mut self, scopes: &[Vec<(String, LocalId)>], i: usize, e: ExprId, exp: Option<TyId>) -> TyId {
        match scopes.get(i) {
            Some(names) => {
                self.push_frame_with(names.clone());
                let t = self.expr(e, exp);
                self.pop_frame();
                t
            }
            None => self.expr(e, exp),
        }
    }

    /// `join_exprs` where the `i`th expression sees the names `scopes[i]` holds.
    pub fn join_scoped(&mut self, es: &[ExprId], scopes: &[Vec<(String, LocalId)>], exp: Option<TyId>) -> TyId {
        self.join_at(es, scopes, exp, false)
    }

    /// `join_scoped` for the branches of an `if` or a `match` expression: in a lambda whose return
    /// may give `none` (`[typed.declaring-field]`), a branch that is a bare `none` gives nothing,
    /// and the join widens to the optional.
    pub(crate) fn join_branches(
        &mut self,
        es: &[ExprId],
        scopes: &[Vec<(String, LocalId)>],
        exp: Option<TyId>,
    ) -> TyId {
        self.join_at(es, scopes, exp, true)
    }

    fn join_at(&mut self, es: &[ExprId], scopes: &[Vec<(String, LocalId)>], exp: Option<TyId>, branches: bool) -> TyId {
        if let Some(t) = exp
            && !self.sema.types.has_param(t)
        {
            let mut ok = true;
            for (i, e) in es.iter().enumerate() {
                let at = self.expr_in(scopes, i, *e, Some(t));
                if !self.coerce(*e, at, t) {
                    ok = false;
                }
            }
            return if ok { t } else { ERROR };
        }
        let mut joined: Option<TyId> = None;
        let mut bad = false;
        for (i, e) in es.iter().enumerate() {
            if self.is_waiting(*e) {
                continue;
            }
            let t = self.expr_in(scopes, i, *e, None);
            if t == NEVER || t == ERROR {
                if t == ERROR {
                    bad = true;
                }
                continue;
            }
            match joined {
                None => joined = Some(t),
                Some(j) if j == t => {}
                Some(j) if self.assignable(t, j) => {}
                Some(j) if self.assignable(j, t) => joined = Some(t),
                Some(j) => {
                    let span = self.span(*e);
                    self.mismatch(span, j, t);
                    bad = true;
                }
            }
        }
        let place = joined.or_else(|| {
            if es.iter().any(|e| self.contains_float_literal(*e)) {
                Some(F64)
            } else {
                None
            }
        });
        // A bare `none` branch of an `if` or `match` in a lambda whose return may give `none` takes
        // the place made optional: it gives nothing, and the join widens to the optional.
        let maybe = if branches { self.cur_giving_maybe() } else { None };
        for (i, e) in es.iter().enumerate() {
            if self.is_waiting(*e) {
                let bare_none = matches!(self.ast()[*e].kind, ExprKind::None);
                let at = match (place, maybe) {
                    (Some(p), Some(_)) if bare_none => self.sema.types.optional(p).or(place),
                    _ => place,
                };
                let t = self.expr_in(scopes, i, *e, at);
                if t == ERROR {
                    bad = true;
                    continue;
                }
                match joined {
                    None => joined = Some(t),
                    Some(j) if self.assignable(t, j) => {}
                    Some(j) if at != place && self.assignable(j, t) => joined = Some(t),
                    Some(j) => {
                        let span = self.span(*e);
                        self.mismatch(span, j, t);
                        bad = true;
                    }
                }
            }
        }
        if bad {
            return ERROR;
        }
        joined.unwrap_or(NEVER)
    }

    pub(crate) fn is_func(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Func { .. })
    }

    pub(crate) fn func_stored_here(&mut self, span: wb_base::Span) {
        self.err(
            span,
            codes::FN_VALUE,
            "A function cannot be stored in a record, list, map, set, tuple or optional, or returned.".to_string(),
            "Keep an id or an enum case instead, and write a function that does the matching.",
        );
    }

    pub(crate) fn contains_float_literal(&self, e: ExprId) -> bool {
        match &self.ast()[e].kind {
            ExprKind::Float { .. } => true,
            ExprKind::Paren(i) | ExprKind::Unary { operand: i, .. } => self.contains_float_literal(*i),
            ExprKind::Binary { left, right, .. } => {
                self.contains_float_literal(*left) || self.contains_float_literal(*right)
            }
            _ => false,
        }
    }

    // ---- branches ----

    fn if_expr(&mut self, cond: ExprId, then: ExprId, otherwise: ExprId, exp: Option<TyId>) -> Out {
        self.expect_bool(cond);
        let t = self.join_branches(&[then, otherwise], &[], exp);
        Out::plain(t)
    }

    // ---- failure ----

    fn fail_expr(&mut self, arg: ExprId, span: wb_base::Span) -> Out {
        let fails = self.cur_fn().fails;
        let infer = self.cur_fn().infer_fails;
        match fails {
            Fails::No if !infer => {
                self.expr(arg, None);
                self.err(
                    span,
                    codes::FAIL_CONTEXT,
                    "`fail` is only allowed in a function that says `fails`.".to_string(),
                    "Add `fails` after the return type: `fn <name>(...) -> <T> fails`.",
                );
            }
            Fails::No => {
                let t = self.expr(arg, None);
                let t = self.open(arg, t);
                self.cur_fn().fails = if t == STRING { Fails::Message } else { Fails::Of(t) };
            }
            Fails::Message => {
                self.expr_as(arg, STRING);
            }
            Fails::Of(e) => {
                self.expr_as(arg, e);
            }
        }
        Out::plain(NEVER)
    }

    fn try_expr(&mut self, inner: ExprId, span: wb_base::Span, exp: Option<TyId>) -> Out {
        let t = self.expr(inner, exp);
        let mut called = inner;
        while let ExprKind::Paren(i) = &self.ast()[called].kind {
            called = *i;
        }
        let call_fails = match self.info(called).map(|i| &i.res) {
            Some(Res::Call(c)) => c.fails,
            _ => Fails::No,
        };
        if call_fails == Fails::No {
            if t != ERROR {
                let edit = wb_base::Edit {
                    range: wb_base::Span::new(span.start, self.span(inner).start),
                    text: String::new(),
                };
                self.err_edits(
                    span,
                    codes::FAIL_CONTEXT,
                    "`try` marks a call to a failing function; this cannot fail.".to_string(),
                    "Remove `try`.",
                    vec![edit],
                    wb_base::Applicability::Safe,
                );
            }
            return Out::plain(t);
        }
        let mine = self.cur_fn().fails;
        let infer = self.cur_fn().infer_fails;
        if mine == Fails::No && infer {
            self.cur_fn().fails = call_fails;
        } else if mine == Fails::No {
            self.err(span, codes::FAIL_CONTEXT, "`try` passes a failure up, and this function cannot fail.".to_string(), "Add `fails` to this function, or handle the call with `match <call> { .ok(<v>) => ... .failed(<e>) => ... }`.");
        } else if mine != call_fails {
            self.err(
                span,
                codes::FAILURE_TYPE,
                "The call fails with a different type than this function does.".to_string(),
                "A failure of another type is not passed up by itself: `match` it and `fail` with your own type.",
            );
        }
        Out::plain(t)
    }
}

const INT_MIN: f64 = -2147483648.0;
const INT_MAX: f64 = 2147483647.0;
