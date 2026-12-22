//! The checking context of one declaration's code: local scopes, the enclosing function's
//! return and failure types, and the helpers every expression rule uses.

use crate::checked::*;
use crate::codes;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// What the code being checked is part of: a function body, or a constant's value or a default
/// (which may not fail).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ctx {
    Fn,
    Const,
}

/// The function or lambda whose body is being checked.
pub(crate) struct FnCtx {
    /// The declared or expected return type; `None` while a lambda's is still unknown.
    pub ret: Option<TyId>,
    /// The expected return of a lambda whose type parameter is still being inferred: its shape says
    /// what the body may do — a `none` branch may stand where the return is optional — while the
    /// type itself is settled by the body's results (`[typed.declaring-field]`).
    pub giving: Option<TyId>,
    pub fails: Fails,
    /// A lambda passed to a core function that passes failures through: its failure type is
    /// whatever its body's `fail` and `try` say.
    pub infer_fails: bool,
    pub captures: Vec<LocalId>,
    pub loop_depth: u32,
}

struct Frame {
    names: Vec<(String, LocalId)>,
}

/// What the place a union case is made in fixes of a key-path case's binders (`[case.type-var]`): a
/// `ui <B>` block's Control entry gives `<B>` its builder and, for a Control that plays an Event
/// input, `<T>` the type of that input's `value`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CasePlace {
    pub root: TyId,
    pub value: Option<TyId>,
    /// The state `init` makes, which a Control's `shows:` reads.
    pub state: Option<TyId>,
}

pub(crate) struct Cx<'a> {
    pub src: &'a Sources,
    pub sema: &'a mut Sema,
    pub file: FileId,
    pub decl: DeclRef,
    pub ctx: Ctx,
    pub tparams: Vec<(String, TyId)>,
    /// The place of the next union case made, taken by that case (`[case.type-var]`).
    pub case_place: Option<CasePlace>,
    /// While an untyped `let`'s value is checked: the leading-dot cases that found no place to type them.
    /// They are one finding at the `let`, not one each (`let_stmt`).
    pub untyped_dots: Option<Vec<Span>>,
    pub locals: Vec<LocalInfo>,
    /// For each local, the index into `fns` of the function that declares it.
    pub(crate) owners: Vec<usize>,
    frames: Vec<Frame>,
    pub fns: Vec<FnCtx>,
    /// How many expressions and statements are being checked inside one another.
    pub nest: u32,
    /// How many more times a lambda may be checked a second time (`[decide.reduce-literal]`):
    /// nested ones would otherwise double each other's work.
    pub spec_budget: u32,
    /// The range an expression still has beside its base type (`ranges.rs`).
    pub static_range: std::collections::HashMap<ExprId, TyId>,
    /// How many builder chains are being checked inside one another (`chain.rs`).
    pub chain_depth: u32,
    /// The outermost chain being checked may declare no names: it is in a function, or it is a
    /// `let` of a builder that is no language's root (`[settle.name-where]`).
    pub names_refused: bool,
    /// Where `pub ` would make the outermost chain a Program: it is a top-level `let` of a
    /// language's root builder without `pub`, in a file that is no workbench file. Taken by the first
    /// refused name's fix-it.
    pub names_need_pub: Option<usize>,
    /// The chain being checked is the kit's `Workbench`: a handle may be read in its steps
    /// (`[wb.handle-use]`).
    pub in_wb_chain: bool,
    /// A call inside the Program's chain was refused before its arguments could declare names, so a name
    /// no one declared may be one of them: it is not reported (`finish_names`).
    pub names_poisoned: bool,
    /// The names the Program being checked declares and uses, by kind.
    pub declared: Vec<crate::chain::NameSite>,
    /// Bare names written for a union of names: the union, the spelling, where, and the expression.
    pub union_names: Vec<(TyId, String, wb_base::Span, ExprId)>,
    /// The type each declared name carries, when its field fixed one.
    pub declared_ty: Vec<(TyId, String, Option<TyId>)>,
    /// The type of each name whose declaring field fixes one, found before the chain is checked and as
    /// each step declares it, so a read gets it wherever it stands (`[typed.declaring-field]`).
    pub name_types: Vec<(TyId, String, TyId)>,
    pub used: Vec<crate::chain::NameSite>,
    /// The calls where `param(...)` may stand: a top-level `let`'s whole value, or the argument of
    /// a `Param` field (`[settle.param-call]`).
    pub param_allowed: Vec<ExprId>,
    /// Each `let` that holds a read by an unchanging name, `let <x> = <m>[<c>]`: `<x>` to `<c>`
    /// (`compare.rs`).
    pub name_reads: std::collections::HashMap<crate::checked::LocalId, crate::checked::LocalId>,
}

/// What a lambda's first try changed, to be put back before the second.
pub(crate) struct Snapshot {
    pub diags: usize,
    generic_calls: usize,
    locals: usize,
    narrow_uses: usize,
    gpu_sites: usize,
}

/// The checker's own limit on nesting, the parser's depth cap: the checker recurses on the
/// tree, so a deeper one is refused, never run on a small stack.
pub(crate) const MAX_NEST: u32 = 150;

impl<'a> Cx<'a> {
    pub fn new(src: &'a Sources, sema: &'a mut Sema, decl: DeclRef, ctx: Ctx) -> Cx<'a> {
        Cx {
            src,
            sema,
            file: decl.file,
            decl,
            ctx,
            tparams: Vec::new(),
            case_place: None,
            untyped_dots: None,
            locals: Vec::new(),
            owners: Vec::new(),
            frames: vec![Frame { names: Vec::new() }],
            fns: vec![FnCtx {
                ret: None,
                giving: None,
                fails: Fails::No,
                infer_fails: false,
                captures: Vec::new(),
                loop_depth: 0,
            }],
            nest: 0,
            spec_budget: 32,
            static_range: std::collections::HashMap::new(),
            chain_depth: 0,
            names_refused: false,
            names_need_pub: None,
            in_wb_chain: false,
            names_poisoned: false,
            declared: Vec::new(),
            union_names: Vec::new(),
            param_allowed: Vec::new(),
            name_reads: std::collections::HashMap::new(),
            declared_ty: Vec::new(),
            name_types: Vec::new(),
            used: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            diags: self.sema.diags.len(),
            generic_calls: self.sema.generic_calls.len(),
            locals: self.locals.len(),
            narrow_uses: self.sema.files[self.file.0 as usize].narrow_uses.len(),
            gpu_sites: self.sema.files[self.file.0 as usize].gpu_sites.len(),
        }
    }

    /// Forgets the findings, locals and narrowing uses made since `snap`.
    pub fn restore(&mut self, snap: &Snapshot) {
        self.sema.diags.truncate(snap.diags);
        self.sema.generic_calls.truncate(snap.generic_calls);
        self.locals.truncate(snap.locals);
        self.owners.truncate(snap.locals);
        self.sema.files[self.file.0 as usize]
            .narrow_uses
            .truncate(snap.narrow_uses);
        self.sema.files[self.file.0 as usize].gpu_sites.truncate(snap.gpu_sites);
    }

    pub fn ast(&self) -> &'a Ast {
        &self.src.files[self.file.0 as usize].parsed.ast
    }

    pub fn err(&mut self, span: Span, code: &str, message: String, tip: &str) {
        self.sema.err(self.file, code, span, message, tip);
    }

    pub fn err_edits(
        &mut self,
        span: Span,
        code: &str,
        message: String,
        tip: &str,
        edits: Vec<wb_base::Edit>,
        how: wb_base::Applicability,
    ) {
        self.sema.err_edits(self.file, code, span, message, tip, edits, how);
    }

    pub fn show(&self, t: TyId) -> String {
        self.sema.types.show(t)
    }

    pub fn span(&self, e: ExprId) -> Span {
        self.ast()[e].span
    }

    /// Records an expression's type and resolution; gives the type back.
    pub fn record(&mut self, e: ExprId, ty: TyId, res: Res) -> TyId {
        self.sema.set_expr(self.file, e, ExprInfo { ty, res, short: false });
        ty
    }

    pub fn info(&self, e: ExprId) -> Option<&ExprInfo> {
        self.sema.files[self.file.0 as usize].exprs.get(e.index())?.as_ref()
    }

    pub fn cur_fn(&mut self) -> &mut FnCtx {
        let n = self.fns.len() - 1;
        &mut self.fns[n]
    }

    /// The expected return of the lambda being checked when it may give `none`: a return whose type
    /// parameter is still being inferred, but whose shape is known (`[typed.declaring-field]`).
    pub fn cur_giving_maybe(&self) -> Option<TyId> {
        let n = self.fns.len() - 1;
        let g = self.fns[n].giving?;
        matches!(self.kind(g), TyKind::Optional(_)).then_some(g)
    }

    // ---- locals ----

    pub fn push_frame(&mut self) {
        self.frames.push(Frame { names: Vec::new() });
    }

    pub fn pop_frame(&mut self) -> Vec<(String, LocalId)> {
        self.frames.pop().map(|f| f.names).unwrap_or_default()
    }

    pub fn push_frame_with(&mut self, names: Vec<(String, LocalId)>) {
        self.frames.push(Frame { names });
    }

    pub fn declare(&mut self, name: &str, ty: TyId, kind: LocalKind, mutable: bool, span: Span) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(LocalInfo {
            name: name.to_string(),
            ty,
            kind,
            mutable,
            late_init: false,
            span,
        });
        self.owners.push(self.fns.len() - 1);
        if name != "_" {
            let dup = self
                .frames
                .last()
                .is_some_and(|f| f.names.iter().any(|(n, _)| n == name));
            if dup {
                self.err(
                    span,
                    codes::DUPLICATE_LOCAL,
                    format!("`{name}` is already declared in this scope."),
                    "Pick another name; an inner block may reuse a name, but one scope may not.",
                );
            } else if let Some(f) = self.frames.last_mut() {
                f.names.push((name.to_string(), id));
            }
        }
        id
    }

    pub fn find_local(&self, name: &str) -> Option<LocalId> {
        for f in self.frames.iter().rev() {
            if let Some((_, id)) = f.names.iter().rev().find(|(n, _)| n == name) {
                return Some(*id);
            }
        }
        None
    }

    /// Notes that code in the current function reads `id`; a local of an enclosing function
    /// becomes a capture of every lambda between.
    pub fn use_local(&mut self, id: LocalId) {
        let owner = self.owners.get(id.0 as usize).copied().unwrap_or(0);
        for i in (owner + 1)..self.fns.len() {
            if !self.fns[i].captures.contains(&id) {
                self.fns[i].captures.push(id);
            }
        }
    }

    pub fn local_is_captured(&self, id: LocalId) -> bool {
        self.owners.get(id.0 as usize).copied().unwrap_or(0) + 1 < self.fns.len()
    }

    // ---- type helpers ----

    pub fn kind(&self, t: TyId) -> &TyKind {
        self.sema.types.kind(t)
    }

    /// Whether `t` holds a type parameter that is not one of the enclosing function's own: one a
    /// generic call is still inferring. The enclosing function's parameters are concrete here
    /// (opaque, but known).
    pub fn has_free_param(&self, t: TyId) -> bool {
        let tparams = &self.tparams;
        self.sema.types.any_param(t, &|p| !tparams.iter().any(|(_, q)| *q == p))
    }

    pub fn resolve_type(&mut self, t: TypeId) -> TyId {
        let tp = self.tparams.clone();
        crate::typeres::resolve_type(self.src, self.sema, self.file, &tp, t)
    }

    /// `to` accepts a value of type `from`: the same type, a `T` for a `T?`, a list that is no
    /// longer than its place's max, a function that fails no more than its place's type does.
    pub fn assignable(&self, from: TyId, to: TyId) -> bool {
        let ty = &self.sema.types;
        if from == to || from == ERROR || to == ERROR || from == NEVER {
            return true;
        }
        match (ty.kind(from), ty.kind(to)) {
            // A field handle of a known type is a field handle (`[wb.handles]`); a `Value` is any value.
            (TyKind::Handle(Handle::Field(Some(_))), TyKind::Handle(Handle::Field(None))) => true,
            (_, TyKind::Handle(Handle::Value)) => !matches!(ty.kind(from), TyKind::Unit),
            // A path to a ranged place is a path to its base (`[path.target]`): the range is the
            // place's, and a bound input or a Grip reads it from the path's own type.
            (TyKind::Path(a), TyKind::Path(b)) => a == b || ty.decay(*a) == *b || self.optional_of_base(*a, *b),
            (TyKind::Control(a), TyKind::Control(b)) => a == b || *a == ERROR || *b == ERROR,
            // A typed name is a name of its kind (`[typed.is-a-name]`); not the other way.
            (TyKind::TypedName(a, _), TyKind::NameKind(b)) => a == b,
            // A ranged place takes only its own range here; `coerce` checks what else fits it.
            (_, TyKind::Range { .. }) => false,
            // A ranged element is a copy of its base (`[settle.range-containers]`).
            (TyKind::Range { base, .. }, _) => *base == to,
            (TyKind::Optional(_), TyKind::Optional(_)) => self.optional_of_base(from, to),
            (_, TyKind::Optional(inner)) => {
                !matches!(ty.kind(from), TyKind::Optional(_)) && self.assignable(from, *inner)
            }
            (TyKind::List { elem: e1, max: m1 }, TyKind::List { elem: e2, max: m2 }) => {
                (e1 == e2 || ty.decay(*e1) == *e2) && fits_max(*m1, *m2)
            }
            (TyKind::Map(k1, v1, m1), TyKind::Map(k2, v2, m2)) => k1 == k2 && v1 == v2 && fits_max(*m1, *m2),
            (
                TyKind::Func {
                    params: p1,
                    ret: r1,
                    fails: f1,
                    ..
                },
                TyKind::Func {
                    params: p2,
                    ret: r2,
                    fails: f2,
                    ..
                },
            ) => p1 == p2 && r1 == r2 && (*f1 == Fails::No || f1 == f2),
            _ => false,
        }
    }

    /// `from` is `to`'s optional made of a ranged base: `f64 in 1...12000?` for `f64?`, as a ranged place is its
    /// base's.
    fn optional_of_base(&self, from: TyId, to: TyId) -> bool {
        let ty = &self.sema.types;
        match (ty.kind(from), ty.kind(to)) {
            (TyKind::Optional(a), TyKind::Optional(b)) => ty.decay(*a) == *b,
            _ => false,
        }
    }

    pub fn mismatch(&mut self, span: Span, expected: TyId, found: TyId) {
        let (e, f) = (self.show(expected), self.show(found));
        let mut tip = self.mismatch_tip(expected, found);
        if let Some(shadow) = self.shadow_tip(span) {
            tip = if tip.is_empty() {
                shadow
            } else {
                format!("{shadow} {tip}")
            };
        }
        self.err(span, codes::MISMATCH, format!("Expected `{e}`, found `{f}`."), &tip);
    }

    /// When the mismatched expression is a bare name that is a local shadowing a core name
    /// (`[call.local-shadows]`), says so: the reader likely meant the core's.
    fn shadow_tip(&self, span: Span) -> Option<String> {
        let text = &self.src.files[self.file.0 as usize].text;
        let name = text.get(span.start..span.end)?;
        let id = self.find_local(name)?;
        if !self.sema.core.consts.contains_key(name) && !self.sema.core.fns.contains_key(name) {
            return None;
        }
        let declared = self.locals[id.0 as usize].span;
        let line = text.get(..declared.start)?.matches('\n').count() + 1;
        Some(format!(
            "`{name}` is a local declared at line {line}, which shadows the core's `{name}`; write `core.{name}` for the core's, or rename the local."
        ))
    }

    fn mismatch_tip(&self, expected: TyId, found: TyId) -> String {
        let ty = &self.sema.types;
        if ty.is_numeric(expected) && ty.is_numeric(found) {
            return format!(
                "Numbers never convert by themselves; write `{}(<value>)`.",
                ty.show(expected)
            );
        }
        if ty.optional_inner(found) == Some(expected) {
            return "The value may be `none`: test it first (`if <x> != none { ... }`), or give a fallback with `??`."
                .into();
        }
        if matches!(ty.kind(expected), TyKind::List { max: Some(_), .. }) {
            return "A list without a `max` (or with a larger one) never fits a place with a smaller `max`.".into();
        }
        if matches!(ty.kind(expected), TyKind::Map(_, _, Some(_))) {
            return "A map without a `max` (or with a larger one) never fits a place with a smaller `max`.".into();
        }
        let want = ty.optional_inner(expected).unwrap_or(expected);
        if let TyKind::Func { params, ret, .. } = ty.kind(want)
            && matches!(ty.kind(found), TyKind::Func { .. })
        {
            let args: Vec<String> = params.iter().map(|p| ty.show(*p)).collect();
            let ret = ty.optional_inner(*ret).unwrap_or(*ret);
            return format!("Write a function of {} that returns {}.", args.join(", "), ty.show(ret));
        }
        String::new()
    }

    /// Checks a value of type `from` (the expression `e`) against what its place wants. A
    /// narrowable `T?` used as a `T` is accepted and noted for the flow pass. Reports
    /// a mismatch and gives `false` otherwise.
    pub fn coerce(&mut self, e: ExprId, from: TyId, to: TyId) -> bool {
        if self.sema.types.is_gpu_func(to) && matches!(self.kind(from), TyKind::Func { gpu: false, .. }) {
            self.note_gpu_site(e);
        }
        if self.assignable(from, to) {
            return true;
        }
        if let Some(ok) = self.coerce_path(e, from, to) {
            return ok;
        }
        if let Some(ok) = self.coerce_handle(e, from, to) {
            return ok;
        }
        let place = self.sema.types.optional_inner(to).unwrap_or(to);
        if self.sema.types.range_of(place).is_some() && self.sema.types.optional_inner(from).is_none() {
            return self.range_fits(e, from, place);
        }
        if let Some(inner) = self.sema.types.optional_inner(from)
            && self.assignable(inner, to)
            && self.narrowable(e)
        {
            self.note_narrow(e);
            return true;
        }
        let span = self.span(e);
        if !self.int_param_let(e, from, to) {
            self.mismatch(span, to, from);
        }
        false
    }

    /// A `Param<int>` where a `Param<f64>` goes, read from a top-level `let <x> = param(...)` of
    /// integer literals (`[settle.param-call]`): the finding names the `let` and rewrites its
    /// literals as float ones. Gives whether it reported.
    fn int_param_let(&mut self, e: ExprId, from: TyId, to: TyId) -> bool {
        if from != crate::typeres::param_record(self.src, self.sema, true)
            || to != crate::typeres::param_record(self.src, self.sema, false)
        {
            return false;
        }
        let Some(Res::Const(d)) = self.info(e).map(|i| i.res.clone()) else {
            return false;
        };
        let Decl::Const {
            head,
            decl_type: None,
            value,
        } = decl_of(self.src, d)
        else {
            return false;
        };
        let ast = &self.src.files[d.file.0 as usize].parsed.ast;
        let ExprKind::Call { args, .. } = &ast[*value].kind else {
            return false;
        };
        let mut ints = Vec::new();
        for a in args {
            match &ast[a.value].kind {
                ExprKind::Bounds { lo, hi } => {
                    int_literals(ast, *lo, &mut ints);
                    int_literals(ast, *hi, &mut ints);
                }
                _ => int_literals(ast, a.value, &mut ints),
            }
        }
        let name = head.name.clone();
        let span = self.span(e);
        let message =
            format!("Expected `Param<f64>`, found `Param<int>`: `{name}` is a `param(...)` of integer literals.");
        let tip = format!(
            "A top-level `param(...)` takes its type from its own literals (`[settle.param-call]`), so integer ones make a `Param<int>`: write `{name}`'s value and bounds as float literals (`1.0`, not `1`)."
        );
        // An edit can only go into the file being checked.
        if d.file != self.file || ints.is_empty() {
            self.err(span, codes::MISMATCH, message, &tip);
            return true;
        }
        let edits = ints
            .into_iter()
            .map(|(at, v)| wb_base::Edit {
                range: at,
                text: format!("{v:?}"),
            })
            .collect();
        self.err_edits(
            span,
            codes::MISMATCH,
            message,
            &tip,
            edits,
            wb_base::Applicability::Suggested,
        );
        true
    }

    /// A plain function value `e` goes into a `gpu` place: the IR's slot check looks at it.
    pub(crate) fn note_gpu_site(&mut self, e: ExprId) {
        let site = crate::checked::GpuSite {
            decl: self.decl,
            expr: e,
        };
        let v = &mut self.sema.files[self.file.0 as usize].gpu_sites;
        if !v.contains(&site) {
            v.push(site);
        }
    }

    pub fn note_narrow(&mut self, e: ExprId) {
        let v = &mut self.sema.files[self.file.0 as usize].narrow_uses;
        if !v.contains(&e) {
            v.push(e);
        }
    }

    /// Uses `e` (of type `ty`) as a plain value: a narrowable `T?` opens to `T` and is noted for
    /// the flow pass; any other type stays as it is.
    pub fn open(&mut self, e: ExprId, ty: TyId) -> TyId {
        if let Some(inner) = self.sema.types.optional_inner(ty)
            && self.narrowable(e)
        {
            self.note_narrow(e);
            // a ranged value is its base wherever it is used, as a plain one is (`[range.subtype]`)
            return self.sema.types.decay(inner);
        }
        ty
    }

    /// A name, a field path or a map read of names, paths and constants: what a test can open
    /// (`[absent.narrowing-places]`).
    pub fn narrowable(&self, e: ExprId) -> bool {
        match &self.ast()[e].kind {
            ExprKind::Ident(_) => matches!(self.info(e).map(|i| &i.res), Some(Res::Local(_)) | Some(Res::Const(_))),
            ExprKind::Paren(i) => self.narrowable(*i),
            ExprKind::Member {
                object,
                optional: false,
                ..
            } => {
                matches!(self.info(e).map(|i| &i.res), Some(Res::Field(_) | Res::TupleItem(_)))
                    && self.narrowable(*object)
            }
            // A map read only: nothing but a change to the map or key can alter it, which a list
            // element does not promise.
            ExprKind::Index {
                object,
                index,
                default: None,
            } => {
                matches!(self.info(e).map(|i| &i.res), Some(Res::Index(IndexKind::Map)))
                    && self.narrowable(*object)
                    && self.narrow_key(*index)
            }
            _ => false,
        }
    }

    fn narrow_key(&self, e: ExprId) -> bool {
        matches!(
            self.ast()[e].kind,
            ExprKind::Int { .. } | ExprKind::String(_) | ExprKind::Char(_) | ExprKind::Bool(_)
        ) || is_program_name(self.info(e).map(|i| &i.res), &self.ast()[e].kind)
            || self.narrowable(e)
    }

    /// `e` has type `bool`.
    pub fn expect_bool(&mut self, e: ExprId) {
        let t = self.expr(e, Some(BOOL));
        let t = self.open(e, t);
        if t != BOOL && t != ERROR && t != NEVER {
            let span = self.span(e);
            let shown = self.show(t);
            self.err(
                span,
                codes::NOT_BOOL,
                format!("A condition must be `bool`, found `{shown}`."),
                "Compare explicitly: `<x> != none`, `<n> > 0`.",
            );
        }
    }

    /// The expression is a numeric literal, possibly negated, parenthesized or combined with
    /// other literals: it takes the type its place gives it.
    pub fn is_literal_tree(&self, e: ExprId) -> bool {
        match &self.ast()[e].kind {
            ExprKind::Int { .. } | ExprKind::Float { .. } => true,
            ExprKind::Paren(i) => self.is_literal_tree(*i),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => self.is_literal_tree(*operand),
            ExprKind::Binary { op, left, right } => {
                (op.is_arithmetic() || *op == BinaryOp::Pow)
                    && self.is_literal_tree(*left)
                    && self.is_literal_tree(*right)
            }
            _ => false,
        }
    }

    /// An expression whose type only its place can give: `none`, `[]`, `[:]`-like empties.
    pub fn is_waiting(&self, e: ExprId) -> bool {
        match &self.ast()[e].kind {
            ExprKind::None => true,
            ExprKind::List(items) => items.is_empty(),
            ExprKind::Map(items) => items.is_empty(),
            ExprKind::Paren(i) => self.is_waiting(*i),
            _ => self.is_literal_tree(e),
        }
    }
}

/// The integer literals of a number written as a literal, maybe negated or in parentheses: where
/// each is and its value.
/// Whether a value that holds at most `from` fits a place that holds at most `to` (`[decide.capacity]`).
fn fits_max(from: Option<u64>, to: Option<u64>) -> bool {
    match (from, to) {
        (_, None) => true,
        (Some(a), Some(b)) => a <= b,
        (None, Some(_)) => false,
    }
}

fn int_literals(ast: &Ast, e: ExprId, out: &mut Vec<(Span, f64)>) {
    match &ast[e].kind {
        ExprKind::Int { value, .. } => out.push((ast[e].span, *value)),
        ExprKind::Unary { operand, .. } => int_literals(ast, *operand, out),
        ExprKind::Paren(inner) => int_literals(ast, *inner, out),
        _ => {}
    }
}
