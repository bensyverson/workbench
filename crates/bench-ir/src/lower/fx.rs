//! One function body being lowered: its builder, the checker-local to IR-local map, the block
//! being filled and the helpers every construct uses (hoisting, spilling, coercions).

use super::shape::{FnVal, Shape, Target};
use super::{InstKey, LowerError, Lowerer, R, Src, Subst, src_span};
use crate::build::FuncBuilder;
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{Ty, TypeId};
use bench_check::ty::Fails;
use bench_check::{Checked, CheckedFile, DeclInfo, DeclRef, ExprInfo, FileId, LocalKind, TyId};
use bench_syntax::ast::{Decl, ExprId as AExpr};
use std::collections::HashMap;
use wb_base::Span;

pub(crate) struct Fx<'l, 'a> {
    pub lw: &'l mut Lowerer<'a>,
    pub fb: FuncBuilder,
    /// The checked program being read, and which one it is.
    pub c: &'a Checked,
    pub src: Src,
    /// The declaration whose body is read, and the type arguments of the copy being made (what
    /// a lambda's shape needs to be lowered again later).
    pub decl: DeclRef,
    pub targs: Vec<TypeId>,
    /// The file whose syntax ids are being read (a parameter default is read in its own file).
    pub file: FileId,
    /// The locals of the declaration being lowered.
    pub body: &'a bench_check::BodyInfo,
    pub subst: Subst,
    pub locals: HashMap<bench_check::LocalId, LocalId>,
    /// The function values held by locals of function type (a parameter, a `let`): a shape and
    /// the IR locals that carry what it needs.
    pub fvals: HashMap<bench_check::LocalId, FnVal>,
    /// A core body passes a failing call's failure up without a `try` (the specializer's rule).
    pub auto_try: bool,
    /// The callee and the node of the call being lowered (read first thing by a call on a function value and by `unwrap`).
    pub callee: Option<AExpr>,
    pub call_node: Option<AExpr>,
    /// The blocks being filled, innermost last.
    pub cur: Vec<Vec<StmtId>>,
    pub loops: Vec<Label>,
    pub next_label: u32,
    /// The map defaults the places being lowered name, stored when the operation runs.
    pub inserts: Vec<super::place::Insert>,
    /// A call in a `?.` chain lowers its receiver once, opened; the call's own argument
    /// lowering takes that expression where it reaches the receiver's syntax.
    pub receiver: Option<(AExpr, ExprId)>,
    /// The result of a `?.` chain call whose failing call was already hoisted into a `TryCall`
    /// (in the arm that holds it); `try` must not hoist it again.
    pub try_done: Option<ExprId>,
    /// A failing call that takes places `inout`: the places whose derived fields are refreshed in
    /// each arm of the `TryCall` that will hold it.
    pub pending_refresh: HashMap<ExprId, Vec<Place>>,
    /// While the arms of an `if` or `match` that chooses a function value are lowered: the
    /// closure union each arm's value goes into (`fnval.rs` `choice_fnval`).
    pub fn_choice: Option<usize>,
    /// The type a use wants where an expression produces none — a fail operand's placeholder
    /// takes it: expr_as sets it for the expression it types, and a nested use restores the
    /// earlier one.
    pub want_to: Option<TypeId>,
    pub result: TypeId,
    pub fails: Option<TypeId>,
}

impl<'l, 'a> Fx<'l, 'a> {
    /// A body's state with nothing declared yet.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        lw: &'l mut Lowerer<'a>,
        src: Src,
        decl: DeclRef,
        targs: Vec<TypeId>,
        subst: Subst,
        name: &str,
        result: TypeId,
        fails: Option<TypeId>,
        span: SrcSpan,
    ) -> Fx<'l, 'a> {
        let c = lw.checked(src);
        let mut fx = Fx {
            fb: FuncBuilder::new(name, result, span),
            c,
            src,
            decl,
            targs,
            lw,
            file: decl.file,
            body: &c.file(decl.file).bodies[decl.index as usize],
            subst,
            locals: HashMap::new(),
            fvals: HashMap::new(),
            auto_try: src == Src::Core,
            callee: None,
            call_node: None,
            cur: vec![Vec::new()],
            loops: Vec::new(),
            next_label: 0,
            inserts: Vec::new(),
            receiver: None,
            try_done: None,
            pending_refresh: HashMap::new(),
            fn_choice: None,
            want_to: None,
            result,
            fails,
        };
        if let Some(f) = fails {
            fx.fb.fails(f);
        }
        if src == Src::Core {
            fx.fb.counted(false);
            fx.fb.core(true);
        }
        fx
    }

    pub fn lower_function(lw: &'l mut Lowerer<'a>, id: FuncId, key: &InstKey) -> R<Function> {
        let _ = id;
        let c: &'a Checked = lw.checked(key.src);
        let decl = key.decl;
        let file = c.file(decl.file);
        // A hook is a function of its `language` block: it shares the block's body (its locals
        // are numbered together) and its parameters start at the hook's `first_local`.
        let (fd, sig, first_param) = match (key.hook, file.parsed.file.decls.get(decl.index as usize)) {
            (Some(h), Some(Decl::Language { hooks, .. })) => {
                let info = c
                    .languages
                    .iter()
                    .find(|l| l.decl == decl)
                    .and_then(|l| l.hooks.iter().find(|i| i.index == h));
                match (hooks.get(h as usize), info) {
                    (Some(fd), Some(info)) => (fd, &info.sig, info.first_local as usize),
                    _ => {
                        return Err(LowerError {
                            internal: true,
                            message: "a hook the checker has no signature for".into(),
                            span: SrcSpan::new(decl.file.0, 0, 0),
                        });
                    }
                }
            }
            (None, Some(Decl::Fn(fd))) => {
                let Some(DeclInfo::Fn(sig)) = c.decl(decl) else {
                    return Err(LowerError {
                        internal: true,
                        message: format!("{} has no signature", fd.head.name),
                        span: src_span(decl.file, fd.head.span),
                    });
                };
                (fd, sig, 0)
            }
            _ => {
                return Err(LowerError {
                    internal: true,
                    message: "an instance of a declaration that is not a function".into(),
                    span: SrcSpan::new(decl.file.0, 0, 0),
                });
            }
        };
        let span = src_span(decl.file, fd.head.span);
        let subst: Subst = sig.type_params.iter().copied().zip(key.args.iter().copied()).collect();
        let result = lw.ir_ty_in(c, sig.ret, &subst, span)?;
        let fails = match key.src {
            Src::Core => key.fails,
            Src::User => match sig.fails {
                Fails::No => None,
                Fails::Message => Some(lw.prog.types.str_()),
                Fails::Of(t) => Some(lw.ir_ty_in(c, t, &subst, span)?),
            },
        };
        let mut name = fd.head.name.clone();
        if !key.args.is_empty() {
            let shown: Vec<String> = key.args.iter().map(|t| lw.prog.types.show(*t)).collect();
            name = format!("{name}<{}>", shown.join(", "));
        }
        if !key.shapes.is_empty() {
            let shown: Vec<String> = key.shapes.iter().map(|s| lw.shape_name(s)).collect();
            name = format!("{name}[{}]", shown.join(", "));
        }
        let mut fx = Fx::new(lw, key.src, decl, key.args.clone(), subst, &name, result, fails, span);
        let body = &file.bodies[decl.index as usize];
        let param_locals = body
            .locals
            .iter()
            .enumerate()
            .skip(first_param)
            .filter(|(_, l)| matches!(l.kind, LocalKind::Param | LocalKind::InoutParam));
        let mut shapes = key.shapes.iter();
        for ((i, info), ps) in param_locals.zip(&sig.params) {
            fx.fb.span = src_span(decl.file, info.span);
            let id = bench_check::LocalId(i as u32);
            if fx.lw.is_func(key.src, ps.ty) {
                let Some(shape) = shapes.next() else {
                    return Err(fx.internal(fd.head.span, "a function parameter with no shape"));
                };
                fx.param_fnval(id, &info.name, shape.clone(), span)?;
                continue;
            }
            let ty = fx.ty(ps.ty, fd.head.span)?;
            let mode = if ps.inout { ParamMode::Inout } else { ParamMode::Value };
            let l = fx.fb.param(&info.name, ty, mode);
            fx.locals.insert(id, l);
        }
        fx.fb.span = span;
        fx.stmts_of_block(fd.body)?;
        let stmts = fx.cur.pop().unwrap_or_default();
        fx.fb.body(stmts);
        Ok(fx.fb.finish())
    }

    /// Whether flow proved the expression present where it is used as a `T`.
    pub fn narrowed(&self, id: AExpr) -> bool {
        let sets = match self.src {
            Src::User => &self.lw.narrow,
            Src::Core => &self.lw.narrow_core,
        };
        sets[self.file.0 as usize].contains(&id)
    }

    /// The name of a declaration in the checked program being read.
    pub fn decl_name(&self, d: DeclRef) -> &'a str {
        let c: &'a Checked = self.c;
        &c.file(d.file).parsed.file.decls[d.index as usize].head().name
    }

    /// Runs `f` reading the syntax of `decl`'s file and the locals of `decl`'s body (a default or
    /// a constant is numbered in its declaration's body, not the one being lowered), then
    /// restores both. The checker's local ids of the two bodies collide, so the map from them to
    /// IR locals is the declaration's own for the duration.
    pub fn in_decl<T>(&mut self, decl: DeclRef, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let c: &'a Checked = self.c;
        let body: &'a bench_check::BodyInfo = &c.file(decl.file).bodies[decl.index as usize];
        let saved_file = std::mem::replace(&mut self.file, decl.file);
        let saved_body = std::mem::replace(&mut self.body, body);
        let saved_locals = std::mem::take(&mut self.locals);
        let saved_fvals = std::mem::take(&mut self.fvals);
        let saved_decl = std::mem::replace(&mut self.decl, decl);
        let r = f(self);
        self.file = saved_file;
        self.body = saved_body;
        self.locals = saved_locals;
        self.fvals = saved_fvals;
        self.decl = saved_decl;
        r
    }

    // ---- the checked tree ----

    pub fn cfile(&self) -> &'a CheckedFile {
        let c: &'a Checked = self.c;
        c.file(self.file)
    }

    pub fn info(&self, id: AExpr) -> R<&'a ExprInfo> {
        match self.cfile().expr(id) {
            Some(i) => Ok(i),
            None => Err(self.internal(self.espan(id), "an expression the checker never reached")),
        }
    }

    pub fn espan(&self, id: AExpr) -> Span {
        self.cfile().parsed.ast[id].span
    }

    pub fn internal(&self, s: Span, msg: &str) -> LowerError {
        LowerError {
            internal: true,
            message: msg.to_string(),
            span: src_span(self.file, s),
        }
    }

    pub fn unsupported(&self, s: Span, msg: &str) -> LowerError {
        LowerError {
            internal: false,
            message: msg.to_string(),
            span: src_span(self.file, s),
        }
    }

    pub fn ty(&mut self, t: TyId, at: Span) -> R<TypeId> {
        let sp = src_span(self.file, at);
        self.lw.ir_ty_in(self.c, t, &self.subst, sp)
    }

    /// The IR type of an expression, as the checker typed it.
    pub fn ty_of(&mut self, id: AExpr) -> R<TypeId> {
        let t = self.info(id)?.ty;
        self.ty(t, self.espan(id))
    }

    pub fn at(&mut self, s: Span) {
        self.fb.span = src_span(self.file, s);
    }

    pub fn is_none(&mut self, e: ExprId) -> ExprId {
        let b = self.lw.prog.types.bool_();
        self.e(b, ExprKind::IsNone(e))
    }

    pub fn tys(&mut self) -> &mut crate::types::TypeTable {
        &mut self.lw.prog.types
    }

    pub fn kind(&self, t: TypeId) -> Ty {
        self.lw.prog.types.get(t).cloned().unwrap_or(Ty::Unit)
    }

    pub fn ety(&self, e: ExprId) -> TypeId {
        self.fb.get_expr(e).ty
    }

    // ---- emitting ----

    pub fn e(&mut self, ty: TypeId, kind: ExprKind) -> ExprId {
        self.fb.expr(ty, kind)
    }

    pub fn emit(&mut self, kind: StmtKind) -> StmtId {
        let s = self.fb.stmt(kind);
        if let Some(b) = self.cur.last_mut() {
            b.push(s);
        }
        s
    }

    /// Runs `f` with a fresh block open and returns what it emitted besides its value.
    pub fn capture<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<(T, Vec<StmtId>)> {
        self.cur.push(Vec::new());
        let r = f(self);
        let stmts = self.cur.pop().unwrap_or_default();
        Ok((r?, stmts))
    }

    /// A block of whatever `f` emits.
    pub fn block(&mut self, f: impl FnOnce(&mut Self) -> R<()>) -> R<BlockId> {
        let ((), stmts) = self.capture(f)?;
        Ok(self.fb.block(stmts))
    }

    pub fn local(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.fb.local(name, ty)
    }

    /// Binds `e` to a fresh local and reads it back.
    pub fn spill(&mut self, name: &str, e: ExprId) -> ExprId {
        let ty = self.ety(e);
        let l = self.local(name, ty);
        self.emit(StmtKind::Let(l, e));
        self.e(ty, ExprKind::Local(l))
    }

    /// Binds `e` to a fresh local and gives the local.
    pub fn spill_local(&mut self, name: &str, e: ExprId) -> LocalId {
        let ty = self.ety(e);
        let l = self.local(name, ty);
        self.emit(StmtKind::Let(l, e));
        l
    }

    /// Whether evaluating `e` runs a function of the program (which may change an `inout` place).
    pub fn contains_call(&self, e: ExprId) -> bool {
        let mut stack = vec![e];
        while let Some(x) = stack.pop() {
            let kind = &self.fb.get_expr(x).kind;
            if matches!(kind, ExprKind::Call { .. }) {
                return true;
            }
            stack.extend(kind.children());
        }
        false
    }

    pub fn is_simple(&self, e: ExprId) -> bool {
        matches!(
            self.fb.get_expr(e).kind,
            ExprKind::Lit(_) | ExprKind::Const(_) | ExprKind::None | ExprKind::Member(_)
        )
    }

    /// Lowers `items` in order. If a later one hoists statements (a failing call, an `if` with
    /// statements), each earlier one is spilled first so the order the source wrote still holds.
    pub fn in_order<T: Copy>(
        &mut self,
        items: &[T],
        mut each: impl FnMut(&mut Self, T) -> R<ExprId>,
    ) -> R<Vec<ExprId>> {
        let mut parts: Vec<(ExprId, Vec<StmtId>)> = Vec::new();
        for it in items {
            let (e, stmts) = self.capture(|fx| each(fx, *it))?;
            parts.push((e, stmts));
        }
        let last = parts.iter().rposition(|(_, s)| !s.is_empty());
        let mut out = Vec::new();
        for (i, (e, stmts)) in parts.into_iter().enumerate() {
            if let Some(b) = self.cur.last_mut() {
                b.extend(stmts);
            }
            if last.is_some_and(|l| i < l) && !self.is_simple(e) {
                out.push(self.spill("t", e));
            } else {
                out.push(e);
            }
        }
        Ok(out)
    }

    // ---- locals ----

    /// A fresh IR local for a checker local, replacing any earlier one: a body lowered twice
    /// (a `match` arm with two patterns) binds its names twice.
    pub fn declare(&mut self, l: bench_check::LocalId, at: Span) -> R<LocalId> {
        let (name, ty, span) = {
            let li = self.local_info(l, at)?;
            (li.name.clone(), li.ty, li.span)
        };
        let t = self.ty(ty, at)?;
        self.fb.span = src_span(self.file, span);
        let id = self.fb.local(&name, t);
        self.locals.insert(l, id);
        // A function-typed name bound from data (a pattern's binder, a loop's item) holds a value of
        // the closure union of its signature.
        if self.lw.is_func(self.src, ty)
            && let Some(u) = self.lw.union_of_ty(t)
        {
            self.fvals.insert(
                l,
                FnVal {
                    shape: Shape::leaf(Target::Dyn(u)),
                    vals: vec![id],
                },
            );
        }
        self.at(at);
        Ok(id)
    }

    /// `declare` with the type the value gave, where the checker's own is an error (a fail
    /// operand made it unknown): the failure rises before the local is read, so the local's
    /// own type never matters and the placeholder's type stands in.
    pub fn declare_as(&mut self, l: bench_check::LocalId, t: TypeId, at: Span) -> R<LocalId> {
        let (name, span) = {
            let li = self.local_info(l, at)?;
            (li.name.clone(), li.span)
        };
        self.fb.span = src_span(self.file, span);
        let id = self.fb.local(&name, t);
        self.locals.insert(l, id);
        self.at(at);
        Ok(id)
    }

    pub fn local_info(&self, l: bench_check::LocalId, at: Span) -> R<&'a bench_check::LocalInfo> {
        match self.body.locals.get(l.0 as usize) {
            Some(i) => Ok(i),
            None => Err(self.internal(at, "a local the checker did not number")),
        }
    }

    pub fn local_ref(&self, l: bench_check::LocalId, at: Span) -> R<LocalId> {
        match self.locals.get(&l) {
            Some(i) => Ok(*i),
            None => Err(self.internal(at, "a local used before it was declared")),
        }
    }

    // ---- coercions the checker allows implicitly ----

    /// `e` where a `to` is wanted: a `T` into a `T?`, a list or map into a wider max.
    pub fn coerce(&mut self, e: ExprId, to: TypeId) -> ExprId {
        let from = self.ety(e);
        if from == to {
            return e;
        }
        if let Some(c) = self.nv_convert(e, to) {
            return c;
        }
        match (self.kind(to), self.kind(from)) {
            (Ty::Opt(inner), _) if inner == from => self.e(to, ExprKind::Wrap(e)),
            (Ty::List { elem: a, .. }, Ty::List { elem: b, .. }) if a == b => self.e(to, ExprKind::Retype(e)),
            (Ty::Map { key: k, val: v, .. }, Ty::Map { key: k2, val: v2, .. }) if k == k2 && v == v2 => {
                self.e(to, ExprKind::Retype(e))
            }
            _ => e,
        }
    }
}
