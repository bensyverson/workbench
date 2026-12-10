//! Statements. A statement that needs values pushes a `...Fin` task under its operands; a loop is
//! one task that puts itself back for the next pass, so `break` and `continue` are an unwind of
//! the task stack to it.

use super::{Interp, NodeRef, Task, Tracer};
use crate::ir::*;
use crate::types::Ty;
use bench_check::TyId;
use bench_rt::{CoreCx, CoreHost, R, Val};
use std::rc::Rc;

impl<T: Tracer> Interp<'_, T> {
    fn stmt_of<'f>(&self, f: &'f Function, s: StmtId) -> R<&'f Stmt> {
        f.stmts.get(s.index()).ok_or_else(|| self.internal_here())
    }

    pub(super) fn run_block(&mut self, f: &Function, b: BlockId, i: u32) -> R<()> {
        let stmts = f.blocks.get(b.index()).ok_or_else(|| self.internal_here())?;
        let Some(s) = stmts.get(i as usize) else {
            return Ok(());
        };
        if (i as usize) + 1 < stmts.len() {
            self.tasks.push(Task::Block(b, i + 1));
        }
        let st = self.stmt_of(f, *s)?;
        self.here = st.span;
        self.start_stmt(f, *s, st)
    }

    fn event(&mut self, s: StmtId, st: &Stmt, touched: &[LocalId]) {
        if T::ENABLED {
            self.trace(NodeRef::Stmt(s), st.span, touched, None);
        }
    }

    fn start_stmt(&mut self, f: &Function, s: StmtId, st: &Stmt) -> R<()> {
        match &st.kind {
            StmtKind::Let(_, e) => {
                self.tasks.push(Task::LetFin(s));
                self.tasks.push(Task::Expr(*e));
            }
            StmtKind::Set(_, e) => {
                self.tasks.push(Task::SetFin(s));
                self.tasks.push(Task::Expr(*e));
            }
            StmtKind::Declare(l) => self.event(s, st, &[*l]),
            StmtKind::Change { args, .. } => {
                self.tasks.push(Task::ChangeFin(s));
                self.tasks.extend(args.iter().rev().map(|a| Task::Expr(*a)));
            }
            StmtKind::Eval(e) => {
                self.tasks.push(Task::EvalFin(s));
                self.tasks.push(Task::Expr(*e));
            }
            StmtKind::If { cond, .. } => {
                self.tasks.push(Task::IfFin(s));
                self.tasks.push(Task::Expr(*cond));
            }
            StmtKind::Switch { on, .. } => {
                self.tasks.push(Task::SwitchFin(s));
                self.tasks.push(Task::Expr(*on));
            }
            StmtKind::ForRange { start, end, .. } => {
                self.tasks.push(Task::ForRangeBegin(s));
                self.tasks.push(Task::Expr(*end));
                self.tasks.push(Task::Expr(*start));
            }
            StmtKind::ForEach { source, .. } => {
                self.tasks.push(Task::ForEachBegin(s));
                self.tasks.push(Task::Expr(*source));
            }
            StmtKind::While { label, .. } => self.tasks.push(Task::WhileLoop { stmt: s, label: *label }),
            StmtKind::Loop { label, .. } => self.tasks.push(Task::PlainLoop { stmt: s, label: *label }),
            StmtKind::Break(l) => {
                self.event(s, st, &[]);
                self.unwind(*l, true)?;
            }
            StmtKind::Continue(l) => {
                self.event(s, st, &[]);
                self.unwind(*l, false)?;
            }
            StmtKind::Return(None) => {
                self.event(s, st, &[]);
                self.exit_frame(Ok(Val::Unit))?;
            }
            StmtKind::Return(Some(e)) => {
                self.tasks.push(Task::ReturnFin(s));
                self.tasks.push(Task::Expr(*e));
            }
            StmtKind::Fail(e) => {
                self.tasks.push(Task::FailFin(s));
                self.tasks.push(Task::Expr(*e));
            }
            StmtKind::TryCall { call, .. } => {
                self.tasks.push(Task::TryFin(s));
                self.tasks.push(Task::Expr(*call));
            }
        }
        let _ = f;
        Ok(())
    }

    /// Drops tasks down to the loop `label` names; `break` drops it too.
    fn unwind(&mut self, label: Label, brk: bool) -> R<()> {
        let base = self.frame()?.base;
        while self.tasks.len() > base {
            let is_it = matches!(
                self.tasks.last(),
                Some(
                    Task::ForRange { label: l, .. }
                        | Task::ForEach { label: l, .. }
                        | Task::WhileLoop { label: l, .. }
                        | Task::PlainLoop { label: l, .. }
                ) if *l == label
            );
            if is_it {
                if brk {
                    self.tasks.pop();
                }
                return Ok(());
            }
            self.tasks.pop();
        }
        Err(self.internal_here())
    }

    /// A pass of a loop in a counted function is a step.
    fn pass(&mut self, f: &Function) -> R<()> {
        if f.counted {
            self.meter.tick().map_err(|k| self.trap(k))?;
        }
        Ok(())
    }

    pub(super) fn stmt_task(&mut self, f: &Function, task: Task) -> R<()> {
        match task {
            Task::LetFin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let StmtKind::Let(l, _) = &st.kind else {
                    return Err(self.internal_here());
                };
                let v = self.pop()?;
                self.set_local(*l, v)?;
                self.event(s, st, &[*l]);
            }
            Task::SetFin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let StmtKind::Set(place, _) = &st.kind else {
                    return Err(self.internal_here());
                };
                let v = self.pop()?;
                self.place_put(place, v)?;
                self.event(s, st, &[place.local]);
            }
            Task::ChangeFin(s) => self.change(f, s)?,
            Task::EvalFin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                self.pop()?;
                self.event(s, st, &[]);
            }
            Task::IfFin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let StmtKind::If { then, els, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                let c = self.pop()?.as_bool();
                self.event(s, st, &[]);
                self.tasks.push(Task::Block(if c { *then } else { *els }, 0));
            }
            Task::SwitchFin(s) => self.switch(f, s)?,
            Task::ReturnFin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let v = self.pop()?;
                if T::ENABLED {
                    self.trace(NodeRef::Stmt(s), st.span, &[], Some(&v));
                }
                self.exit_frame(Ok(v))?;
            }
            Task::FailFin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let v = self.pop()?;
                self.event(s, st, &[]);
                self.exit_frame(Err(v))?;
            }
            Task::TryFin(s) => self.try_fin(f, s)?,
            Task::ForRangeBegin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let StmtKind::ForRange { label, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                let end = self.pop()?.as_int();
                let cur = self.pop()?.as_int();
                self.tasks.push(Task::ForRange {
                    stmt: s,
                    label: *label,
                    cur,
                    end,
                });
            }
            Task::ForEachBegin(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let StmtKind::ForEach { label, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                let items = match &self.pop()? {
                    Val::List(xs) => xs.clone(),
                    Val::Bytes(b) => Rc::new(b.iter().map(|x| Val::Int(i64::from(*x))).collect()),
                    Val::Map(m) => Rc::new(
                        m.iter()
                            .map(|(k, v)| Val::Tuple(Rc::new(vec![k.0.clone(), v.clone()])))
                            .collect(),
                    ),
                    _ => return Err(self.internal_here()),
                };
                self.tasks.push(Task::ForEach {
                    stmt: s,
                    label: *label,
                    items,
                    next: 0,
                });
            }
            Task::ForRange { stmt, label, cur, end } => {
                if cur >= end {
                    return Ok(());
                }
                let st = self.stmt_of(f, stmt)?;
                self.here = st.span;
                let StmtKind::ForRange { counter, body, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                self.pass(f)?;
                self.set_local(*counter, Val::Int(cur))?;
                self.event(stmt, st, &[*counter]);
                self.tasks.push(Task::ForRange {
                    stmt,
                    label,
                    cur: cur + 1,
                    end,
                });
                self.tasks.push(Task::Block(*body, 0));
            }
            Task::ForEach {
                stmt,
                label,
                items,
                next,
            } => {
                let Some(item) = items.get(next).cloned() else {
                    return Ok(());
                };
                let st = self.stmt_of(f, stmt)?;
                self.here = st.span;
                let StmtKind::ForEach { binding, body, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                self.pass(f)?;
                self.set_local(*binding, item)?;
                self.event(stmt, st, &[*binding]);
                self.tasks.push(Task::ForEach {
                    stmt,
                    label,
                    items,
                    next: next + 1,
                });
                self.tasks.push(Task::Block(*body, 0));
            }
            Task::WhileLoop { stmt, label } => {
                let st = self.stmt_of(f, stmt)?;
                self.here = st.span;
                let StmtKind::While { test, cond, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                self.tasks.push(Task::WhileLoop { stmt, label });
                self.tasks.push(Task::WhileDecide(stmt));
                self.tasks.push(Task::Expr(*cond));
                if f.blocks.get(test.index()).is_some_and(|b| !b.is_empty()) {
                    self.tasks.push(Task::Block(*test, 0));
                }
            }
            Task::WhileDecide(s) => {
                let st = self.stmt_of(f, s)?;
                self.here = st.span;
                let StmtKind::While { body, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                if self.pop()?.as_bool() {
                    // The pass is charged as it begins, after the test.
                    self.pass(f)?;
                    self.event(s, st, &[]);
                    self.tasks.push(Task::Block(*body, 0));
                } else {
                    // The loop's own task is under this one: the loop is over.
                    self.tasks.pop();
                }
            }
            Task::PlainLoop { stmt, label } => {
                let st = self.stmt_of(f, stmt)?;
                self.here = st.span;
                let StmtKind::Loop { body, .. } = &st.kind else {
                    return Err(self.internal_here());
                };
                self.pass(f)?;
                self.event(stmt, st, &[]);
                self.tasks.push(Task::PlainLoop { stmt, label });
                self.tasks.push(Task::Block(*body, 0));
            }
            _ => return Err(self.internal_here()),
        }
        Ok(())
    }

    fn try_fin(&mut self, f: &Function, s: StmtId) -> R<()> {
        let st = self.stmt_of(f, s)?;
        self.here = st.span;
        let StmtKind::TryCall {
            ok,
            on_ok,
            err,
            on_fail,
            ..
        } = &st.kind
        else {
            return Err(self.internal_here());
        };
        let v = self.pop()?;
        if std::mem::take(&mut self.failed) {
            self.set_local(*err, v)?;
            self.event(s, st, &[*err]);
            self.tasks.push(Task::Block(*on_fail, 0));
        } else {
            if let Some(o) = ok {
                self.set_local(*o, v)?;
            }
            self.event(s, st, ok.as_slice());
            self.tasks.push(Task::Block(*on_ok, 0));
        }
        Ok(())
    }

    fn switch(&mut self, f: &Function, s: StmtId) -> R<()> {
        let st = self.stmt_of(f, s)?;
        self.here = st.span;
        let StmtKind::Switch { arms, default, .. } = &st.kind else {
            return Err(self.internal_here());
        };
        let v = self.pop()?;
        self.event(s, st, &[]);
        let hit = arms.iter().find(|arm| match (&arm.pat, &v) {
            (Pat::Tag(i), Val::Case(r)) => r.index == *i,
            (Pat::Tag(i), Val::Enum(_, j)) => i == j,
            (Pat::Tag(i), other) => super::convert::name_value_case(other) == Some(*i),
            (Pat::Int(n), Val::Int(m)) => n == m,
            (Pat::Char(c), Val::Char(d)) => c == d,
            (Pat::Str(a), Val::Str(b)) => a == b.as_str(),
            _ => false,
        });
        match (hit, default) {
            (Some(arm), _) => {
                if let Val::Case(r) = &v {
                    for (bind, field) in arm.binds.iter().zip(&r.fields) {
                        self.set_local(*bind, field.clone())?;
                    }
                } else if let (Some(bind), Some(_)) = (arm.binds.first(), super::convert::name_value_case(&v)) {
                    // A typed name's value is its payload: the case's one field.
                    self.set_local(*bind, v.clone())?;
                }
                self.tasks.push(Task::Block(arm.body, 0));
            }
            (None, Some(d)) => self.tasks.push(Task::Block(*d, 0)),
            (None, None) => return Err(self.internal_here()),
        }
        Ok(())
    }

    /// The IR type of the value a place names.
    fn place_type(&self, f: &Function, place: &Place) -> Option<TyId> {
        let types = &self.prog.types;
        let mut t = f.locals.get(place.local.index())?.ty;
        for step in &place.path {
            t = match (step, types.get(t)?) {
                (Step::Field(i), Ty::Record { fields, .. }) => fields.get(*i as usize)?.ty,
                (Step::Item(i), Ty::Tuple(items)) => *items.get(*i as usize)?,
                (Step::Index(_), Ty::List { elem, .. }) => *elem,
                (Step::Entry(_), Ty::Map { val, .. }) => *val,
                (Step::Unwrap, Ty::Opt(inner)) => *inner,
                _ => return None,
            };
        }
        Some(TyId(t.0))
    }

    /// A changing operation: the value is moved out of its place (so a list held once is changed in
    /// place, never copied), changed by the shared primitive, and put back.
    fn change(&mut self, f: &Function, s: StmtId) -> R<()> {
        let st = self.stmt_of(f, s)?;
        self.here = st.span;
        let StmtKind::Change { place, op, args, dst } = &st.kind else {
            return Err(self.internal_here());
        };
        let rest = self.pop_n(args.len())?;
        let recv_ty = self.place_type(f, place);
        let mut full = Vec::with_capacity(rest.len() + 1);
        full.push(self.place_take(place)?);
        // The core call changes the receiver through `Rc::make_mut` (bench-rt), which copies a
        // receiver another holder shares; count it here, as the place walk counts its own.
        if matches!(&full[0], Val::List(r) if Rc::strong_count(r) > 1)
            || matches!(&full[0], Val::Bytes(r) if Rc::strong_count(r) > 1)
            || matches!(&full[0], Val::Map(r) if Rc::strong_count(r) > 1)
            || matches!(&full[0], Val::Set(r) if Rc::strong_count(r) > 1)
        {
            self.copies += 1;
        }
        full.extend(rest);
        let on_list = matches!(full[0], Val::List(_) | Val::Bytes(_));
        if matches!(op, ChangeOp::Insert | ChangeOp::Remove) && on_list {
            return Err(self.internal_here());
        }
        let here = self.spot();
        let cx = CoreCx {
            fid: here.file,
            span: here.range,
            recv_ty,
        };
        // A push in an uncounted function (a core body) is free: the body charges the cells of
        // the primitive it stands for with `charge(n)` where bench-rt charges (`core_bodies.bench`).
        self.cells_free = self.frame()?.site.is_some() && matches!(op, ChangeOp::Push);
        let got = self.core_call_named(op.name(), None, &mut full, &cx);
        self.cells_free = false;
        let got = got?;
        let list = full.swap_remove(0);
        self.place_put(place, list)?;
        if let Some(d) = dst {
            self.set_local(*d, got)?;
        }
        let touched: Vec<LocalId> = std::iter::once(place.local).chain(*dst).collect();
        self.event(s, st, &touched);
        Ok(())
    }
}
