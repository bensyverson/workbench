//! Needs: what a function asks of the target that runs it, summed through its calls. One
//! computation on the IR, which the `gpu` slot check calls on one lowered lambda (the checker
//! keeps no needs pass of its own). A need carries the span of its first cause and the chain of
//! functions it came through (`via`, nearest callee first).
//!
//! `trap` is recorded for every operation that can trap: nothing proves one cannot yet (a later
//! range pass may). A function in a call cycle gets `recursion` at the call that closes it; the
//! members of a cycle that are summed before the cycle closes may miss each other's needs.

use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{Ty, TypeId};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Need {
    /// An `f64` value or a vector.
    F64,
    /// An unbounded list, `Bytes`, a map, a set, a recursive type or a recursive closure union.
    Heap,
    /// A `String`.
    Text,
    /// A `while` or `loop`.
    Loop,
    /// A cycle in the call graph.
    Recursion,
    /// An operation that can trap.
    Trap,
}

impl Need {
    pub fn name(self) -> &'static str {
        match self {
            Need::F64 => "f64",
            Need::Heap => "heap",
            Need::Text => "text",
            Need::Loop => "loop",
            Need::Recursion => "recursion",
            Need::Trap => "trap",
        }
    }
}

/// One need, its first cause and the functions it came through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedAt {
    pub need: Need,
    pub span: SrcSpan,
    /// The callees between the asked function and the cause, nearest first; empty when the cause
    /// is in the function itself.
    pub via: Vec<FuncId>,
}

/// The needs of `f`, summed through everything it calls, one entry per need (the first cause).
pub fn needs_of(p: &Program, f: FuncId) -> Vec<NeedAt> {
    let mut memo: Vec<Option<Vec<NeedAt>>> = vec![None; p.funcs.len()];
    let mut stack = Vec::new();
    let mut out = go(p, f, &mut memo, &mut stack);
    out.sort_by_key(|n| n.need);
    out
}

/// The needs a target does not grant: what a refusal lists, with spans and `via`.
pub fn refused(needs: &[NeedAt], granted: &[Need]) -> Vec<NeedAt> {
    needs.iter().filter(|n| !granted.contains(&n.need)).cloned().collect()
}

fn add(out: &mut Vec<NeedAt>, need: Need, span: SrcSpan, via: Vec<FuncId>) {
    if !out.iter().any(|n| n.need == need) {
        out.push(NeedAt { need, span, via });
    }
}

fn go(p: &Program, f: FuncId, memo: &mut Vec<Option<Vec<NeedAt>>>, stack: &mut Vec<FuncId>) -> Vec<NeedAt> {
    if let Some(Some(done)) = memo.get(f.index()) {
        return done.clone();
    }
    let Some(func) = p.funcs.get(f.index()) else {
        return Vec::new();
    };
    stack.push(f);
    let mut out: Vec<NeedAt> = Vec::new();
    let type_needs = |t: TypeId, span: SrcSpan, out: &mut Vec<NeedAt>| {
        for n in type_need(p, t) {
            add(out, n, span, Vec::new());
        }
    };
    for l in &func.locals {
        type_needs(l.ty, l.span, &mut out);
    }
    for e in &func.exprs {
        type_needs(e.ty, e.span, &mut out);
        match &e.kind {
            ExprKind::Int { op, .. } if int_traps(*op) => add(&mut out, Need::Trap, e.span, Vec::new()),
            ExprKind::Index(..) => add(&mut out, Need::Trap, e.span, Vec::new()),
            ExprKind::Convert {
                kind: ConvKind::Checked,
                ..
            } => add(&mut out, Need::Trap, e.span, Vec::new()),
            ExprKind::Call { func: callee, .. } => {
                let inner = if stack.contains(callee) {
                    vec![NeedAt {
                        need: Need::Recursion,
                        span: e.span,
                        via: Vec::new(),
                    }]
                } else {
                    go(p, *callee, memo, stack)
                };
                for n in inner {
                    let mut via = vec![*callee];
                    via.extend(n.via);
                    // A cycle's own call is the cause of its recursion, here.
                    let span = if n.need == Need::Recursion && via.len() == 1 {
                        e.span
                    } else {
                        n.span
                    };
                    add(&mut out, n.need, span, via);
                }
            }
            _ => {}
        }
    }
    for s in &func.stmts {
        match &s.kind {
            StmtKind::While { .. } | StmtKind::Loop { .. } => add(&mut out, Need::Loop, s.span, Vec::new()),
            StmtKind::Change { op, .. } if !matches!(op, ChangeOp::Truncate | ChangeOp::Next) => {
                add(&mut out, Need::Trap, s.span, Vec::new())
            }
            // A store through a list index traps when the index is out of range.
            StmtKind::Set(place, _) if place.path.iter().any(|st| matches!(st, Step::Index(_))) => {
                add(&mut out, Need::Trap, s.span, Vec::new())
            }
            _ => {}
        }
    }
    stack.pop();
    memo[f.index()] = Some(out.clone());
    out
}

fn int_traps(op: IntOp) -> bool {
    matches!(
        op,
        IntOp::Add | IntOp::Sub | IntOp::Mul | IntOp::Neg | IntOp::Div | IntOp::Rem | IntOp::Pow | IntOp::Abs
    )
}

/// What a type asks for on its own.
fn type_need(p: &Program, t: TypeId) -> Vec<Need> {
    let mut out = Vec::new();
    let Some(ty) = p.types.get(t) else {
        return out;
    };
    match ty {
        Ty::Float(crate::types::FloatTy::F64) | Ty::Vec(_) => out.push(Need::F64),
        Ty::Str => out.push(Need::Text),
        Ty::Bytes | Ty::Map { .. } | Ty::Set { .. } | Ty::List { max: None, .. } => out.push(Need::Heap),
        _ => {}
    }
    if matches!(ty, Ty::Record { .. } | Ty::Union { .. } | Ty::Closures { .. }) && contains_itself(p, t) {
        out.push(Need::Heap);
    }
    // What a structure holds is its own need too (a list of `f64`).
    for c in ty.children() {
        if matches!(ty, Ty::Record { .. } | Ty::Union { .. } | Ty::Closures { .. }) {
            // A nominal type's fields are asked about where its values are made and read.
            continue;
        }
        out.extend(type_need(p, c));
    }
    out
}

fn contains_itself(p: &Program, t: TypeId) -> bool {
    let mut seen = HashSet::new();
    let mut work: Vec<TypeId> = p.types.get(t).map(|ty| ty.children()).unwrap_or_default();
    while let Some(c) = work.pop() {
        if c == t {
            return true;
        }
        if seen.insert(c) {
            work.extend(p.types.get(c).map(|ty| ty.children()).unwrap_or_default());
        }
    }
    false
}
