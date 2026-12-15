//! Statements: `let`, assignment (place, then value, then store), `if`, `match` to `Switch` (or
//! `TryCall` on a failing call), the loops and `return`.

use super::R;
use super::fx::Fx;
use crate::ir::*;
use crate::types::{Ty, TypeId};
use bench_check::{ExprInfo, MatchKind, PatInfo, Res, StmtInfo};
use bench_syntax::ast::{
    AssignOp, BinaryOp, BindingPattern, Body, ExprId as AExpr, ExprKind as K, MatchArm, StmtId as AStmt, StmtKind as S,
};
use wb_base::Span;

/// Where a value-producing `match` leaves its value.
type Result_ = Option<LocalId>;

impl Fx<'_, '_> {
    pub fn stmts_of_block(&mut self, b: bench_syntax::ast::BlockId) -> R<()> {
        let ids: Vec<AStmt> = self.cfile().parsed.ast[b].stmts.clone();
        for s in ids {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn block_of(&mut self, b: bench_syntax::ast::BlockId) -> R<BlockId> {
        self.block(|fx| fx.stmts_of_block(b))
    }

    pub fn stmt(&mut self, sid: AStmt) -> R<()> {
        let c = self.cfile();
        let st = &c.parsed.ast[sid];
        let sp = st.span;
        self.at(sp);
        match &st.kind {
            S::Let {
                pattern,
                decl_type: _,
                value,
                ..
            } => self.let_stmt(sid, pattern, *value, sp),
            S::Assign { op, target, value } => self.assign(*op, *target, *value, sp),
            S::If { cond, then, otherwise } => {
                self.refuse_fail_position(*cond)?;
                let cond = self.expr(*cond)?;
                let then = self.block_of(*then)?;
                let els = match otherwise {
                    None => self.fb.block(vec![]),
                    Some(bench_syntax::ast::Else::Block(b)) => self.block_of(*b)?,
                    Some(bench_syntax::ast::Else::If(s)) => {
                        let s = *s;
                        self.block(|fx| fx.stmt(s))?
                    }
                };
                self.at(sp);
                self.emit(StmtKind::If { cond, then, els });
                Ok(())
            }
            S::Match { subject, arms } => {
                let kind = match c.stmt(sid) {
                    Some(StmtInfo::Match(k)) => *k,
                    _ => return Err(self.internal(sp, "a match the checker did not classify")),
                };
                self.lower_match(*subject, arms, kind, None, sp)
            }
            S::For { binding, iter, body } => self.for_stmt(sid, binding, *iter, *body, sp),
            S::While { cond, body } => self.while_stmt(*cond, *body, sp),
            S::Break => {
                let l = self.innermost(sp)?;
                self.emit(StmtKind::Break(l));
                Ok(())
            }
            S::Continue => {
                let l = self.innermost(sp)?;
                self.emit(StmtKind::Continue(l));
                Ok(())
            }
            S::Return(None) => {
                self.emit(StmtKind::Return(None));
                Ok(())
            }
            S::Return(Some(e)) => {
                let result = self.result;
                if let Some(v) = self.arm_value(*e, result)? {
                    self.at(sp);
                    self.emit(StmtKind::Return(Some(v)));
                }
                Ok(())
            }
            S::Expr(e) => self.expr_stmt(*e, sp),
        }
    }

    fn innermost(&self, sp: Span) -> R<Label> {
        self.loops
            .last()
            .copied()
            .ok_or_else(|| self.internal(sp, "break or continue outside a loop"))
    }

    fn expr_stmt(&mut self, e: AExpr, sp: Span) -> R<()> {
        let mut x = e;
        while let K::Paren(i) = &self.cfile().parsed.ast[x].kind {
            x = *i;
        }
        match &self.cfile().parsed.ast[x].kind {
            K::Fail(inner) => self.fail_stmt(x, *inner),
            K::Try(inner) => {
                self.try_expr(*inner, sp)?;
                Ok(())
            }
            _ => {
                let v = self.expr(e)?;
                self.at(sp);
                // A change gave its unit marker and a `removeFirst` its local: nothing to run.
                let pure = matches!(
                    self.fb.get_expr(v).kind,
                    ExprKind::None | ExprKind::Local(_) | ExprKind::Lit(_)
                );
                if !pure {
                    self.emit(StmtKind::Eval(v));
                }
                Ok(())
            }
        }
    }

    fn let_stmt(&mut self, sid: AStmt, pattern: &BindingPattern, value: Option<AExpr>, sp: Span) -> R<()> {
        let Some(StmtInfo::Let(locals)) = self.cfile().stmt(sid) else {
            return Err(self.internal(sp, "a let the checker did not number"));
        };
        match pattern {
            BindingPattern::Name(_) => {
                let l = locals[0];
                // A function assigned later is a local of the closure union of its signature.
                if self.lw.is_func(self.src, self.local_info(l, sp)?.ty)
                    && let Some(v) = value
                {
                    return self.bind_fnval(l, v);
                }
                // A local the checker typed an error (a fail operand made it unknown): the
                // value lowers to a fail operand's placeholder, which carries the type; the
                // failure rises before the local is read, so the local's own type never matters.
                let err_ty = matches!(
                    self.c.types.kind(self.local_info(l, sp)?.ty),
                    bench_check::TyKind::Error | bench_check::TyKind::Never
                );
                if err_ty && let Some(v) = value {
                    let init = self.expr(v)?;
                    let it = self.ety(init);
                    let ir = self.declare_as(l, it, sp)?;
                    self.at(sp);
                    self.emit(StmtKind::Let(ir, init));
                    return Ok(());
                }
                let ir = self.declare(l, sp)?;
                let ty = self.fb.local_ty(ir);
                match value {
                    Some(v) => {
                        let init = self.expr_as(v, ty)?;
                        self.at(sp);
                        self.emit(StmtKind::Let(ir, init));
                    }
                    // Assigned later on every path (the flow pass proves it): no value yet.
                    None => {
                        self.at(sp);
                        self.emit(StmtKind::Declare(ir));
                    }
                }
                Ok(())
            }
            BindingPattern::Tuple { items, .. } => {
                let Some(v) = value else {
                    for (i, _) in items.iter().enumerate() {
                        let ir = self.declare(locals[i], sp)?;
                        self.at(sp);
                        self.emit(StmtKind::Declare(ir));
                    }
                    return Ok(());
                };
                let init = self.expr(v)?;
                let tmp = self.spill("t", init);
                let ExprKind::Local(_) = self.fb.get_expr(tmp).kind else {
                    return Err(self.internal(sp, "spill did not give a local"));
                };
                let tt = self.ety(tmp);
                let Ty::Tuple(tys) = self.kind(tt) else {
                    return Err(self.internal(sp, "a tuple pattern over a non-tuple"));
                };
                for (i, _) in items.iter().enumerate() {
                    let ir = self.declare(locals[i], sp)?;
                    self.at(sp);
                    let base = self.e(
                        tt,
                        ExprKind::Local(match self.fb.get_expr(tmp).kind {
                            ExprKind::Local(l) => l,
                            _ => ir,
                        }),
                    );
                    let item = self.e(tys[i], ExprKind::Item(base, i as u32));
                    self.emit(StmtKind::Let(ir, item));
                }
                Ok(())
            }
        }
    }

    fn assign(&mut self, op: AssignOp, target: AExpr, value: AExpr, sp: Span) -> R<()> {
        let (place, inserts) = self.with_inserts(|fx| fx.place_of(target))?;
        let pt = self.place_type(&place, sp)?;
        let mut v = self.expr_as(value, pt)?;
        self.at(sp);
        if !inserts.is_empty() && !self.is_simple(v) {
            v = self.spill("v", v);
        }
        let (before, own) = if op == AssignOp::Set {
            (&inserts[..], None)
        } else {
            self.split_own_entry(&inserts, &place)
        };
        if op == AssignOp::Set {
            self.check_value_write(target, value, &place, &mut v, sp)?;
        }
        self.flush_inserts(before, sp);
        // The own entry's key may now be held by a parent's stored default.
        let own = match (own, inserts.last()) {
            (Some((_, default)), Some(last)) if inserts.len() > 1 => Some((self.retest(last, sp), default)),
            _ => own,
        };
        if op != AssignOp::Set {
            // The value runs before the old one is read and the store checks its index. A call in
            // it may change the target (`x += f(&x)`), so even a plain local's old value is read
            // after it, not as the operand to its left.
            if (!place.path.is_empty() && !self.is_simple(v)) || self.contains_call(v) {
                v = self.spill("v", v);
            }
            let mut old = if place.path.is_empty() {
                self.e(pt, ExprKind::Local(place.local))
            } else {
                self.e(pt, ExprKind::Read(place.clone()))
            };
            if let Some((missing, default)) = own {
                let bool_ = self.tys().bool_();
                let opt = self.tys().opt(pt);
                let cond = self.e(bool_, ExprKind::Local(missing));
                let held = self.e(opt, ExprKind::Local(default));
                let d = self.e(pt, ExprKind::Unwrap(held));
                old = self.e(pt, ExprKind::Select { cond, a: d, b: old });
            }
            let bop = match op {
                AssignOp::Add => BinaryOp::Add,
                AssignOp::Sub => BinaryOp::Sub,
                AssignOp::Mul => BinaryOp::Mul,
                AssignOp::Div => BinaryOp::Div,
                _ => BinaryOp::Rem,
            };
            v = self.arith(bop, old, v, pt, sp)?;
        }
        self.at(sp);
        self.emit(StmtKind::Set(place.clone(), v));
        self.refresh(&place, sp)
    }

    /// `[decide.value-write]`: `<m>[<c>] = <v>` with `<c>` an untyped name and `<v>` a `<Name>.Value`
    /// traps `name-type` unless the value is of a type `<c>` carries (bench-eval's
    /// `check_value_write`). The types are the lowered Program's, in a constant table the
    /// `nameType` primitive reads.
    fn check_value_write(&mut self, target: AExpr, value: AExpr, place: &Place, v: &mut ExprId, sp: Span) -> R<()> {
        let c: &bench_check::Checked = self.c;
        let vt = self.info(value)?.ty;
        let bench_check::TyKind::NameValue(kind) = *c.types.kind(c.types.optional_inner(vt).unwrap_or(vt)) else {
            return Ok(());
        };
        let K::Index { index, .. } = &self.cfile().parsed.ast[target].kind else {
            return Ok(());
        };
        if !matches!(c.types.kind(self.info(*index)?.ty), bench_check::TyKind::NameKind(_)) {
            return Ok(());
        }
        let Some(Step::Entry(key)) = place.path.last() else {
            return Ok(());
        };
        let key = *key;
        let (table, table_ty) = self
            .lw
            .name_type_table(kind, super::src_span(self.file, self.espan(target)))?;
        let held = self.ety(*v);
        let l = self.spill_local("w", *v);
        let str_ = self.tys().str_();
        let unit = self.tys().unit();
        let args = vec![
            self.e(table_ty, ExprKind::Const(table)),
            self.e(str_, ExprKind::Local(key)),
            self.e(held, ExprKind::Local(l)),
        ];
        self.at(sp);
        let call = self.e(
            unit,
            ExprKind::Prim {
                op: PrimOp::new("nameType"),
                args,
            },
        );
        self.emit(StmtKind::Eval(call));
        *v = self.e(held, ExprKind::Local(l));
        Ok(())
    }

    // ---- loops ----

    fn label(&mut self) -> Label {
        self.next_label += 1;
        Label(self.next_label - 1)
    }

    fn loop_body(&mut self, label: Label, f: impl FnOnce(&mut Self) -> R<()>) -> R<BlockId> {
        self.loops.push(label);
        let r = self.block(f);
        self.loops.pop();
        r
    }

    /// A `while` whose test needs statements (`while try t(n)`) puts them in the `While`'s test
    /// block, which runs each pass ahead of the condition; bench-eval charges the pass after the
    /// test too, so the IR's `While` does (a pass that ends the loop costs nothing).
    fn while_stmt(&mut self, cond: AExpr, body: bench_syntax::ast::BlockId, sp: Span) -> R<()> {
        self.refuse_fail_position(cond)?;
        let label = self.label();
        let (c, pre) = self.capture(|fx| fx.expr(cond))?;
        let test = self.fb.block(pre);
        let body = self.loop_body(label, |fx| fx.stmts_of_block(body))?;
        self.at(sp);
        self.emit(StmtKind::While {
            label,
            test,
            cond: c,
            body,
        });
        Ok(())
    }

    fn for_stmt(
        &mut self,
        sid: AStmt,
        binding: &BindingPattern,
        iter: AExpr,
        body: bench_syntax::ast::BlockId,
        sp: Span,
    ) -> R<()> {
        let Some(StmtInfo::For { locals, .. }) = self.cfile().stmt(sid) else {
            return Err(self.internal(sp, "a for the checker did not number"));
        };
        let label = self.label();
        if let K::Range { start, end } = &self.cfile().parsed.ast[iter].kind {
            let es = self.in_order(&[*start, *end], |fx, x| fx.expr(x))?;
            let counter = self.declare(locals[0], sp)?;
            let body = self.loop_body(label, |fx| fx.stmts_of_block(body))?;
            self.at(sp);
            self.emit(StmtKind::ForRange {
                label,
                counter,
                start: es[0],
                end: es[1],
                body,
            });
            return Ok(());
        }
        let source = self.expr(iter)?;
        let st = self.ety(source);
        let elem = match self.kind(st) {
            Ty::List { elem, .. } | Ty::Set { elem } => elem,
            Ty::Bytes => self.tys().int(crate::types::IntTy::U8),
            Ty::Map { key, val, .. } => self.tys().tuple(vec![key, val]),
            _ => return Err(self.internal(sp, "a for over a type that cannot be looped over")),
        };
        let (bind, prelude) = match binding {
            BindingPattern::Name(_) => (self.declare(locals[0], sp)?, Vec::new()),
            BindingPattern::Tuple { items, .. } => {
                let tmp = self.local("item", elem);
                let Ty::Tuple(tys) = self.kind(elem) else {
                    return Err(self.internal(sp, "a tuple pattern over a non-tuple item"));
                };
                let mut pre = Vec::new();
                for (i, _) in items.iter().enumerate() {
                    pre.push((self.declare(locals[i], sp)?, tys[i], i as u32));
                }
                (tmp, pre)
            }
        };
        let body = self.loop_body(label, |fx| {
            for (l, ty, i) in &prelude {
                fx.at(sp);
                let base = fx.e(elem, ExprKind::Local(bind));
                let item = fx.e(*ty, ExprKind::Item(base, *i));
                fx.emit(StmtKind::Let(*l, item));
            }
            fx.stmts_of_block(body)
        })?;
        self.at(sp);
        self.emit(StmtKind::ForEach {
            label,
            binding: bind,
            source,
            body,
        });
        Ok(())
    }

    // ---- match ----

    /// A `match` in an expression: its value is a result local set by each arm (a unit match,
    /// whose arms are blocks, has none).
    pub fn match_expr(&mut self, subject: AExpr, arms: &[MatchArm], id: AExpr, t: TypeId, sp: Span) -> R<ExprId> {
        let Some(ExprInfo {
            res: Res::Match(kind), ..
        }) = self.cfile().expr(id)
        else {
            return Err(self.internal(sp, "a match the checker did not classify"));
        };
        let kind = *kind;
        if matches!(self.kind(t), Ty::Unit) {
            self.lower_match(subject, arms, kind, None, sp)?;
            let unit = self.tys().unit();
            return Ok(self.e(unit, ExprKind::None));
        }
        let res = self.local("r", t);
        self.at(sp);
        self.emit(StmtKind::Declare(res));
        self.lower_match(subject, arms, kind, Some(res), sp)?;
        self.at(sp);
        Ok(self.e(t, ExprKind::Local(res)))
    }

    fn arm_body(&mut self, body: Body, result: Result_, sp: Span) -> R<()> {
        match body {
            Body::Block(b) => self.stmts_of_block(b),
            Body::Expr(e) => match result {
                Some(res) => {
                    let ty = self.fb.local_ty(res);
                    if let Some(v) = self.arm_value(e, ty)? {
                        self.at(sp);
                        self.emit(StmtKind::Set(Place::local(res), v));
                    }
                    Ok(())
                }
                None => self.expr_stmt(e, sp),
            },
        }
    }

    pub fn lower_match(
        &mut self,
        subject: AExpr,
        arms: &[MatchArm],
        kind: MatchKind,
        result: Result_,
        sp: Span,
    ) -> R<()> {
        // A match scrutinee wants a type of its own: an expression whose type a fail inside it
        // left unknown is refused by name, as the bare `fail(...)` does (a failing match's
        // subject is a call, which carries its type).
        self.refuse_fail_position(subject)?;
        if kind == MatchKind::Failing {
            return self.match_failing(subject, arms, result, sp);
        }
        let on = self.expr(subject)?;
        let on = self.spill("m", on);
        let ot = self.ety(on);
        let mut out: Vec<Arm> = Vec::new();
        let mut default: Option<BlockId> = None;
        for arm in arms {
            for pat in &arm.patterns {
                let info = self.cfile().pattern(*pat).cloned();
                let asp = arm.span;
                match info {
                    Some(PatInfo::Wildcard) => {
                        let b = self.block(|fx| fx.arm_body(arm.body, result, asp))?;
                        default = Some(b);
                    }
                    Some(PatInfo::Case { index, binders, .. }) => {
                        let fields = match self.kind(ot) {
                            Ty::Union { cases, .. } => cases.get(index as usize).map(|c| c.fields.clone()),
                            _ => None,
                        }
                        .ok_or_else(|| self.internal(asp, "a case pattern over a non-union"))?;
                        let mut binds = Vec::new();
                        for (j, f) in fields.iter().enumerate() {
                            match binders.iter().find(|(fi, _)| *fi as usize == j) {
                                Some((_, l)) => binds.push(self.declare(*l, asp)?),
                                None => binds.push(self.local("_", f.ty)),
                            }
                        }
                        let b = self.block(|fx| fx.arm_body(arm.body, result, asp))?;
                        out.push(Arm {
                            pat: Pat::Tag(index),
                            binds,
                            body: b,
                        });
                    }
                    Some(PatInfo::EnumMember { index, .. }) => {
                        let b = self.block(|fx| fx.arm_body(arm.body, result, asp))?;
                        out.push(Arm {
                            pat: Pat::Tag(index),
                            binds: vec![],
                            body: b,
                        });
                    }
                    Some(PatInfo::Literal) => {
                        let PatternKindLit(lit) = self.pattern_literal(*pat, asp)?;
                        let b = self.block(|fx| fx.arm_body(arm.body, result, asp))?;
                        out.push(Arm {
                            pat: lit,
                            binds: vec![],
                            body: b,
                        });
                    }
                    _ => return Err(self.internal(asp, "a pattern the match kind does not take")),
                }
            }
        }
        self.at(sp);
        self.emit(StmtKind::Switch { on, arms: out, default });
        Ok(())
    }

    fn pattern_literal(&mut self, pat: bench_syntax::ast::PatternId, sp: Span) -> R<PatternKindLit> {
        let bench_syntax::ast::PatternKind::Literal(e) = &self.cfile().parsed.ast[pat].kind else {
            return Err(self.internal(sp, "a literal pattern that is not one"));
        };
        Ok(PatternKindLit(match &self.cfile().parsed.ast[*e].kind {
            K::Int { value, raw } => Pat::Int(bench_syntax::lexer::int_value(raw, *value) as i64),
            K::Char(Some(c)) => Pat::Char(*c),
            K::String(parts) => Pat::Str(
                parts
                    .iter()
                    .map(|p| match p {
                        bench_syntax::ast::StringPart::Text { value, .. } => value.as_str(),
                        bench_syntax::ast::StringPart::Interp { .. } => "",
                    })
                    .collect(),
            ),
            _ => return Err(self.internal(sp, "a literal pattern of another form")),
        }))
    }

    /// `match <failing call> { .ok(v) => ... .failed(e) => ... }`.
    fn match_failing(&mut self, subject: AExpr, arms: &[MatchArm], result: Result_, sp: Span) -> R<()> {
        let ft = self.call_fails(subject, sp)?;
        let call = self.expr(subject)?;
        let Some(ft) = ft else {
            return Err(self.internal(sp, "a failing match over a call that cannot fail"));
        };
        let mut ok_arm: Option<(Option<bench_check::LocalId>, &MatchArm)> = None;
        let mut fail_arm: Option<(Option<bench_check::LocalId>, &MatchArm)> = None;
        for arm in arms {
            for pat in &arm.patterns {
                match self.cfile().pattern(*pat) {
                    Some(PatInfo::Ok(b)) => ok_arm = Some((*b, arm)),
                    Some(PatInfo::Failed(b)) => fail_arm = Some((*b, arm)),
                    _ => return Err(self.internal(arm.span, "a pattern other than .ok and .failed")),
                }
            }
        }
        let (Some((ok_b, ok_arm)), Some((fail_b, fail_arm))) = (ok_arm, fail_arm) else {
            return Err(self.internal(sp, "a failing match without both arms"));
        };
        let ct = self.ety(call);
        let unit = matches!(self.kind(ct), Ty::Unit);
        let ok = match ok_b {
            Some(l) => Some(self.declare(l, sp)?),
            None if unit => None,
            None => Some(self.local("ok", ct)),
        };
        let err = match fail_b {
            Some(l) => self.declare(l, sp)?,
            None => self.local("err", ft),
        };
        let places = self.pending_refresh.remove(&call).unwrap_or_default();
        let on_ok = self.block(|fx| {
            fx.refresh_all(&places, sp)?;
            fx.arm_body(ok_arm.body, result, ok_arm.span)
        })?;
        let on_fail = self.block(|fx| {
            fx.refresh_all(&places, sp)?;
            fx.arm_body(fail_arm.body, result, fail_arm.span)
        })?;
        self.at(sp);
        self.emit(StmtKind::TryCall {
            call,
            ok,
            on_ok,
            err,
            on_fail,
        });
        Ok(())
    }

    /// The failure type of the call an expression is (through parentheses), from the checker.
    fn call_fails(&mut self, x: AExpr, sp: Span) -> R<Option<TypeId>> {
        let mut x = x;
        while let K::Paren(i) = &self.cfile().parsed.ast[x].kind {
            x = *i;
        }
        let fails = match &self.info(x)?.res {
            Res::Call(ci) => ci.fails,
            _ => bench_check::Fails::No,
        };
        Ok(match fails {
            bench_check::Fails::No => None,
            bench_check::Fails::Message => Some(self.tys().str_()),
            bench_check::Fails::Of(t) => Some(self.ty(t, sp)?),
        })
    }
}

struct PatternKindLit(Pat);
