//! Statements: Bench IR blocks to LIR statement lists.

use super::Lowering;
use super::agg::is_simple;
use crate::lir::*;
use crate::refuse::Code;
use bench_ir::{Arm, BlockId, IntTy, Pat, Place, SrcSpan, Step, StmtId, StmtKind as Sk, Ty};

impl<'p> Lowering<'p> {
    pub(super) fn block(&mut self, b: BlockId) -> Vec<Stmt> {
        let Some(f) = self.cur.f else { return Vec::new() };
        let ids: Vec<StmtId> = f.block(b).cloned().unwrap_or_default();
        let mut out = Vec::new();
        for id in ids {
            self.stmt(id, &mut out);
        }
        out
    }

    /// A fresh local the lowering makes (a loop counter, a `match`'s subject).
    fn fresh(&mut self, name: &str, ty: GType) -> VarId {
        let v = VarId(self.cur.vars.len() as u32);
        self.cur.vars.push(Var {
            name: name.to_string(),
            ty,
        });
        v
    }

    fn var_expr(&self, v: VarId, span: SrcSpan) -> Expr {
        Expr {
            ty: self.cur.vars[v.0 as usize].ty,
            span,
            kind: ExprKind::Var(v),
        }
    }

    /// `e` as something that may be written again: itself when it is a variable or a uniform, else a new local bound to it
    /// in `out`.
    fn once(&mut self, e: Expr, name: &str, span: SrcSpan, out: &mut Vec<Stmt>) -> Expr {
        if is_simple(&e) {
            return e;
        }
        let v = self.fresh(name, e.ty);
        out.push(Stmt {
            span,
            kind: StmtKind::Let(v, Some(e)),
        });
        self.var_expr(v, span)
    }

    fn stmt(&mut self, id: StmtId, out: &mut Vec<Stmt>) {
        let Some(f) = self.cur.f else { return };
        let Some(s) = f.stmt(id) else { return };
        let span = s.span;
        let kind = match &s.kind {
            Sk::Let(l, e) => {
                let value = self.expr(*e);
                let v = self.var_of(*l, span);
                match (v, value) {
                    (Some(v), Some(value)) => StmtKind::Let(v, Some(value)),
                    _ => return,
                }
            }
            Sk::Declare(l) => match self.var_of(*l, span) {
                Some(v) => StmtKind::Let(v, None),
                None => return,
            },
            Sk::Set(place, e) => {
                let value = self.expr(*e);
                if self.cur.captures.contains_key(&place.local) {
                    self.no_form(span, "a store to a captured value");
                    return;
                }
                let mut fields = Vec::new();
                let mut comp = None;
                let mut index = None;
                // A store into a list item, `xs[i] = v` or `xs[i].f = v`: the first step indexes the list's
                // items with an index the proof admits, and the steps after it are the item's fields. Any
                // other path has no form.
                let (path, into_item) = match place.path.first() {
                    Some(Step::Index(_)) => match self.list_item_store(place, span) {
                        Some((i, rest)) => {
                            index = Some(Box::new(i));
                            (rest, true)
                        }
                        None => return,
                    },
                    _ => (place.path.as_slice(), false),
                };
                for (n, step) in path.iter().enumerate() {
                    match step {
                        Step::Field(i) | Step::Item(i) if comp.is_none() => fields.push(*i),
                        Step::Unwrap if comp.is_none() => fields.push(1),
                        Step::Comp(i) if comp.is_none() && n + 1 == path.len() => comp = Some(*i as u8),
                        _ => {
                            self.no_form(
                                span,
                                if into_item {
                                    "a store into a further list item, a map entry or a vector inside a vector"
                                } else {
                                    "a store into a list item that is a record's field (`r.xs[i] = v`: copy the list to a local, store, and set the field), a map entry, or a vector inside a vector"
                                },
                            );
                            return;
                        }
                    }
                }
                let var = self.var_of(place.local, span);
                match (var, value) {
                    (Some(var), Some(value)) => StmtKind::Set {
                        var,
                        index,
                        fields,
                        comp,
                        value,
                    },
                    _ => return,
                }
            }
            Sk::If { cond, then, els } => {
                let c = self.expr(*cond);
                let (then, els) = (self.block(*then), self.block(*els));
                match c {
                    Some(cond) => StmtKind::If { cond, then, els },
                    None => return,
                }
            }
            Sk::ForRange {
                label,
                counter,
                start,
                end,
                body,
            } => {
                let counter_ty = f.local(*counter).map(|l| l.ty);
                let ok_ty = counter_ty
                    .is_some_and(|t| matches!(self.prog.types.get(t), Some(Ty::Int(IntTy::I32 | IntTy::U32))));
                let (st, en) = (self.expr(*start), self.expr(*end));
                let var = self.var_of(*counter, span);
                if !ok_ty && var.is_some() {
                    self.no_form(span, "a loop counter that is not an i32 or u32");
                    return;
                }
                self.cur.loops.push(*label);
                let body = self.block(*body);
                self.cur.loops.pop();
                match (var, st, en) {
                    (Some(var), Some(start), Some(end)) => StmtKind::For { var, start, end, body },
                    _ => return,
                }
            }
            Sk::ForEach {
                label,
                binding,
                source,
                body,
            } => {
                // `<xs>.indexed()` needs no list of pairs: it loops `<xs>`, and each item is (counter, item)
                let listed = indexed_of(f, *source);
                let src = self.expr(listed.unwrap_or(*source));
                let item = self.var_of(*binding, span);
                self.cur.loops.push(*label);
                let body = self.block(*body);
                self.cur.loops.pop();
                let (Some(src), Some(item)) = (src, item) else { return };
                // the source is read once, when the loop begins: a variable the body stores to is copied first
                let list = if root_var(&src).is_some_and(|v| sets_var(&body, v)) {
                    let v = self.fresh("list", src.ty);
                    out.push(Stmt {
                        span,
                        kind: StmtKind::Let(v, Some(src)),
                    });
                    self.var_expr(v, span)
                } else {
                    self.once(src, "list", span, out)
                };
                let (Some(count), Some(items)) = (self.list_field(&list, 0, span), self.list_field(&list, 1, span))
                else {
                    self.no_form(span, "a loop over this value");
                    return;
                };
                let counter = self.fresh("i", GType::I32);
                let at = self.var_expr(counter, span);
                let GType::Array(a) = items.ty else { return };
                let elem = self.types.arrays[a.0 as usize].elem;
                let mut read = self.item_at(items, at.clone(), elem, span);
                if listed.is_some() {
                    let pair = self.cur.vars[item.0 as usize].ty;
                    read = self.mk(pair, span, ExprKind::MakeStruct(vec![at, read]));
                }
                let mut inner = vec![Stmt {
                    span,
                    kind: StmtKind::Let(item, Some(read)),
                }];
                inner.extend(body);
                StmtKind::For {
                    var: counter,
                    start: Expr {
                        ty: GType::I32,
                        span,
                        kind: ExprKind::I32(0),
                    },
                    end: count,
                    body: inner,
                }
            }
            Sk::Break(l) | Sk::Continue(l) => {
                if self.cur.loops.last() != Some(l) {
                    self.no_form(span, "a `break` or `continue` that leaves more than the innermost loop");
                    return;
                }
                if matches!(s.kind, Sk::Break(_)) {
                    StmtKind::Break
                } else {
                    StmtKind::Continue
                }
            }
            Sk::Return(Some(e)) => match self.expr(*e) {
                Some(e) => StmtKind::Return(e),
                None => return,
            },
            Sk::Return(None) => {
                self.no_form(span, "a `return` with no value");
                return;
            }
            Sk::While { .. } | Sk::Loop { .. } => {
                self.refuse(
                    Code::R002,
                    span,
                    "a `while` or `loop` has no form on the GPU, which has counted loops only; use `for <i> in <a> ..< <b>`",
                );
                return;
            }
            Sk::Switch { on, arms, default } => {
                self.switch(*on, arms, *default, span, out);
                return;
            }
            Sk::Change { .. } | Sk::Eval(_) => {
                self.no_form(span, "a statement that changes a list or runs a call for its effect");
                return;
            }
            Sk::Fail(_) | Sk::TryCall { .. } => {
                self.no_form(span, "failure");
                return;
            }
        };
        out.push(Stmt { span, kind });
    }

    /// `xs[i]` as a store's index: `xs` a local list variable with a `max` and `i` an index the proof
    /// admits, else the refusal. The place's steps after the index come back, to walk against the item.
    fn list_item_store<'a>(&mut self, place: &'a Place, span: SrcSpan) -> Option<(Expr, &'a [Step])> {
        let f = self.cur.f?;
        let xs = place.local;
        // A parameter is a uniform's value or the pixel input, never a local the shader writes.
        if f.params.iter().any(|p| p.local == xs) {
            self.no_form(span, "a store to a parameter");
            return None;
        }
        match f.local(xs).and_then(|l| self.prog.types.get(l.ty)) {
            Some(Ty::List { max: Some(_), .. }) => {}
            Some(Ty::List { .. }) => {
                self.no_form(span, "a store into a list with no `max`");
                return None;
            }
            Some(Ty::Bytes) => {
                self.no_form(span, "a store into a string");
                return None;
            }
            _ => {
                self.no_form(span, "a store into a list");
                return None;
            }
        }
        let Some(Step::Index(i)) = place.path.first() else {
            return None;
        };
        // The store writes an item only, so the count — the bound the counter stays under — cannot change
        // under it; the proof shows the index is that counter (a literal or a clamped index is not: the
        // list may hold fewer items than its max, and Bench traps past the count).
        if !self.cur.proven.store(xs, *i) {
            self.refuse(
                Code::R007,
                span,
                "a store's list index can trap (out of range), and the GPU cannot trap: store `<xs>[<i>] = <v>` inside `for <i> in 0 ..< <xs>.count`, where `<i>` is stored to nowhere and `<xs>` is rebound nowhere",
            );
            return None;
        }
        let var = self.var_of(*i, span)?;
        Some((self.var_expr(var, span), &place.path[1..]))
    }

    /// `<list>.count` (field 0) or `<list>.items` (field 1) of a list value; `None` for any other type.
    fn list_field(&mut self, list: &Expr, index: usize, span: SrcSpan) -> Option<Expr> {
        if let Some(tex) = self.data_marker(list) {
            return self.data_field(tex, list, index, span);
        }
        let GType::Struct(s) = list.ty else { return None };
        let def = self.types.structs.get(s.0 as usize)?;
        if def.kind != StructKind::List {
            return None;
        }
        let ty = def.fields.get(index)?.ty;
        Some(Expr {
            ty,
            span,
            kind: ExprKind::Field(Box::new(list.clone()), index as u32),
        })
    }

    /// A `match` as a chain of `if`s over its subject's tag or value: arms in order, consecutive arms that share a body
    /// as one test with `||`, the last arm (or the default) as the final `else`.
    fn switch(
        &mut self,
        on: bench_ir::ExprId,
        arms: &[Arm],
        default: Option<BlockId>,
        span: SrcSpan,
        out: &mut Vec<Stmt>,
    ) {
        let Some(subject) = self.expr(on) else { return };
        let subject = self.once(subject, "subject", span, out);
        let Some(tag) = self.tag_of(subject.clone(), span) else {
            return;
        };
        // Group consecutive arms with one body (`.a, .b => ...`), which must lower once.
        let mut groups: Vec<Vec<&Arm>> = Vec::new();
        for arm in arms {
            match groups.last_mut() {
                Some(g) if g[0].body == arm.body => g.push(arm),
                _ => groups.push(vec![arm]),
            }
        }
        let mut chain: Vec<(Option<Expr>, Vec<Stmt>)> = Vec::new();
        let mut ok = true;
        for g in &groups {
            let mut cond: Option<Expr> = None;
            for arm in g {
                let want = match &arm.pat {
                    Pat::Tag(k) => Expr {
                        ty: GType::I32,
                        span,
                        kind: ExprKind::I32(*k as i32),
                    },
                    Pat::Int(n) if tag.ty == GType::U32 => Expr {
                        ty: GType::U32,
                        span,
                        kind: ExprKind::U32(*n as u32),
                    },
                    Pat::Int(n) => Expr {
                        ty: GType::I32,
                        span,
                        kind: ExprKind::I32(*n as i32),
                    },
                    Pat::Char(_) | Pat::Str(_) => {
                        self.no_form(span, "a `match` on a Char or a string");
                        ok = false;
                        continue;
                    }
                };
                if want.ty != tag.ty {
                    self.no_form(span, "a `match` on this value");
                    ok = false;
                    continue;
                }
                let test = Expr {
                    ty: GType::Bool,
                    span,
                    kind: ExprKind::Binary(BinOp::Eq, Box::new(tag.clone()), Box::new(want)),
                };
                cond = Some(match cond {
                    None => test,
                    Some(c) => Expr {
                        ty: GType::Bool,
                        span,
                        kind: ExprKind::Binary(BinOp::Or, Box::new(c), Box::new(test)),
                    },
                });
            }
            // The case's fields, read where the arm's binders are used.
            let mut stmts = Vec::new();
            if let (Some(first), Pat::Tag(k)) = (g.first(), &g[0].pat) {
                for (j, bind) in first.binds.iter().enumerate() {
                    let at = self.cur.f.and_then(|f| f.local(*bind)).map_or(span, |l| l.span);
                    let var = self.var_of(*bind, at);
                    let read = self.case_field(&subject, *k, j, at);
                    match (var, read) {
                        (Some(var), Some(read)) => stmts.push(Stmt {
                            span: at,
                            kind: StmtKind::Let(var, Some(read)),
                        }),
                        _ => ok = false,
                    }
                }
            }
            stmts.extend(self.block(g[0].body));
            chain.push((cond, stmts));
        }
        let default_block = default.map(|b| self.block(b));
        if !ok {
            return;
        }
        // Build from the last test outward; with no default, the last arm is the `else` (a `match` covers every case).
        let mut tail: Vec<Stmt> = match default_block {
            Some(d) => d,
            None => match chain.pop() {
                Some((_, stmts)) => stmts,
                None => Vec::new(),
            },
        };
        for (cond, stmts) in chain.into_iter().rev() {
            let Some(cond) = cond else { continue };
            tail = vec![Stmt {
                span,
                kind: StmtKind::If {
                    cond,
                    then: stmts,
                    els: tail,
                },
            }];
        }
        out.extend(tail);
    }
}

/// The list of a source that is `<xs>.indexed()`.
fn indexed_of(f: &bench_ir::Function, source: bench_ir::ExprId) -> Option<bench_ir::ExprId> {
    match &f.expr(source)?.kind {
        bench_ir::ExprKind::Prim { op, args } if op.0 == "indexed" => {
            let list = *args.first()?;
            // the core takes a list of any `max`; the list itself keeps its own
            match f.expr(list)?.kind {
                bench_ir::ExprKind::Retype(inner) => Some(inner),
                _ => Some(list),
            }
        }
        _ => None,
    }
}

/// The variable a variable, or a field of one, reads.
fn root_var(e: &Expr) -> Option<VarId> {
    match &e.kind {
        ExprKind::Var(v) => Some(*v),
        ExprKind::Field(a, _) => root_var(a),
        _ => None,
    }
}

/// Whether any statement of `body`, at any depth, stores to `v` (or a field of it).
fn sets_var(body: &[Stmt], v: VarId) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Set { var, .. } => *var == v,
        StmtKind::If { then, els, .. } => sets_var(then, v) || sets_var(els, v),
        StmtKind::For { body, .. } => sets_var(body, v),
        _ => false,
    })
}
