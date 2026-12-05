//! Statements and control. A loop is a `Block` (a `break` leaves it) around a `Loop`, with an
//! inner `Block` for the body (a `continue` leaves it, to the step and the next pass).

use super::fx::Fx;
use super::shape::{slots_of, zeros};
use super::{NotCompiled, R};
use crate::layout::Shape;
use crate::lir::{BinKind, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{BlockId, ExprKind, Label, Pat, SrcSpan, StmtId, StmtKind, Ty};
use bench_rt::TrapKind;

use ScalarTy::I32;

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Fx<'_, '_> {
    pub fn block(&mut self, b: BlockId) -> R<()> {
        let Some(stmts) = self.f.block(b) else {
            return self.err("bad block", super::none_span());
        };
        for s in stmts {
            self.stmt(*s)?;
        }
        Ok(())
    }

    /// A block of its own, as a LIR block id.
    fn sub(&mut self, b: BlockId) -> R<crate::lir::BlockId> {
        self.em.open();
        let r = self.block(b);
        let id = self.em.close();
        r.map(|()| id)
    }

    fn pass(&mut self, span: SrcSpan) {
        if self.f.counted {
            let site = self.site(&[TrapKind::Steps], span);
            self.em.emit(Stmt::Tick(site));
        }
    }

    fn loop_labels(&mut self, l: Label) -> (crate::lir::Label, crate::lir::Label) {
        let pair = (self.em.label(), self.em.label());
        self.loops.insert(l, pair);
        pair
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
                let v = self.expr(*e)?;
                let t = self.local_slots(*l, span)?;
                self.assign(&t, &v);
            }
            StmtKind::Set(p, e) => {
                let v = self.expr(*e)?;
                self.write_place(p, &v, span)?;
            }
            StmtKind::Declare(l) => {
                self.local_slots(*l, span)?;
            }
            StmtKind::Change { op, .. } => return self.err(format!("change {}", op.name()), span),
            StmtKind::Eval(e) => {
                self.expr(*e)?;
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
            } => {
                let vs = self.exprs(&[*start, *end])?;
                let Some(Ty::Int(it)) = f.local(*counter).and_then(|l| self.lw.ir.types.get(l.ty)) else {
                    return self.err("range over a non-integer", span);
                };
                let signed = it.signed();
                let cur = self.em.local(I32);
                let stop = self.em.local(I32);
                self.em.set(cur, Op::Move(vs[0][0]));
                self.em.set(stop, Op::Move(vs[1][0]));
                let (brk, cont) = self.loop_labels(*label);
                let top = self.em.label();
                let counter = self.local_slots(*counter, span)?;
                self.em.open();
                self.em.open();
                let done = self.em.tmp(
                    I32,
                    Op::Bin(
                        if signed { BinKind::GeS } else { BinKind::GeU },
                        I32,
                        Operand::Local(cur),
                        Operand::Local(stop),
                    ),
                );
                self.em.emit(Stmt::BrIf { cond: done, label: brk });
                self.pass(span);
                self.em.set(counter[0], Op::Move(Operand::Local(cur)));
                let inner = self.sub(*body)?;
                self.em.emit(Stmt::Block {
                    label: cont,
                    body: inner,
                });
                self.em
                    .set(cur, Op::Bin(BinKind::Add, I32, Operand::Local(cur), c32(1)));
                self.em.emit(Stmt::Br(top));
                let body = self.em.close();
                self.em.emit(Stmt::Loop { label: top, body });
                let outer = self.em.close();
                self.em.emit(Stmt::Block {
                    label: brk,
                    body: outer,
                });
            }
            StmtKind::ForEach { .. } => return self.err("for over a collection", span),
            StmtKind::While {
                label,
                test,
                cond,
                body,
            } => {
                let (brk, cont) = self.loop_labels(*label);
                let top = self.em.label();
                self.em.open();
                self.em.open();
                self.block(*test)?;
                let c = self.expr(*cond)?[0];
                let no = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, c));
                self.em.emit(Stmt::BrIf { cond: no, label: brk });
                self.pass(span);
                let inner = self.sub(*body)?;
                self.em.emit(Stmt::Block {
                    label: cont,
                    body: inner,
                });
                self.em.emit(Stmt::Br(top));
                let lbody = self.em.close();
                self.em.emit(Stmt::Loop {
                    label: top,
                    body: lbody,
                });
                let outer = self.em.close();
                self.em.emit(Stmt::Block {
                    label: brk,
                    body: outer,
                });
            }
            StmtKind::Loop { label, body } => {
                let (brk, cont) = self.loop_labels(*label);
                let top = self.em.label();
                self.em.open();
                self.em.open();
                self.pass(span);
                let inner = self.sub(*body)?;
                self.em.emit(Stmt::Block {
                    label: cont,
                    body: inner,
                });
                self.em.emit(Stmt::Br(top));
                let lbody = self.em.close();
                self.em.emit(Stmt::Loop {
                    label: top,
                    body: lbody,
                });
                let outer = self.em.close();
                self.em.emit(Stmt::Block {
                    label: brk,
                    body: outer,
                });
            }
            StmtKind::Break(l) | StmtKind::Continue(l) => {
                let Some((brk, cont)) = self.loops.get(l).copied() else {
                    return self.err("break outside a loop", span);
                };
                self.em.emit(Stmt::Br(if matches!(st.kind, StmtKind::Break(_)) {
                    brk
                } else {
                    cont
                }));
            }
            StmtKind::Return(e) => {
                let v = match e {
                    Some(e) => self.expr(*e)?,
                    None => Vec::new(),
                };
                self.ret(v, None)?;
            }
            StmtKind::Fail(e) => {
                let v = self.expr(*e)?;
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
                self.em.open();
                let t = self.local_slots(*err, span)?;
                self.assign(&t, &fail);
                self.block(*on_fail)?;
                let then = self.em.close();
                self.em.open();
                if let Some(o) = ok {
                    let t = self.local_slots(*o, span)?;
                    self.assign(&t, &res);
                }
                self.block(*on_ok)?;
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
        let v = self.expr(on)?;
        let ty = self.f.expr(on).map_or(bench_ir::TypeId(0), |x| x.ty);
        let lay = self.lay_of(ty, span)?;
        let shapes: Vec<Vec<Shape>> = match &lay.shape {
            Shape::Union { cases, .. } => cases.clone(),
            _ => Vec::new(),
        };
        let end = self.em.label();
        self.em.open();
        for arm in arms {
            let want = match &arm.pat {
                Pat::Tag(i) => *i as i32,
                Pat::Int(n) => *n as i32,
                Pat::Char(c) => *c as i32,
                Pat::Str(_) => return self.err("switch on a string", span),
            };
            let hit = self.em.tmp(I32, Op::Bin(BinKind::Eq, I32, v[0], c32(want)));
            self.em.open();
            if let (Pat::Tag(i), Some(fields)) = (
                &arm.pat,
                shapes.get(match &arm.pat {
                    Pat::Tag(i) => *i as usize,
                    _ => 0,
                }),
            ) {
                let _ = i;
                for (bind, p) in arm.binds.iter().zip(fields) {
                    let t = self.local_slots(*bind, span)?;
                    let vals: Vec<Operand> = slots_of(p).into_iter().map(|s| v[s as usize]).collect();
                    self.assign(&t, &vals);
                }
            } else if !arm.binds.is_empty() {
                return self.err("binders of a non-union arm", span);
            }
            self.block(arm.body)?;
            self.em.emit(Stmt::Br(end));
            let then = self.em.close();
            self.em.emit(Stmt::If {
                cond: hit,
                then,
                els: None,
            });
        }
        if let Some(d) = default {
            self.block(d)?;
        }
        let body = self.em.close();
        self.em.emit(Stmt::Block { label: end, body });
        Ok(())
    }
}

#[allow(dead_code)]
fn unused(_: NotCompiled) {}
