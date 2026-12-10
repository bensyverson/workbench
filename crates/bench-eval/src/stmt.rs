//! Statements, `match` and patterns.

use crate::interp::{Frame, Machine};
use crate::place::{Op, Place};
use bench_check::{ForSource, LocalId, MatchKind, PatInfo, Res, StmtInfo};
use bench_rt::value::{Val, val_eq};
use bench_rt::{Flow, R, TrapKind};
use bench_syntax::ast::{
    AssignOp, BinaryOp, BindingPattern, BlockId, Body, Else, ExprId, ExprKind, MatchArm, PatternId, PatternKind,
    StmtId, StmtKind,
};
use std::rc::Rc;

/// A local, or one field of a local: the store of `Machine::assign_local`.
pub(crate) struct LocalSlot {
    root: LocalId,
    field: Option<usize>,
}

/// What a `match` is matching: a value, or the outcome of a failing call.
pub(crate) enum Subj {
    Plain(Val),
    Ok(Val),
    Failed(Val),
}

impl<'a> Machine<'a> {
    pub(crate) fn exec_block(&mut self, fr: &mut Frame<'a>, b: BlockId) -> R<()> {
        if self.stack_spent() {
            return Err(self.trap_at(fr.fid, TrapKind::Depth, fr.file.parsed.ast.blocks[b.index()].span));
        }
        self.exec_stmts(fr, b)
    }

    fn exec_stmts(&mut self, fr: &mut Frame<'a>, b: BlockId) -> R<()> {
        let file = fr.file;
        for s in &file.parsed.ast.blocks[b.index()].stmts {
            self.exec_stmt(fr, *s)?;
        }
        Ok(())
    }

    fn exec_stmt(&mut self, fr: &mut Frame<'a>, s: StmtId) -> R<()> {
        let file = fr.file;
        let stmt = &file.parsed.ast[s];
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Let { pattern, value, .. } => self.stmt_let(fr, s, pattern, *value),
            StmtKind::Assign { op, target, value } => self.stmt_assign(fr, span, *op, *target, *value),
            StmtKind::If { cond, then, otherwise } => {
                if self.eval(fr, *cond)?.as_bool() {
                    self.exec_block(fr, *then)
                } else {
                    match otherwise {
                        Some(Else::Block(b)) => self.exec_block(fr, *b),
                        Some(Else::If(s)) => self.exec_stmt(fr, *s),
                        None => Ok(()),
                    }
                }
            }
            StmtKind::Match { subject, arms } => self.stmt_match(fr, s, *subject, arms),
            StmtKind::For { binding, iter, body } => self.exec_for(fr, s, binding, *iter, *body),
            StmtKind::While { cond, body } => loop {
                if !self.eval(fr, *cond)?.as_bool() {
                    return Ok(());
                }
                // The pass is charged as it begins, after the test.
                self.tick(fr.fid, span)?;
                match self.exec_block(fr, *body) {
                    Ok(()) | Err(Flow::Continue) => {}
                    Err(Flow::Break) => return Ok(()),
                    Err(e) => return Err(e),
                }
            },
            StmtKind::Break => Err(Flow::Break),
            StmtKind::Continue => Err(Flow::Continue),
            StmtKind::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(fr, *e)?,
                    None => Val::Unit,
                };
                Err(Flow::Return(v))
            }
            StmtKind::Expr(e) => self.eval(fr, *e).map(|_| ()),
        }
    }

    #[inline(never)]
    fn stmt_let(&mut self, fr: &mut Frame<'a>, s: StmtId, pattern: &BindingPattern, value: Option<ExprId>) -> R<()> {
        let Some(StmtInfo::Let(locals)) = fr.file.stmt(s) else {
            return Ok(());
        };
        if let Some(v) = value {
            let v = self.eval(fr, v)?;
            bind_pattern(fr, pattern, locals, v);
        }
        Ok(())
    }

    #[inline(never)]
    fn stmt_assign(
        &mut self,
        fr: &mut Frame<'a>,
        span: wb_base::Span,
        op: AssignOp,
        target: ExprId,
        value: ExprId,
    ) -> R<()> {
        if let Some(slot) = self.local_slot(fr, target) {
            return self.assign_local(fr, span, op, target, value, slot);
        }
        let place = self.resolve_place(fr, target)?;
        let v = self.eval(fr, value)?;
        self.assign_place(fr, span, op, (target, value), &place, v)
    }

    /// Stores the assigned value `v` (already evaluated) in `place`, combined with the old value
    /// for a compound assignment. `exprs` is the assignment's target and value.
    fn assign_place(
        &mut self,
        fr: &mut Frame<'a>,
        span: wb_base::Span,
        op: AssignOp,
        (target, value): (ExprId, ExprId),
        place: &Place,
        v: Val,
    ) -> R<()> {
        let new = match binary_of(op) {
            None => {
                self.check_value_write(fr, span, target, value, place, &v)?;
                v
            }
            Some(bop) => {
                let old = self.place_op(fr, place, Op::Get)?;
                let ty = fr.info(target).map_or(bench_check::ty::ERROR, |i| i.ty);
                self.arith(fr.fid, span, ty, bop, old, v)?
            }
        };
        self.place_op(fr, place, Op::Put(new))?;
        Ok(())
    }

    /// The local, and the field of it, an assignment to `x` or `x.f` stores in. Such a place
    /// has no index or key to evaluate, so its value can run first and the store needs no
    /// `Place`. `None` for any other target, and while records keep derived fields filled (each
    /// store refreshes them, which the general path does).
    fn local_slot(&self, fr: &Frame<'a>, target: ExprId) -> Option<LocalSlot> {
        if self.has_derived {
            return None;
        }
        let local = |e: ExprId| match (&fr.file.parsed.ast[e].kind, fr.info(e).map(|i| &i.res)) {
            (ExprKind::Ident(_), Some(Res::Local(l))) => Some(*l),
            _ => None,
        };
        if let Some(root) = local(target) {
            return Some(LocalSlot { root, field: None });
        }
        match (&fr.file.parsed.ast[target].kind, fr.info(target).map(|i| &i.res)) {
            (ExprKind::Member { object, .. }, Some(Res::Field(i))) => Some(LocalSlot {
                root: local(*object)?,
                field: Some(*i as usize),
            }),
            _ => None,
        }
    }

    /// An assignment to a local or a field of one, stored in place. A compound assignment moves
    /// the old value out for the operator, so `s += t` on an unshared string or list appends to
    /// it rather than copying it; a trap there leaves the slot empty, but a trap ends the run.
    fn assign_local(
        &mut self,
        fr: &mut Frame<'a>,
        span: wb_base::Span,
        op: AssignOp,
        target: ExprId,
        value: ExprId,
        slot: LocalSlot,
    ) -> R<()> {
        let v = self.eval(fr, value)?;
        let fid = fr.fid;
        let ty = fr.info(target).map_or(bench_check::ty::ERROR, |i| i.ty);
        let Some(root) = fr.locals.get_mut(slot.root.0 as usize) else {
            return Err(self.internal(fid, span));
        };
        let at = match (slot.field, root) {
            (None, root) => root,
            (Some(i), Val::Record(r)) => &mut Rc::make_mut(r).fields[i],
            // A param reference: the general path makes it a plain record first.
            (Some(_), _) => {
                let place = self.resolve_place(fr, target)?;
                return self.assign_place(fr, span, op, (target, value), &place, v);
            }
        };
        *at = match binary_of(op) {
            None => v,
            Some(bop) => {
                let old = std::mem::replace(at, Val::Unit);
                self.arith(fid, span, ty, bop, old, v)?
            }
        };
        Ok(())
    }

    #[inline(never)]
    fn stmt_match(&mut self, fr: &mut Frame<'a>, s: StmtId, subject: ExprId, arms: &[MatchArm]) -> R<()> {
        let kind = match fr.file.stmt(s) {
            Some(StmtInfo::Match(k)) => *k,
            _ => MatchKind::Union,
        };
        if let Some(i) = self.select_arm(fr, subject, arms, kind)? {
            match arms[i].body {
                Body::Expr(e) => {
                    self.eval(fr, e)?;
                }
                Body::Block(b) => self.exec_block(fr, b)?,
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn exec_for(
        &mut self,
        fr: &mut Frame<'a>,
        s: StmtId,
        binding: &BindingPattern,
        iter: ExprId,
        body: BlockId,
    ) -> R<()> {
        let file = fr.file;
        let span = file.parsed.ast[s].span;
        let Some(StmtInfo::For { locals, source }) = file.stmt(s) else {
            return Err(self.internal(fr.fid, span));
        };
        // The bounds or the collection are evaluated once; the loop runs over that copy.
        let items: Vec<Val> = match (source, &file.parsed.ast[iter].kind) {
            (ForSource::Range, ExprKind::Range { start, end }) => {
                let lo = self.eval(fr, *start)?.as_int();
                let hi = self.eval(fr, *end)?.as_int();
                return self.for_range(fr, binding, locals, lo, hi, body, span);
            }
            (ForSource::Map, _) => match &self.eval(fr, iter)? {
                Val::Map(m) => m
                    .iter()
                    .map(|(k, v)| Val::Tuple(Rc::new(vec![k.0.clone(), v.clone()])))
                    .collect(),
                _ => Vec::new(),
            },
            _ => match &self.eval(fr, iter)? {
                Val::List(xs) => {
                    let xs: Rc<Vec<Val>> = xs.clone();
                    return self.for_items(fr, binding, locals, &xs, body, span);
                }
                Val::Bytes(bytes) => {
                    let bytes = bytes.clone();
                    return self.for_bytes(fr, binding, locals, &bytes, body, span);
                }
                _ => Vec::new(),
            },
        };
        self.for_items(fr, binding, locals, &items, body, span)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn for_range(
        &mut self,
        fr: &mut Frame<'a>,
        binding: &BindingPattern,
        locals: &[LocalId],
        lo: i64,
        hi: i64,
        body: BlockId,
        span: wb_base::Span,
    ) -> R<()> {
        let mut i = lo;
        while i < hi {
            self.tick(fr.fid, span)?;
            bind_pattern(fr, binding, locals, Val::Int(i));
            match self.exec_block(fr, body) {
                Ok(()) | Err(Flow::Continue) => {}
                Err(Flow::Break) => return Ok(()),
                Err(e) => return Err(e),
            }
            i += 1;
        }
        Ok(())
    }

    #[inline(never)]
    fn for_bytes(
        &mut self,
        fr: &mut Frame<'a>,
        binding: &BindingPattern,
        locals: &[LocalId],
        bytes: &[u8],
        body: BlockId,
        span: wb_base::Span,
    ) -> R<()> {
        for b in bytes {
            self.tick(fr.fid, span)?;
            bind_pattern(fr, binding, locals, Val::Int(i64::from(*b)));
            match self.exec_block(fr, body) {
                Ok(()) | Err(Flow::Continue) => {}
                Err(Flow::Break) => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn for_items(
        &mut self,
        fr: &mut Frame<'a>,
        binding: &BindingPattern,
        locals: &[LocalId],
        items: &[Val],
        body: BlockId,
        span: wb_base::Span,
    ) -> R<()> {
        for v in items {
            self.tick(fr.fid, span)?;
            bind_pattern(fr, binding, locals, v.clone());
            match self.exec_block(fr, body) {
                Ok(()) | Err(Flow::Continue) => {}
                Err(Flow::Break) => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Evaluates the subject and picks the first arm that matches, binding its names.
    #[inline(never)]
    pub(crate) fn select_arm(
        &mut self,
        fr: &mut Frame<'a>,
        subject: ExprId,
        arms: &[MatchArm],
        kind: MatchKind,
    ) -> R<Option<usize>> {
        let subj = if kind == MatchKind::Failing {
            match self.eval(fr, subject) {
                Ok(v) => Subj::Ok(v),
                Err(Flow::Fail(e)) => Subj::Failed(e),
                Err(other) => return Err(other),
            }
        } else {
            Subj::Plain(self.eval(fr, subject)?)
        };
        for (i, arm) in arms.iter().enumerate() {
            for p in &arm.patterns {
                if self.pat_matches(fr, *p, &subj)? {
                    return Ok(Some(i));
                }
            }
        }
        Ok(None)
    }

    #[inline(never)]
    pub(crate) fn pat_matches(&mut self, fr: &mut Frame<'a>, p: PatternId, subj: &Subj) -> R<bool> {
        let file = fr.file;
        let Some(info) = file.pattern(p) else {
            return Ok(false);
        };
        Ok(match (info, subj) {
            (PatInfo::Wildcard, _) => true,
            (PatInfo::Case { index, binders, .. }, Subj::Plain(Val::Case(r))) => {
                if r.index != *index {
                    return Ok(false);
                }
                for (field, local) in binders {
                    fr.locals[local.0 as usize] = r.fields[*field as usize].clone();
                }
                true
            }
            (PatInfo::EnumMember { index, .. }, Subj::Plain(Val::Enum(_, i))) => i == index,
            (PatInfo::Literal, Subj::Plain(v)) => {
                let PatternKind::Literal(e) = &file.parsed.ast[p].kind else {
                    return Ok(false);
                };
                let lit = self.eval(fr, *e)?;
                val_eq(v, &lit)
            }
            (PatInfo::Ok(b), Subj::Ok(v)) | (PatInfo::Failed(b), Subj::Failed(v)) => {
                if let Some(l) = b {
                    fr.locals[l.0 as usize] = v.clone();
                }
                true
            }
            _ => false,
        })
    }
}

fn binary_of(op: AssignOp) -> Option<BinaryOp> {
    match op {
        AssignOp::Set => None,
        AssignOp::Add => Some(BinaryOp::Add),
        AssignOp::Sub => Some(BinaryOp::Sub),
        AssignOp::Mul => Some(BinaryOp::Mul),
        AssignOp::Div => Some(BinaryOp::Div),
        AssignOp::Rem => Some(BinaryOp::Rem),
    }
}

/// Stores `v` in the locals a `let` or `for` pattern declares; `_` is numbered like any name.
fn bind_pattern(fr: &mut Frame<'_>, pat: &BindingPattern, locals: &[LocalId], v: Val) {
    let mut ids = locals.iter();
    let mut set = |name: &str, v: Val, fr: &mut Frame<'_>| {
        // A `_` still takes its place in the numbering, so it takes an id and drops the value.
        if let Some(l) = ids.next()
            && name != "_"
        {
            fr.locals[l.0 as usize] = v;
        }
    };
    match pat {
        BindingPattern::Name(b) => set(&b.name, v, fr),
        BindingPattern::Tuple { items, .. } => {
            let vs: Vec<Val> = v.as_list().to_vec();
            for (b, item) in items.iter().zip(vs) {
                set(&b.name, item, fr);
            }
        }
    }
}
