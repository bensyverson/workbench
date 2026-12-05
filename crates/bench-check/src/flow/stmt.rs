//! Statements: paths that end, branches that join, loops, and `let x: T` assigned later.

use super::place::Place;
use super::state::State;
use super::{Cx, codes};
use crate::checked::*;
use crate::visit::{Visitor, walk_block, walk_expr};
use bench_syntax::ast::*;
use wb_base::Span;

/// What a loop body (and a `while`'s test) changes: the narrowings it drops from the loop's start.
struct Kills<'c, 'a> {
    cx: &'c Cx<'a>,
    out: Vec<Place>,
}

impl Visitor for Kills<'_, '_> {
    fn stmt(&mut self, id: StmtId) {
        if let StmtKind::Assign { target, .. } = &self.cx.ast()[id].kind
            && let Some(p) = self.cx.change_place(*target)
        {
            self.out.push(p);
        }
    }
    fn expr(&mut self, id: ExprId) {
        if let Some(ExprInfo { res: Res::Call(c), .. }) = self.cx.f.expr(id) {
            for a in c.args.iter().filter(|a| a.inout) {
                if let Some(p) = self.cx.change_place(a.expr) {
                    self.out.push(p);
                }
            }
        }
    }
}

impl Cx<'_> {
    pub(crate) fn block(&mut self, b: BlockId) {
        let mut lates: Vec<LocalId> = Vec::new();
        for &s in &self.ast()[b].stmts {
            self.stmt(s, &mut lates);
        }
        // `[settle.definite]`: a `let x: T` is assigned on every path that reaches the end of its block.
        if !self.st.dead {
            for id in lates {
                if !self.st.must.contains(&id.0) && !self.poisoned.contains(&id.0) {
                    self.poisoned.insert(id.0);
                    if let Some(l) = self.local(id) {
                        self.err(
                            l.span,
                            codes::NOT_ASSIGNED,
                            format!("`{}` is not assigned on every path.", l.name),
                            "Assign it exactly once in every branch of an `if` and every arm of a `match`, or give it a value where it is declared.",
                        );
                    }
                }
            }
        }
    }

    fn stmt(&mut self, s: StmtId, lates: &mut Vec<LocalId>) {
        let ast = self.ast();
        match &ast[s].kind {
            StmtKind::Let { value, .. } => {
                if let Some(v) = value {
                    self.expr(*v);
                }
                if let Some(StmtInfo::Let(locals)) = self.f.stmt(s) {
                    for &id in locals {
                        if self.local(id).is_some_and(|l| l.late_init) {
                            self.decl_depth.insert(id.0, self.loop_depth);
                            lates.push(id);
                        }
                    }
                }
            }
            StmtKind::Assign { op, target, value } => self.assign(*op, *target, *value),
            StmtKind::If { cond, then, otherwise } => self.if_stmt(*cond, *then, otherwise),
            StmtKind::Match { subject, arms } => {
                self.mark(*subject);
                self.expr(*subject);
                let s0 = self.st.clone();
                let mut joined: Option<State> = None;
                for arm in arms {
                    self.st = s0.clone();
                    self.arm_body(arm.body);
                    let end = std::mem::take(&mut self.st);
                    joined = Some(match joined {
                        None => end,
                        Some(j) => State::join(j, end),
                    });
                }
                self.st = joined.unwrap_or(s0);
            }
            StmtKind::For { iter, body, .. } => {
                self.expr(*iter);
                let after = self.enter_loop(None, *body);
                self.loop_body(&[], *body);
                self.st = after;
            }
            StmtKind::While { cond, body } => {
                self.enter_loop(Some(*cond), *body);
                let (t, _) = self.cond_facts(*cond);
                let after = self.st.clone();
                self.loop_body(&t, *body);
                self.st = after;
            }
            StmtKind::Break | StmtKind::Continue => self.st.dead = true,
            StmtKind::Return(v) => {
                if let Some(v) = v {
                    self.expr(*v);
                }
                self.st.dead = true;
            }
            StmtKind::Expr(e) => {
                self.expr(*e);
                if self.diverges(*e) {
                    self.st.dead = true;
                }
            }
        }
    }

    fn if_stmt(&mut self, cond: ExprId, then: BlockId, otherwise: &Option<Else>) {
        let (t, f) = self.cond_facts(cond);
        let s0 = self.st.clone();
        self.open(&t);
        self.block(then);
        let then_end = std::mem::replace(&mut self.st, s0);
        self.open(&f);
        match otherwise {
            Some(Else::Block(b)) => self.block(*b),
            Some(Else::If(s)) => self.stmt(*s, &mut Vec::new()),
            None => {}
        }
        let else_end = std::mem::take(&mut self.st);
        self.st = State::join(then_end, else_end);
    }

    /// Drops the narrowings the loop's body (and test) change; gives the state to go on from.
    fn enter_loop(&mut self, cond: Option<ExprId>, body: BlockId) -> State {
        let mut k = Kills {
            cx: self,
            out: Vec::new(),
        };
        walk_block(&self.f.parsed, body, &mut k);
        if let Some(c) = cond {
            walk_expr(&self.f.parsed, c, &mut k);
        }
        let kills = k.out;
        self.st.facts.retain(|f| !kills.iter().any(|p| f.ended_by(p)));
        self.st.clone()
    }

    fn loop_body(&mut self, facts: &[Place], body: BlockId) {
        self.open(facts);
        self.loop_depth += 1;
        self.block(body);
        self.loop_depth -= 1;
    }

    /// `[inout.one-place]`: a write whose place goes through a map entry, with a value that passes
    /// that map (or a place holding it) as `inout`: the value may change the map the place names.
    fn map_write_conflict(&mut self, target: ExprId, value: ExprId) {
        let mut holders: Vec<Place> = Vec::new();
        let mut e = self.peel(target);
        loop {
            match &self.ast()[e].kind {
                ExprKind::Index { object, .. } => {
                    if matches!(
                        self.f.expr(e).map(|i| &i.res),
                        Some(Res::Index(IndexKind::Map | IndexKind::MapKnown))
                    ) && let Some(p) = self.change_place(*object)
                    {
                        holders.push(p);
                    }
                    e = self.peel(*object);
                }
                ExprKind::Member { object, .. } => e = self.peel(*object),
                _ => break,
            }
        }
        if holders.is_empty() {
            return;
        }
        struct Calls<'c, 'a> {
            cx: &'c Cx<'a>,
            found: Vec<(ExprId, Place)>,
        }
        impl Visitor for Calls<'_, '_> {
            fn expr(&mut self, id: ExprId) {
                if let Some(ExprInfo { res: Res::Call(c), .. }) = self.cx.f.expr(id) {
                    for a in c.args.iter().filter(|a| a.inout) {
                        if let Some(p) = self.cx.change_place(a.expr) {
                            self.found.push((a.expr, p));
                        }
                    }
                }
            }
        }
        let mut v = Calls {
            cx: self,
            found: Vec::new(),
        };
        walk_expr(&self.f.parsed, value, &mut v);
        let found = v.found;
        for (arg, p) in found {
            if holders.iter().any(|h| h.overlaps(&p)) {
                let (a, t) = (self.render(arg), self.render(target));
                let span = self.ast()[arg].span;
                self.err(
                    span,
                    codes::OVERLAPPING_PLACES,
                    format!("This call may change `{a}`, the map that the place `{t}` goes through."),
                    "The value must not change the map the place names. Compute it into a `let` first, then assign.",
                );
                return;
            }
        }
    }

    fn assign(&mut self, op: AssignOp, target: ExprId, value: ExprId) {
        self.map_write_conflict(target, value);
        self.expr(value);
        let t = self.peel(target);
        if op == AssignOp::Set
            && matches!(self.ast()[t].kind, ExprKind::Ident(_))
            && let Some(Res::Local(id)) = self.f.expr(t).map(|i| &i.res)
            && self.local(*id).is_some_and(|l| l.late_init)
        {
            self.assign_late(*id, self.ast()[t].span);
            return;
        }
        self.expr(target);
        if let Some(p) = self.change_place(target) {
            self.kill(p);
        }
    }

    /// `[settle.definite]`: assigned once, and not in a loop that is inside its scope.
    fn assign_late(&mut self, id: LocalId, span: Span) {
        let name = self.local(id).map_or(String::new(), |l| l.name.clone());
        if !self.st.dead && !self.poisoned.contains(&id.0) {
            if self.loop_depth > self.decl_depth.get(&id.0).copied().unwrap_or(0) {
                self.poisoned.insert(id.0);
                self.err(
                    span,
                    codes::ASSIGNED_TWICE,
                    format!("`{name}` is assigned inside a loop, which may run it more than once or not at all."),
                    "Declare it with `var`, or assign it outside the loop.",
                );
            } else if self.st.may.contains(&id.0) {
                self.poisoned.insert(id.0);
                self.err(
                    span,
                    codes::ASSIGNED_TWICE,
                    format!("`{name}` may already be assigned here: a `let` is assigned exactly once."),
                    "Declare it with `var` if it changes, or assign it once in each branch.",
                );
            }
        }
        self.st.must.insert(id.0);
        self.st.may.insert(id.0);
    }

    /// A read of a `let x: T` needs it assigned on every path to here.
    pub(crate) fn read_local(&mut self, id: LocalId, span: Span) {
        if self.st.dead || self.st.must.contains(&id.0) || self.poisoned.contains(&id.0) {
            return;
        }
        let Some(l) = self.local(id) else {
            return;
        };
        if l.late_init {
            self.poisoned.insert(id.0);
            self.err(
                span,
                codes::NOT_ASSIGNED,
                format!("`{}` is read before it is assigned on every path.", l.name),
                "Assign it in every branch of an `if` and every arm of a `match` before this, or give it a value where it is declared.",
            );
        }
    }
}
