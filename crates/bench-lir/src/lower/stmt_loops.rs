//! Loops. Each is `Block brk { Loop top { Block cont { body } ; step ; Br top } }`: a `break`
//! leaves `brk`, a `continue` leaves `cont`. The scopes a leave passes are dropped first
//! (`loop_scopes` gives the first one), so what an iteration bound is never dropped twice.

use super::fx::Fx;
use super::shape::load;
use super::{R, none_span};
use crate::lir::{BinKind, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{BlockId, ExprId, Label, LocalId, SrcSpan, Ty};
use bench_rt::TrapKind;

use ScalarTy::I32;

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Fx<'_, '_> {
    fn pass(&mut self, span: SrcSpan) {
        if self.f.counted {
            let site = self.site(&[TrapKind::Steps], span);
            self.em.emit(Stmt::Tick(site));
        }
    }

    fn loop_labels(&mut self, l: Label, from_break: usize, from_cont: usize) -> (crate::lir::Label, crate::lir::Label) {
        let pair = (self.em.label(), self.em.label());
        self.loops.insert(l, pair);
        self.loop_scopes.insert(l, (from_break, from_cont));
        pair
    }

    /// Wraps the open `Loop` body in its `Block`s; `inner` is the body's block (the `continue`
    /// target) and `step` runs after it, before the next pass.
    fn close_loop(
        &mut self,
        brk: crate::lir::Label,
        top: crate::lir::Label,
        cont: crate::lir::Label,
        inner: crate::lir::BlockId,
    ) {
        self.em.emit(Stmt::Block {
            label: cont,
            body: inner,
        });
        let _ = top;
        let _ = brk;
    }

    pub fn for_range(
        &mut self,
        label: Label,
        counter: LocalId,
        start: ExprId,
        end: ExprId,
        body: BlockId,
        span: SrcSpan,
    ) -> R<()> {
        let f = self.f;
        let vs = self.exprs(&[start, end])?;
        let Some(Ty::Int(it)) = f.local(counter).and_then(|l| self.lw.ir.types.get(l.ty)) else {
            return self.err("range over a non-integer", span);
        };
        let signed = it.signed();
        let (wide, one) = if it.bits() == 64 {
            (crate::lir::ScalarTy::I64, Operand::Const(crate::lir::Const::I64(1)))
        } else {
            (I32, c32(1))
        };
        let cur = self.em.local(wide);
        let stop = self.em.local(wide);
        self.em.set(cur, Op::Move(vs[0][0]));
        self.em.set(stop, Op::Move(vs[1][0]));
        let depth = self.scopes.len();
        let (brk, cont) = self.loop_labels(label, depth, depth);
        let top = self.em.label();
        let counter = self.local_slots(counter, span)?;
        self.em.open();
        self.em.open();
        let done = self.em.tmp(
            I32,
            Op::Bin(
                if signed { BinKind::GeS } else { BinKind::GeU },
                wide,
                Operand::Local(cur),
                Operand::Local(stop),
            ),
        );
        self.em.emit(Stmt::BrIf { cond: done, label: brk });
        self.pass(span);
        self.em.set(counter[0], Op::Move(Operand::Local(cur)));
        let inner = self.sub(body)?;
        self.close_loop(brk, top, cont, inner);
        self.em.set(cur, Op::Bin(BinKind::Add, wide, Operand::Local(cur), one));
        self.em.emit(Stmt::Br(top));
        self.finish_loop(brk, top);
        Ok(())
    }

    /// Closes the `Loop` and the outer `Block` opened by a loop statement.
    fn finish_loop(&mut self, brk: crate::lir::Label, top: crate::lir::Label) {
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

    /// `for x in <list>`: the list is held (a count of its own) for the loop, so changing the
    /// original inside the body copies it and the loop sees the list as it was. A list read from
    /// unwritten owners holds still by itself and takes no count; an unwritten item borrows the
    /// list (`borrow.rs`).
    pub fn for_each(&mut self, label: Label, binding: LocalId, source: ExprId, body: BlockId, span: SrcSpan) -> R<()> {
        let ty = self.ty_of(source);
        let info = self.list_info(ty, span)?;
        let ev = self.ev(source)?;
        let still = !ev.owned && self.stable(source);
        let held = if still { ev.vals } else { self.own(ev, ty, span)? };
        // The loop's own scope, around the `Block`, drops the held list after it.
        self.push_scope();
        let lay = self.lay_of(ty, span)?;
        let hold = self.em.locals_of(&lay.flat);
        self.assign(&hold, &held);
        if !still {
            self.bind_temp(hold.clone(), lay);
        }
        let list = Operand::Local(hold[0]);
        let len = self.load_u32(list, 4);
        let cur = self.em.local(I32);
        self.em.set(cur, Op::Move(c32(0)));
        let iter = self.scopes.len();
        let (brk, cont) = self.loop_labels(label, iter, iter + 1);
        let top = self.em.label();
        self.em.open();
        self.em.open();
        let done = self.em.tmp(I32, Op::Bin(BinKind::GeU, I32, Operand::Local(cur), len));
        self.em.emit(Stmt::BrIf { cond: done, label: brk });
        self.pass(span);
        // One scope per pass: the binding is dropped at its end.
        self.push_scope();
        let dst = self.local_slots(binding, span)?;
        let addr = self.item_addr(list, Operand::Local(cur), info.stride);
        load(&mut self.em, &info.item.shape, &dst, addr, info.items_at);
        if !self.unwritten(binding) {
            self.bind(binding, span)?;
            let ops: Vec<Operand> = dst.iter().map(|l| Operand::Local(*l)).collect();
            self.dup_vals(&info.item.shape, &ops, span);
        }
        let inner = self.sub(body)?;
        self.close_loop(brk, top, cont, inner);
        self.pop_scope(span);
        self.em
            .set(cur, Op::Bin(BinKind::Add, I32, Operand::Local(cur), c32(1)));
        self.em.emit(Stmt::Br(top));
        self.finish_loop(brk, top);
        self.pop_scope(span);
        Ok(())
    }

    pub fn while_loop(&mut self, label: Label, test: BlockId, cond: ExprId, body: BlockId, span: SrcSpan) -> R<()> {
        let iter = self.scopes.len();
        let (brk, cont) = self.loop_labels(label, iter, iter + 1);
        let top = self.em.label();
        self.em.open();
        self.em.open();
        // One scope per pass: what the test binds lives through the body.
        self.push_scope();
        self.block(test)?;
        let c = self.expr(cond)?[0];
        let no = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, c));
        self.em.open();
        self.drop_scopes(iter, true, span);
        self.em.emit(Stmt::Br(brk));
        let leave = self.em.close();
        self.em.emit(Stmt::If {
            cond: no,
            then: leave,
            els: None,
        });
        self.pass(span);
        let inner = self.sub(body)?;
        self.close_loop(brk, top, cont, inner);
        self.pop_scope(span);
        self.em.emit(Stmt::Br(top));
        self.finish_loop(brk, top);
        Ok(())
    }

    pub fn plain_loop(&mut self, label: Label, body: BlockId, span: SrcSpan) -> R<()> {
        let depth = self.scopes.len();
        let (brk, cont) = self.loop_labels(label, depth, depth);
        let top = self.em.label();
        self.em.open();
        self.em.open();
        self.pass(span);
        let inner = self.sub(body)?;
        self.close_loop(brk, top, cont, inner);
        self.em.emit(Stmt::Br(top));
        self.finish_loop(brk, top);
        Ok(())
    }
}

#[allow(dead_code)]
fn unused() -> bench_ir::SrcSpan {
    none_span()
}
