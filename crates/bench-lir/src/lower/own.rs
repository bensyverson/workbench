//! Reference counts in the lowering. A value of a heap type is a counted pointer, and the rules
//! are these (design section 2):
//!
//! - **Parameters are borrowed**: the caller keeps its count. An `inout` parameter is owned by the
//!   callee for the call and returned (moved) in the result slots.
//! - **A local owns its pointers.** A scope's locals are dropped, and their slots zeroed, where the
//!   scope ends and where a `break` or `continue` leaves it; a `return` drops every live scope.
//! - **An expression's value is [`Ev::owned`] or borrowed.** A read of a local or a place is
//!   borrowed (no count taken, valid until the place changes); a call's result, a built list, a
//!   record made of parts and a sum are owned (one count each pointer). A consumer that keeps a
//!   value (a let, a store, a push, a field of a record, a return) makes it owned (`own`, a `dup`);
//!   one that only looks (`==`, an index, a count) releases an owned value afterward.
//! - **Constants are immortal** (count 0): `dup` and `drop` leave them alone.

use super::emit::Emit;
use super::fx::{Fx, Vals};
use super::{NotCompiled, R};
use crate::layout::{Layout, Shape};
use crate::lir::{BinKind, Const, HeapId, LocalId, Op, Operand, ScalarTy, Stmt};
use bench_ir::{SrcSpan, Ty, TypeId};
use std::rc::Rc;

/// An expression's value: its flat slots, and whether it holds a count of each pointer in them.
#[derive(Clone, Debug)]
pub(super) struct Ev {
    pub vals: Vals,
    pub owned: bool,
}

impl Ev {
    pub fn borrowed(vals: Vals) -> Ev {
        Ev { vals, owned: false }
    }
    pub fn owned(vals: Vals) -> Ev {
        Ev { vals, owned: true }
    }
}

/// Locals that own pointers until their scope ends: the slots (flat slot `i` is `slots[i]`) and
/// the layout that says where the pointers are.
pub(super) struct Held {
    pub slots: Vec<LocalId>,
    pub layout: Rc<Layout>,
}

/// Calls `f(em, type, pointer)` for each counted pointer in the value `v` of `shape`; a pointer
/// that is there only in some cases of an optional or a union is reached under a test of its flag
/// or tag, so a slot of another case is never taken for one.
pub(super) fn each_pointer(em: &mut Emit, shape: &Shape, v: &[Operand], f: &mut dyn FnMut(&mut Emit, TypeId, Operand)) {
    if !shape.has_pointers() {
        return;
    }
    match shape {
        Shape::Scalar { .. } => {}
        Shape::Pointer { slot, ty, .. } => f(em, *ty, v[*slot as usize]),
        Shape::Fields(parts) => parts.iter().for_each(|p| each_pointer(em, p, v, f)),
        Shape::Opt { slot, inner, .. } => {
            em.open();
            each_pointer(em, inner, v, f);
            let then = em.close();
            em.emit(Stmt::If {
                cond: v[*slot as usize],
                then,
                els: None,
            });
        }
        Shape::Union { slot, cases, .. } => {
            for (k, fields) in cases.iter().enumerate() {
                if !fields.iter().any(Shape::has_pointers) {
                    continue;
                }
                let hit = em.tmp(
                    ScalarTy::I32,
                    Op::Bin(
                        BinKind::Eq,
                        ScalarTy::I32,
                        v[*slot as usize],
                        Operand::Const(Const::I32(k as i32)),
                    ),
                );
                em.open();
                fields.iter().for_each(|p| each_pointer(em, p, v, f));
                let then = em.close();
                em.emit(Stmt::If {
                    cond: hit,
                    then,
                    els: None,
                });
            }
        }
    }
}

impl Fx<'_, '_> {
    /// The heap kind of a pointer type, or why the program is not compiled.
    pub fn heap_of(&mut self, ty: TypeId, at: SrcSpan) -> R<HeapId> {
        self.lw.heap_id(ty, at)
    }

    fn each_ptr(&mut self, shape: &Shape, v: &[Operand], at: SrcSpan, mut f: impl FnMut(&mut Emit, HeapId, Operand)) {
        let lw = &mut *self.lw;
        let mut missing = false;
        each_pointer(&mut self.em, shape, v, &mut |em, ty, p| match lw.heap_id(ty, at) {
            Ok(h) => f(em, h, p),
            Err(_) => missing = true,
        });
        debug_assert!(!missing, "check_types admits only types with a heap kind");
    }

    /// One more count on every pointer in `v`.
    pub fn dup_vals(&mut self, shape: &Shape, v: &[Operand], at: SrcSpan) {
        self.each_ptr(shape, v, at, |em, _, p| em.emit(Stmt::Dup(p)));
    }

    /// One less count on every pointer in `v`.
    pub fn drop_vals(&mut self, shape: &Shape, v: &[Operand], at: SrcSpan) {
        self.each_ptr(shape, v, at, |em, h, p| em.emit(Stmt::Drop { value: p, heap: h }));
    }

    pub fn layout_has_ptr(&mut self, ty: TypeId, at: SrcSpan) -> R<bool> {
        Ok(self.lay_of(ty, at)?.shape.has_pointers())
    }

    /// `ev` as a value the consumer owns: a borrowed one takes a count.
    pub fn own(&mut self, ev: Ev, ty: TypeId, at: SrcSpan) -> R<Vals> {
        if !ev.owned {
            let lay = self.lay_of(ty, at)?;
            self.dup_vals(&lay.shape, &ev.vals, at);
        }
        Ok(ev.vals)
    }

    /// An owned `ev` that is only looked at is released after the look.
    pub fn release(&mut self, ev: &Ev, ty: TypeId, at: SrcSpan) -> R<()> {
        if ev.owned {
            let lay = self.lay_of(ty, at)?;
            self.drop_vals(&lay.shape, &ev.vals, at);
        }
        Ok(())
    }

    /// Opens a scope: the locals bound until [`Fx::pop_scope`] are dropped with it.
    pub fn push_scope(&mut self) {
        self.scopes.push(Vec::new());
    }

    /// Binds the IR local `l` in the innermost scope, when it holds pointers (a parameter is not
    /// bound: it is borrowed).
    pub fn bind(&mut self, l: bench_ir::LocalId, at: SrcSpan) -> R<()> {
        if !self.bound.insert(l) {
            return Ok(());
        }
        let ty = self
            .f
            .local(l)
            .map(|x| x.ty)
            .ok_or_else(|| NotCompiled::new("bad local", at))?;
        let layout = self.lay_of(ty, at)?;
        if layout.shape.has_pointers() {
            let slots = self.local_slots(l, at)?;
            if let Some(s) = self.scopes.last_mut() {
                s.push(Held { slots, layout });
            }
        }
        Ok(())
    }

    /// A hidden local the scope drops: a loop's list.
    pub fn bind_temp(&mut self, slots: Vec<LocalId>, layout: Rc<Layout>) {
        if let Some(s) = self.scopes.last_mut() {
            s.push(Held { slots, layout });
        }
    }

    /// Emits the drops of scopes `from..`, innermost first, and zeroes the slots (so a later
    /// pass that leaves before binding again drops nothing twice) when `zero`.
    pub fn drop_scopes(&mut self, from: usize, zero: bool, at: SrcSpan) {
        let n = self.scopes.len();
        for i in (from..n).rev() {
            let held: Vec<(Vec<LocalId>, Rc<Layout>)> = self.scopes[i]
                .iter()
                .rev()
                .map(|h| (h.slots.clone(), h.layout.clone()))
                .collect();
            for (slots, layout) in held {
                let ops: Vals = slots.iter().map(|l| Operand::Local(*l)).collect();
                self.drop_vals(&layout.shape, &ops, at);
                if zero {
                    for (l, t) in slots.iter().zip(&layout.flat) {
                        self.em.set(*l, Op::Move(super::shape::zero(*t)));
                    }
                }
            }
        }
    }

    /// Closes the innermost scope at its normal end.
    pub fn pop_scope(&mut self, at: SrcSpan) {
        let from = self.scopes.len().saturating_sub(1);
        self.drop_scopes(from, true, at);
        self.scopes.pop();
    }
}

/// The kinds of heap value the lowering handles: a string, and a list of any such or of plain
/// items. `None` when `ty` and everything it holds is supported, else the form that is not.
pub(super) fn unsupported_heap(types: &bench_ir::TypeTable, ty: TypeId) -> Option<&'static str> {
    let mut seen = vec![false; types.len()];
    let mut stack = vec![ty];
    while let Some(t) = stack.pop() {
        match seen.get_mut(t.0 as usize) {
            Some(s) if !*s => *s = true,
            _ => continue,
        }
        if crate::layout::is_boxed(types, t) {
            return Some("recursive type");
        }
        match types.get(t) {
            Some(Ty::Bytes) => return Some("Bytes"),
            Some(Ty::Map { .. }) => return Some("map"),
            Some(Ty::Set { .. }) => return Some("set"),
            Some(other) => stack.extend(other.children()),
            None => {}
        }
    }
    None
}
