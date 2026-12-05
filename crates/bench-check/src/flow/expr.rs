//! Expressions: narrowing uses, the places a condition opens, lambdas, marks on failing calls.

use super::place::{Mode, Place};
use super::state::State;
use super::{Cx, codes};
use crate::checked::*;
use bench_syntax::ast::*;

impl Cx<'_> {
    pub(crate) fn expr(&mut self, e: ExprId) {
        let Some(info) = self.f.expr(e) else {
            return;
        };
        if self.uses.get(e.index()).copied().unwrap_or(false) {
            self.check_narrowed(e);
        }
        let ast = self.ast();
        match &ast[e].kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Char(_)
            | ExprKind::Bool(_)
            | ExprKind::None
            | ExprKind::Collection(_) => {}
            ExprKind::Ident(_) => {
                if let Res::Local(id) = info.res {
                    self.read_local(id, ast[e].span);
                }
            }
            ExprKind::String(parts) => {
                for p in parts {
                    if let StringPart::Interp { expr, .. } = p {
                        self.expr(*expr);
                    }
                }
            }
            ExprKind::Dot { args, .. } => {
                for a in args.iter().flatten() {
                    self.expr(a.value);
                }
            }
            ExprKind::AnonRecord(args) => {
                for a in args {
                    self.expr(a.value);
                }
            }
            ExprKind::List(items) | ExprKind::Tuple(items) => {
                for &i in items {
                    self.expr(i);
                }
            }
            ExprKind::Map(items) => {
                for &(k, v) in items {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Paren(i) | ExprKind::Fail(i) | ExprKind::Unary { operand: i, .. } => self.expr(*i),
            ExprKind::Try(i) => {
                self.mark(*i);
                self.expr(*i);
            }
            ExprKind::Lambda { body, .. } => self.lambda(e, info, *body),
            ExprKind::Binary { op, left, right } => match op {
                // The right side is walked knowing what the left opens, except what the left
                // itself changed (`<x> != none && <f>(&<x>) && <x> > 0`).
                BinaryOp::And => {
                    let (t, _) = self.cond_facts(*left);
                    self.scoped(&t, |cx| cx.expr(*right));
                }
                BinaryOp::Or => {
                    let (_, f) = self.cond_facts(*left);
                    self.scoped(&f, |cx| cx.expr(*right));
                }
                _ => {
                    self.expr(*left);
                    self.expr(*right);
                }
            },
            ExprKind::Is { operand, .. } => self.expr(*operand),
            ExprKind::Member { object, .. } => {
                let o = self.peel(*object);
                self.in_chain.insert(o);
                self.expr(*object)
            }
            ExprKind::Call { callee, args } => {
                self.expr(*callee);
                let is_site = matches!(&info.res, Res::Call(c) if matches!(c.target, CallTarget::Site));
                for a in args {
                    if is_site {
                        self.site_path(a.value);
                    } else {
                        self.expr(a.value);
                    }
                }
                if let Res::Call(c) = &info.res {
                    self.call(e, c);
                }
            }
            ExprKind::Index { object, index, default } => {
                let o = self.peel(*object);
                self.in_chain.insert(o);
                self.expr(*object);
                self.expr(*index);
                if let Some(d) = default {
                    self.expr(*d);
                }
            }
            ExprKind::IfExpr { cond, then, otherwise } => {
                let (t, f) = self.cond_facts(*cond);
                self.scoped(&t, |cx| cx.expr(*then));
                self.scoped(&f, |cx| cx.expr(*otherwise));
            }
            ExprKind::MatchExpr { subject, arms } => {
                self.mark(*subject);
                self.expr(*subject);
                for arm in arms {
                    self.scoped(&[], |cx| cx.arm_body(arm.body));
                }
            }
            ExprKind::Range { start, end } | ExprKind::Bounds { lo: start, hi: end } => {
                self.expr(*start);
                self.expr(*end);
            }
        }
    }

    /// An arm of a `match`: an expression or a block.
    pub(crate) fn arm_body(&mut self, b: Body) {
        match b {
            Body::Expr(e) => {
                self.expr(e);
                if self.diverges(e) {
                    self.st.dead = true;
                }
            }
            Body::Block(b) => self.block(b),
        }
    }

    /// `fail(...)` ends the path it stands on as a statement or an arm.
    pub(crate) fn diverges(&self, e: ExprId) -> bool {
        matches!(self.ast()[self.peel(e)].kind, ExprKind::Fail(_))
    }

    /// Walks `f` knowing `add` as well; what `f` changed, and what it added, is forgotten
    /// afterwards, except that every change ends a narrowing for good.
    pub(crate) fn scoped(&mut self, add: &[Place], f: impl FnOnce(&mut Self)) {
        let saved = self.st.clone();
        let mark = self.kill_log.len();
        self.open(add);
        f(self);
        self.restore(saved, mark);
    }

    /// Goes back to `saved`, dropping what the changes since `mark` ended.
    pub(crate) fn restore(&mut self, saved: State, mark: usize) {
        self.st = saved;
        let log = &self.kill_log[mark..];
        self.st.facts.retain(|f| !log.iter().any(|k| f.ended_by(k)));
    }

    /// A test is walked, then the places it opens when true and when false: not those the test
    /// itself changed.
    pub(crate) fn cond_facts(&mut self, cond: ExprId) -> (Vec<Place>, Vec<Place>) {
        let mark = self.kill_log.len();
        self.expr(cond);
        let (t, f) = self.facts(cond);
        let log = &self.kill_log[mark..];
        let keep = |v: Vec<Place>| v.into_iter().filter(|p| !log.iter().any(|k| p.ended_by(k))).collect();
        (keep(t), keep(f))
    }

    /// `[decide.narrowing-forms]`: the places a condition opens when it is true, and when false.
    pub(crate) fn facts(&self, e: ExprId) -> (Vec<Place>, Vec<Place>) {
        let ast = self.ast();
        match &ast[e].kind {
            ExprKind::Paren(i) => self.facts(*i),
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } => {
                let (t, f) = self.facts(*operand);
                (f, t)
            }
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::And => {
                    let (lt, lf) = self.facts(*left);
                    let (rt, rf) = self.facts(*right);
                    (union(lt, rt), intersect(lf, rf))
                }
                BinaryOp::Or => {
                    let (lt, lf) = self.facts(*left);
                    let (rt, rf) = self.facts(*right);
                    (intersect(lt, rt), union(lf, rf))
                }
                BinaryOp::Eq | BinaryOp::Ne => {
                    let place = if self.is_none(*right) {
                        self.place_of(*left, Mode::Narrowing)
                    } else if self.is_none(*left) {
                        self.place_of(*right, Mode::Narrowing)
                    } else {
                        None
                    };
                    match place {
                        Some(p) if *op == BinaryOp::Ne => (vec![p], Vec::new()),
                        Some(p) => (Vec::new(), vec![p]),
                        None => (Vec::new(), Vec::new()),
                    }
                }
                _ => (Vec::new(), Vec::new()),
            },
            _ => (Vec::new(), Vec::new()),
        }
    }

    fn is_none(&self, e: ExprId) -> bool {
        matches!(self.ast()[self.peel(e)].kind, ExprKind::None)
    }

    /// `site(<path>)` names where a value was written, it does not read it (`[settle.site-paths]`):
    /// a link of the path may be optional, so only the indexes (real reads) and the root are walked.
    fn site_path(&mut self, e: ExprId) {
        let mut cur = e;
        loop {
            match &self.ast()[cur].kind {
                ExprKind::Member { object, .. } | ExprKind::Paren(object) => cur = *object,
                ExprKind::Index { object, index, .. } => {
                    self.expr(*index);
                    cur = *object;
                }
                _ => {
                    self.expr(cur);
                    return;
                }
            }
        }
    }

    /// `[absent.narrowing]`: a `T?` used as a `T` must be opened by a test that holds here.
    fn check_narrowed(&mut self, e: ExprId) {
        let Some(p) = self.place_of(e, Mode::Narrowing) else {
            return;
        };
        if self.st.narrowed(&p) || self.refused.contains(&p) {
            return;
        }
        self.refused.push(p);
        let name = self.render(e);
        let span = self.ast()[e].span;
        self.err(
            span,
            codes::NOT_NARROWED,
            format!("`{name}` may be `none` here."),
            &format!(
                "Test it first (`if {name} != none {{ ... }}`, or return early on `{name} == none`), or give a fallback with `??`. A test holds until the next assignment to `{name}`."
            ),
        );
    }

    /// A `try` or a `match` subject marks the call it stands on (`try f(x).g` is the typing's
    /// refusal: `try` goes on the call itself).
    pub(crate) fn mark(&mut self, e: ExprId) {
        let e = self.peel(e);
        self.marked.insert(e);
    }

    /// `[fail.must-mark]` and the `inout` rules of a call.
    fn call(&mut self, e: ExprId, c: &CallInfo) {
        // Unreachable code is not checked.
        if self.st.dead {
            return;
        }
        if c.fails.can_fail() && !self.marked.contains(&e) {
            let span = self.ast()[e].span;
            let at = |p: usize, text: &str| wb_base::Edit {
                range: wb_base::Span::new(p, p),
                text: text.to_string(),
            };
            let edits = if c.fails != self.cur_fails {
                Vec::new()
            } else if self.in_chain.contains(&e) {
                vec![at(span.start, "(try "), at(span.end, ")")]
            } else {
                vec![at(span.start, "try ")]
            };
            self.err_edits(
                span,
                codes::UNMARKED_FAILURE,
                "This call can fail, and nothing says what happens then.".to_string(),
                "Write `try` before it to pass the failure up (in a function that fails with the same type), or take it apart with `match <call> { .ok(<v>) => ... .failed(<e>) => ... }`.",
                edits,
                wb_base::Applicability::Safe,
            );
        }
        self.inout_checks(c);
    }

    fn lambda(&mut self, e: ExprId, info: &ExprInfo, body: Body) {
        let Res::Lambda(l) = &info.res else {
            return;
        };
        let saved_fails = std::mem::replace(&mut self.cur_fails, l.fails);
        let saved = self.st.clone();
        let mark = self.kill_log.len();
        match body {
            Body::Expr(b) => self.expr(b),
            Body::Block(b) => {
                self.block(b);
                let span = self.ast()[e].span;
                self.must_return(l.ret, &span);
            }
        }
        self.restore(saved, mark);
        self.cur_fails = saved_fails;
    }
}

fn union(mut a: Vec<Place>, b: Vec<Place>) -> Vec<Place> {
    for p in b {
        if !a.contains(&p) {
            a.push(p);
        }
    }
    a
}

fn intersect(a: Vec<Place>, b: Vec<Place>) -> Vec<Place> {
    a.into_iter().filter(|p| b.contains(p)).collect()
}
