//! The per-node trace hook. The interpreter is generic over a [`Tracer`]; the default,
//! [`NoTrace`], has `ENABLED = false`, so every `if T::ENABLED { .. }` in the interpreter is a
//! constant `false` and its code (the events, the cloned values) is not compiled.

use super::Interp;
use crate::ir::{ExprId, FuncId, LocalId, StmtId};
use crate::span::SrcSpan;
use bench_rt::Val;

/// A node of the function that was running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeRef {
    Expr(ExprId),
    Stmt(StmtId),
}

/// One node run: where it stands and the locals it read or wrote, with their values then (an
/// expression's, after it is computed; a simple statement's, after its effect; a control
/// statement's, as it decides or begins a pass).
#[derive(Debug)]
pub struct Event<'a> {
    pub func: FuncId,
    pub node: NodeRef,
    pub span: SrcSpan,
    pub touched: &'a [(LocalId, Val)],
    /// What an expression computed, or the value a `return` gave; none for other statements (their effect is in
    /// `touched`).
    pub value: Option<&'a Val>,
    /// How many calls deep the node's function runs: 1 for the entry call.
    pub depth: usize,
    /// The running call's number: every step of one call carries the same one, and no two calls of the run share one.
    pub call: u64,
}

pub trait Tracer {
    /// False for a tracer that wants nothing: the interpreter then never builds an event.
    const ENABLED: bool = true;
    /// Whether to report expressions too (statements are always reported when enabled).
    const EXPRS: bool = true;
    fn node(&mut self, event: &Event<'_>);
}

/// No tracing: costs nothing.
pub struct NoTrace;

impl Tracer for NoTrace {
    const ENABLED: bool = false;
    const EXPRS: bool = false;
    fn node(&mut self, _event: &Event<'_>) {}
}

impl<T: Tracer> Interp<'_, T> {
    /// Reports `node` with the current values of `locals`.
    pub(super) fn trace(&mut self, node: NodeRef, span: SrcSpan, locals: &[LocalId], value: Option<&Val>) {
        if !T::ENABLED || (matches!(node, NodeRef::Expr(_)) && !T::EXPRS) {
            return;
        }
        let Some(fr) = self.frames.last() else { return };
        let touched: Vec<(LocalId, Val)> = locals
            .iter()
            .filter_map(|l| fr.locals.get(l.index()).map(|v| (*l, v.clone())))
            .collect();
        let func = fr.func;
        let depth = self.frames.len();
        let call = fr.serial;
        self.tracer.node(&Event {
            func,
            node,
            span,
            touched: &touched,
            value,
            depth,
            call,
        });
    }
}
