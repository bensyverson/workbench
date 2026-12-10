//! Statements and control. A loop is a `Block` (a `break` leaves it) around a `Loop`, with an
//! inner `Block` for the body (a `continue` leaves it, to the step and the next pass); the loops
//! are in `stmt_loops.rs`. Every block of statements is a scope: the counted locals bound in it are
//! dropped where it ends (`own.rs`).

use super::fx::Fx;
use super::own::Ev;
use super::shape::{slots_of, zeros};
use super::{NotCompiled, R};
use crate::layout::{Layout, Shape};
use crate::lir::{BinKind, Callee, Const, Op, Operand, ScalarTy, Stmt};
use bench_ir::{BlockId, ChangeOp, ExprKind, Pat, SrcSpan, StmtId, StmtKind};
use std::rc::Rc;

use ScalarTy::I32;

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Fx<'_, '_> {
    /// The statements of `b`, in the current scope.
    pub fn block(&mut self, b: BlockId) -> R<()> {
        let Some(stmts) = self.f.block(b) else {
            return self.err("bad block", super::none_span());
        };
        // The end of the known entry's window this block opened (`known.rs`).
        let mut mine = None;
        for (i, s) in stmts.iter().enumerate() {
            if mine == Some(i) {
                self.known = None;
                mine = None;
            }
            if self.known.is_none()
                && let Some((kn, end)) = self.known_window(stmts, i)
            {
                self.known = Some(kn);
                mine = Some(end);
            }
            let at = self.f.stmt(*s).map(|st| self.at(st.span));
            let outer = std::mem::replace(&mut self.em.op_at, at);
            let r = self.stmt(*s);
            self.em.op_at = outer;
            r?;
        }
        if mine.is_some() {
            self.known = None;
        }
        Ok(())
    }

    /// A block of its own scope, as a LIR block id.
    pub fn sub(&mut self, b: BlockId) -> R<crate::lir::BlockId> {
        self.em.open();
        self.push_scope();
        let r = self.block(b);
        self.pop_scope(super::none_span());
        let id = self.em.close();
        r.map(|()| id)
    }

    /// An expression whose owned value is bound or stored: made owned.
    pub fn owned_expr(&mut self, e: bench_ir::ExprId, span: SrcSpan) -> R<Vec<Operand>> {
        let ev = self.ev(e)?;
        let ty = self.ty_of(e);
        self.own(ev, ty, span)
    }

    fn stmt(&mut self, s: StmtId) -> R<()> {
        let f = self.f;
        let Some(st) = f.stmt(s) else {
            return self.err("bad statement", super::none_span());
        };
        let span = st.span;
        if self.em.depth() > 400 {
            return self.err("control nesting", span);
        }
        match &st.kind {
            StmtKind::Let(l, e) => {
                let ev = self.ev(*e)?;
                // A borrowed value of unwritten owners, bound to an unwritten local, stays
                // borrowed: no count, and nothing to drop at the scope's end (`borrow.rs`).
                let v = if !ev.owned && self.unwritten(*l) && self.stable(*e) {
                    ev.vals
                } else {
                    let v = self.own(ev, self.ty_of(*e), span)?;
                    self.bind(*l, span)?;
                    v
                };
                let t = self.local_slots(*l, span)?;
                self.assign(&t, &v);
            }
            StmtKind::Set(p, e) => {
                let v = self.owned_expr(*e, span)?;
                self.write_place(p, &v, span)?;
            }
            StmtKind::Declare(l) => {
                self.bind(*l, span)?;
                self.local_slots(*l, span)?;
            }
            StmtKind::Change { op, place, args, dst } => match (op, dst) {
                (ChangeOp::Push, None) => self.push(place, args, span, s)?,
                (ChangeOp::Insert | ChangeOp::Remove, None) => self.keyed_change(*op, place, args, span)?,
                (ChangeOp::SwapAt | ChangeOp::Truncate, None) => self.list_change(*op, place, args, None, span)?,
                (ChangeOp::RemoveFirst | ChangeOp::RemoveLast, d) => {
                    self.list_change(*op, place, args, *d, span)?;
                }
                (ChangeOp::Next, d) => self.rng_next(place, *d, span)?,
                _ => return self.err(format!("change {}", op.name()), span),
            },
            StmtKind::Eval(e) => {
                let ev = self.ev(*e)?;
                let ty = self.ty_of(*e);
                self.release(&ev, ty, span)?;
            }
            StmtKind::If { cond, then, els } => {
                let c = self.expr(*cond)?[0];
                let then = self.sub(*then)?;
                let els = self.sub(*els)?;
                self.em.emit(Stmt::If {
                    cond: c,
                    then,
                    els: Some(els),
                });
            }
            StmtKind::Switch { on, arms, default } => self.switch(*on, arms, *default, span)?,
            StmtKind::ForRange {
                label,
                counter,
                start,
                end,
                body,
            } => self.for_range(*label, *counter, *start, *end, *body, span)?,
            StmtKind::ForEach {
                label,
                binding,
                source,
                body,
            } => self.for_each(*label, *binding, *source, *body, span)?,
            StmtKind::While {
                label,
                test,
                cond,
                body,
            } => self.while_loop(*label, *test, *cond, *body, span)?,
            StmtKind::Loop { label, body } => self.plain_loop(*label, *body, span)?,
            StmtKind::Break(l) | StmtKind::Continue(l) => {
                let (Some((brk, cont)), Some((from_break, from_cont))) =
                    (self.loops.get(l).copied(), self.loop_scopes.get(l).copied())
                else {
                    return self.err("break outside a loop", span);
                };
                let is_break = matches!(st.kind, StmtKind::Break(_));
                self.drop_scopes(if is_break { from_break } else { from_cont }, true, span);
                self.em.emit(Stmt::Br(if is_break { brk } else { cont }));
            }
            StmtKind::Return(e) => {
                let v = match e {
                    Some(e) => self.owned_expr(*e, span)?,
                    None => Vec::new(),
                };
                self.ret(v, None)?;
            }
            StmtKind::Fail(e) => {
                let v = self.owned_expr(*e, span)?;
                let zero = zeros(&self.lay_of(f.result, span)?.flat);
                self.ret(zero, Some(v))?;
            }
            StmtKind::TryCall {
                call,
                ok,
                on_ok,
                err,
                on_fail,
            } => {
                let Some(x) = f.expr(*call) else {
                    return self.err("bad call", span);
                };
                let ExprKind::Call { func, args } = &x.kind else {
                    return self.err("try of a non-call", span);
                };
                let (status, res, fail) = self.call(*func, args, x.span)?;
                // `ok` outlives the statement when `on_fail` leaves, so both bind in this scope.
                self.bind(*err, span)?;
                if let Some(o) = ok {
                    self.bind(*o, span)?;
                }
                self.em.open();
                let t = self.local_slots(*err, span)?;
                self.assign(&t, &fail);
                self.push_scope();
                self.block(*on_fail)?;
                self.pop_scope(span);
                let then = self.em.close();
                self.em.open();
                if let Some(o) = ok {
                    let t = self.local_slots(*o, span)?;
                    self.assign(&t, &res);
                }
                self.push_scope();
                self.block(*on_ok)?;
                self.pop_scope(span);
                let els = self.em.close();
                self.em.emit(Stmt::If {
                    cond: status,
                    then,
                    els: Some(els),
                });
            }
        }
        Ok(())
    }

    fn switch(
        &mut self,
        on: bench_ir::ExprId,
        arms: &[bench_ir::Arm],
        default: Option<BlockId>,
        span: SrcSpan,
    ) -> R<()> {
        let ev: Ev = self.ev(on)?;
        let subject_holds = ev.owned || self.stable(on);
        let v = ev.vals.clone();
        let ty = self.ty_of(on);
        let lay = self.lay_of(ty, span)?;
        // A boxed subject's tag and fields are read from its box.
        let (open, sv): (Rc<Layout>, Vec<Operand>) = if self.is_boxed_ty(ty) {
            self.open_box(v[0], ty, span)?
        } else {
            (lay.clone(), v.clone())
        };
        let shapes: Vec<Vec<Shape>> = match &open.shape {
            Shape::Union { cases, .. } => cases.clone(),
            _ => Vec::new(),
        };
        let end = self.em.label();
        // A temporary subject lives, and is dropped, with the whole `switch`.
        self.push_scope();
        if ev.owned && lay.shape.has_pointers() {
            let held = self.em.locals_of(&lay.flat);
            self.assign(&held, &v);
            self.bind_temp(held, lay.clone());
        }
        self.em.open();
        for arm in arms {
            let hit = match &arm.pat {
                Pat::Str(text) => {
                    let Some(addr) = self.lw.data_block(ty, &bench_ir::Value::Str(text.clone())) else {
                        return self.err("switch on a string", span);
                    };
                    let f = self.lw.str_eq_func();
                    let d = self.em.local(I32);
                    self.em.emit(Stmt::Call {
                        dsts: vec![d],
                        callee: Callee::Func(f),
                        args: vec![sv[0], c32(addr as i32)],
                    });
                    Operand::Local(d)
                }
                pat => {
                    let want = match pat {
                        Pat::Tag(i) => *i as i32,
                        Pat::Int(n) => *n as i32,
                        Pat::Char(c) => *c as i32,
                        Pat::Str(_) => 0,
                    };
                    if self.operand_ty(sv[0]) == crate::lir::ScalarTy::I64 {
                        let n = if let Pat::Int(n) = pat { *n } else { 0 };
                        let k = Operand::Const(crate::lir::Const::I64(n));
                        self.em
                            .tmp(I32, Op::Bin(BinKind::Eq, crate::lir::ScalarTy::I64, sv[0], k))
                    } else {
                        self.em.tmp(I32, Op::Bin(BinKind::Eq, I32, sv[0], c32(want)))
                    }
                }
            };
            self.em.open();
            self.push_scope();
            if let (Pat::Tag(i), Some(fields)) = (&arm.pat, shapes.get(arm_index(&arm.pat))) {
                let _ = i;
                for (bind, p) in arm.binds.iter().zip(fields) {
                    let t = self.local_slots(*bind, span)?;
                    let vals: Vec<Operand> = slots_of(p).into_iter().map(|s| sv[s as usize]).collect();
                    // A payload of a subject that holds still (the switch's own temporary, or a
                    // read of unwritten owners) is borrowed by an unwritten binding.
                    if !(self.unwritten(*bind) && subject_holds) {
                        self.bind(*bind, span)?;
                        self.dup_vals(p, &sv, span);
                    }
                    self.assign(&t, &vals);
                }
            } else if !arm.binds.is_empty() {
                return self.err("binders of a non-union arm", span);
            }
            self.block(arm.body)?;
            self.pop_scope(span);
            // Leaving through the end label drops the subject's scope after it.
            self.em.emit(Stmt::Br(end));
            let then = self.em.close();
            self.em.emit(Stmt::If {
                cond: hit,
                then,
                els: None,
            });
        }
        if let Some(d) = default {
            self.push_scope();
            self.block(d)?;
            self.pop_scope(span);
        }
        let body = self.em.close();
        self.em.emit(Stmt::Block { label: end, body });
        self.pop_scope(span);
        Ok(())
    }
}

fn arm_index(p: &Pat) -> usize {
    match p {
        Pat::Tag(i) => *i as usize,
        _ => 0,
    }
}

#[allow(dead_code)]
fn unused(_: NotCompiled) {}
