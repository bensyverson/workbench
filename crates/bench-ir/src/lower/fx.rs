//! One function body being lowered: its builder, the checker-local to IR-local map, the block
//! being filled and the helpers every construct uses (hoisting, spilling, coercions).

use super::{InstKey, LowerError, Lowerer, R, Subst, src_span};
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
    /// The file whose syntax ids are being read (a parameter default is read in its own file).
    pub file: FileId,
    /// The locals of the declaration being lowered.
    pub body: &'a bench_check::BodyInfo,
    pub subst: Subst,
    pub locals: HashMap<bench_check::LocalId, LocalId>,
    /// The blocks being filled, innermost last.
    pub cur: Vec<Vec<StmtId>>,
    pub loops: Vec<Label>,
    pub next_label: u32,
    /// A call in a `?.` chain lowers its receiver once, opened; the call's own argument
    /// lowering takes that expression where it reaches the receiver's syntax.
    pub receiver: Option<(AExpr, ExprId)>,
    pub result: TypeId,
    pub fails: Option<TypeId>,
}

impl<'l, 'a> Fx<'l, 'a> {
    pub fn lower_function(lw: &'l mut Lowerer<'a>, id: FuncId, key: &InstKey) -> R<Function> {
        let _ = id;
        let c: &'a Checked = lw.c;
        let decl = key.decl;
        let file = c.file(decl.file);
        let Some(Decl::Fn(fd)) = file.parsed.file.decls.get(decl.index as usize) else {
            return Err(LowerError {
                internal: true,
                message: "an instance of a declaration that is not a function".into(),
                span: SrcSpan::new(decl.file.0, 0, 0),
            });
        };
        let Some(DeclInfo::Fn(sig)) = c.decl(decl) else {
            return Err(LowerError {
                internal: true,
                message: format!("{} has no signature", fd.head.name),
                span: src_span(decl.file, fd.head.span),
            });
        };
        let span = src_span(decl.file, fd.head.span);
        let subst: Subst = sig.type_params.iter().copied().zip(key.args.iter().copied()).collect();
        let result = lw.ir_ty(sig.ret, &subst, span)?;
        let fails = match sig.fails {
            Fails::No => None,
            Fails::Message => Some(lw.prog.types.str_()),
            Fails::Of(t) => Some(lw.ir_ty(t, &subst, span)?),
        };
        let mut name = fd.head.name.clone();
        if !key.args.is_empty() {
            let shown: Vec<String> = key.args.iter().map(|t| lw.prog.types.show(*t)).collect();
            name = format!("{name}<{}>", shown.join(", "));
        }
        let mut fx = Fx {
            fb: FuncBuilder::new(&name, result, span),
            lw,
            file: decl.file,
            body: &file.bodies[decl.index as usize],
            subst,
            locals: HashMap::new(),
            cur: vec![Vec::new()],
            loops: Vec::new(),
            next_label: 0,
            receiver: None,
            result,
            fails,
        };
        if let Some(f) = fails {
            fx.fb.fails(f);
        }
        let body = &file.bodies[decl.index as usize];
        let param_locals = body
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| matches!(l.kind, LocalKind::Param | LocalKind::InoutParam));
        for ((i, info), ps) in param_locals.zip(&sig.params) {
            let ty = fx.ty(ps.ty, fd.head.span)?;
            fx.fb.span = src_span(decl.file, info.span);
            let mode = if ps.inout { ParamMode::Inout } else { ParamMode::Value };
            let l = fx.fb.param(&info.name, ty, mode);
            fx.locals.insert(bench_check::LocalId(i as u32), l);
        }
        fx.fb.span = span;
        fx.stmts_of_block(fd.body)?;
        let stmts = fx.cur.pop().unwrap_or_default();
        fx.fb.body(stmts);
        Ok(fx.fb.finish())
    }

    /// Runs `f` reading the syntax of `decl`'s file and the locals of `decl`'s body (a default or
    /// a constant is numbered in its declaration's body, not the one being lowered), then
    /// restores both. The checker's local ids of the two bodies collide, so the map from them to
    /// IR locals is the declaration's own for the duration.
    pub fn in_decl<T>(&mut self, decl: DeclRef, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let c: &'a Checked = self.lw.c;
        let body: &'a bench_check::BodyInfo = &c.file(decl.file).bodies[decl.index as usize];
        let saved_file = std::mem::replace(&mut self.file, decl.file);
        let saved_body = std::mem::replace(&mut self.body, body);
        let saved_locals = std::mem::take(&mut self.locals);
        let r = f(self);
        self.file = saved_file;
        self.body = saved_body;
        self.locals = saved_locals;
        r
    }

    // ---- the checked tree ----

    pub fn cfile(&self) -> &'a CheckedFile {
        let c: &'a Checked = self.lw.c;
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
        self.lw.ir_ty(t, &self.subst, sp)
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

    // ---- values the IR needs a placeholder for ----

    /// A value of `ty` to bind a local that is assigned later (`let x: T`, an `if` result). Not
    /// every type has one (a record only another record can fill); then lowering says so.
    pub fn placeholder(&mut self, ty: TypeId, at: Span) -> R<ExprId> {
        self.placeholder_depth(ty, at, 0)
    }

    fn placeholder_depth(&mut self, ty: TypeId, at: Span, depth: u32) -> R<ExprId> {
        use crate::ir::Value as V;
        let none = self.unsupported(
            at,
            "no placeholder value for this type (a `let` or `if` result of a recursive type)",
        );
        if depth > 6 {
            return Err(none);
        }
        let k = self.kind(ty);
        let lit = |fx: &mut Self, v: V| fx.e(ty, ExprKind::Lit(v));
        Ok(match k {
            Ty::Int(_) => lit(self, V::Int(0)),
            Ty::Float(crate::types::FloatTy::F64) => lit(self, V::F64(0.0)),
            Ty::Float(crate::types::FloatTy::F32) => lit(self, V::F32(0.0)),
            Ty::Bool => lit(self, V::Bool(false)),
            Ty::Char => lit(self, V::Char('\0')),
            Ty::Str => lit(self, V::Str(String::new())),
            Ty::Bytes => lit(self, V::Bytes(Vec::new())),
            Ty::Vec(v) => lit(self, V::Vec(vec![0.0; v.n as usize])),
            Ty::List { .. } => lit(self, V::List(Vec::new())),
            Ty::Map { .. } => lit(self, V::Map(Vec::new())),
            Ty::Set { .. } => lit(self, V::Set(Vec::new())),
            Ty::Opt(_) => self.e(ty, ExprKind::None),
            Ty::Enum { .. } => self.e(ty, ExprKind::Member(0)),
            Ty::Tuple(items) => {
                let mut xs = Vec::new();
                for t in items {
                    xs.push(self.placeholder_depth(t, at, depth + 1)?);
                }
                self.e(ty, ExprKind::MakeTuple(xs))
            }
            Ty::Record { fields, .. } => {
                let mut xs = Vec::new();
                for f in fields {
                    xs.push(self.placeholder_depth(f.ty, at, depth + 1)?);
                }
                self.e(ty, ExprKind::Make { fields: xs })
            }
            Ty::Union { cases, .. } => {
                for (i, case) in cases.iter().enumerate() {
                    let mut xs = Vec::new();
                    let mut ok = true;
                    for f in &case.fields {
                        match self.placeholder_depth(f.ty, at, depth + 1) {
                            Ok(x) => xs.push(x),
                            Err(_) => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        return Ok(self.e(
                            ty,
                            ExprKind::MakeCase {
                                case: i as u32,
                                fields: xs,
                            },
                        ));
                    }
                }
                return Err(none);
            }
            Ty::Unit | Ty::Closures { .. } => return Err(none),
        })
    }

    // ---- coercions the checker allows implicitly ----

    /// `e` where a `to` is wanted: a `T` into a `T?`, a list into a wider max.
    pub fn coerce(&mut self, e: ExprId, to: TypeId) -> ExprId {
        let from = self.ety(e);
        if from == to {
            return e;
        }
        match (self.kind(to), self.kind(from)) {
            (Ty::Opt(inner), _) if inner == from => self.e(to, ExprKind::Wrap(e)),
            (Ty::List { elem: a, .. }, Ty::List { elem: b, .. }) if a == b => self.e(to, ExprKind::Retype(e)),
            _ => e,
        }
    }
}
