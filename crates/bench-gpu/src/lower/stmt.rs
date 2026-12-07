//! Statements: Bench IR blocks to LIR statement lists.

use super::Lowering;
use crate::lir::*;
use crate::refuse::Code;
use bench_ir::{BlockId, IntTy, Step, StmtId, StmtKind as Sk, Ty};

impl<'p> Lowering<'p> {
    pub(super) fn block(&mut self, b: BlockId) -> Vec<Stmt> {
        let Some(f) = self.cur.f else { return Vec::new() };
        let ids: Vec<StmtId> = f.block(b).cloned().unwrap_or_default();
        let mut out = Vec::new();
        for id in ids {
            if let Some(s) = self.stmt(id) {
                out.push(s);
            }
        }
        out
    }

    fn stmt(&mut self, id: StmtId) -> Option<Stmt> {
        let f = self.cur.f?;
        let s = f.stmt(id)?;
        let span = s.span;
        let kind = match &s.kind {
            Sk::Let(l, e) => {
                let value = self.expr(*e);
                let v = self.var_of(*l, span);
                StmtKind::Let(v?, Some(value?))
            }
            Sk::Declare(l) => StmtKind::Let(self.var_of(*l, span)?, None),
            Sk::Set(place, e) => {
                let value = self.expr(*e);
                let comp = match place.path.as_slice() {
                    [] => None,
                    [Step::Comp(i)] => Some(*i as u8),
                    _ => {
                        self.no_form(span, "a store through a record, list or map");
                        return None;
                    }
                };
                if self.cur.captures.contains_key(&place.local) {
                    self.no_form(span, "a store to a captured value");
                    return None;
                }
                let var = self.var_of(place.local, span);
                StmtKind::Set {
                    var: var?,
                    comp,
                    value: value?,
                }
            }
            Sk::If { cond, then, els } => {
                let c = self.expr(*cond);
                let (then, els) = (self.block(*then), self.block(*els));
                StmtKind::If { cond: c?, then, els }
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
                    return None;
                }
                self.cur.loops.push(*label);
                let body = self.block(*body);
                self.cur.loops.pop();
                StmtKind::For {
                    var: var?,
                    start: st?,
                    end: en?,
                    body,
                }
            }
            Sk::Break(l) | Sk::Continue(l) => {
                if self.cur.loops.last() != Some(l) {
                    self.no_form(span, "a `break` or `continue` that leaves more than the innermost loop");
                    return None;
                }
                if matches!(s.kind, Sk::Break(_)) {
                    StmtKind::Break
                } else {
                    StmtKind::Continue
                }
            }
            Sk::Return(Some(e)) => StmtKind::Return(self.expr(*e)?),
            Sk::Return(None) => {
                self.no_form(span, "a `return` with no value");
                return None;
            }
            Sk::While { .. } | Sk::Loop { .. } => {
                self.refuse(
                    Code::R002,
                    span,
                    "a `while` or `loop` has no form on the GPU, which has counted loops only; use `for <i> in <a> ..< <b>`",
                );
                return None;
            }
            Sk::ForEach { .. } => {
                self.no_form(span, "a loop over a list");
                return None;
            }
            Sk::Switch { .. } => {
                self.no_form(span, "a `match`");
                return None;
            }
            Sk::Change { .. } | Sk::Eval(_) => {
                self.no_form(span, "a statement that changes a list or runs a call for its effect");
                return None;
            }
            Sk::Fail(_) | Sk::TryCall { .. } => {
                self.no_form(span, "failure");
                return None;
            }
        };
        Some(Stmt { span, kind })
    }
}
