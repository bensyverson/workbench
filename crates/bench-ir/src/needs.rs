//! Needs: what a function asks of the target that runs it, summed through its calls. One
//! computation on the IR, which the profile check (`profile.rs`) reads (the checker keeps no needs
//! pass of its own). A need carries the span of its first cause and the chain of
//! functions it came through (`via`, nearest callee first).
//!
//! `trap` is recorded for every operation that can trap and that `proof` does not show cannot. A function in a call cycle gets `recursion` at the call that closes it; the
//! members of a cycle that are summed before the cycle closes may miss each other's needs.

use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{IntTy, Ty, TypeId};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Need {
    /// Any float value at all: an `f32`, an `f64` or one of the float vectors.
    F32,
    /// An `f64` value or a `vec2` to `vec4` (the `f32` vectors do not need it).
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
    /// A function that fails (`fails`).
    Fail,
    /// A `u8`, `u16` or `i16`: widths a GPU has no integer of.
    SmallInt,
    /// An `i64` or `u64`: a GPU has no 64-bit integer.
    WideInt,
    /// A float `%`: GLSL's `mod` floors where Bench truncates.
    FloatRem,
    /// A saturating `+|` or `-|`: they never trap, but GLSL has no form of them.
    Saturating,
}

impl Need {
    /// Every need, in declaration order.
    pub const ALL: [Need; 12] = [
        Need::F32,
        Need::F64,
        Need::Heap,
        Need::Text,
        Need::Loop,
        Need::Recursion,
        Need::Trap,
        Need::Fail,
        Need::SmallInt,
        Need::WideInt,
        Need::FloatRem,
        Need::Saturating,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Need::F32 => "f32",
            Need::F64 => "f64",
            Need::Heap => "heap",
            Need::Text => "text",
            Need::Loop => "loop",
            Need::Recursion => "recursion",
            Need::Trap => "trap",
            Need::Fail => "fail",
            Need::SmallInt => "small-int",
            Need::WideInt => "wide-int",
            Need::FloatRem => "float-rem",
            Need::Saturating => "saturating",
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
    summed(p, f, false, false)
}

/// Like [`needs_of`], but every operation that can trap is its own entry (the `gpu` slot check lists
/// each, so one run shows them all); any other need still has its first cause alone.
pub fn needs_with_all_traps(p: &Program, f: FuncId) -> Vec<NeedAt> {
    summed(p, f, true, false)
}

/// [`needs_with_all_traps`] for a shader: a call of the kit's `shade.texel` is the GPU's texture
/// fetch, so its Bench body (the CPU's meaning) adds no needs. Every other target sums the body.
pub(crate) fn shader_needs(p: &Program, f: FuncId) -> Vec<NeedAt> {
    summed(p, f, true, true)
}

fn summed(p: &Program, f: FuncId, all_traps: bool, fetch: bool) -> Vec<NeedAt> {
    let mut memo: Vec<Option<Vec<NeedAt>>> = vec![None; p.funcs.len()];
    let mut stack = Vec::new();
    let mut out = go(p, f, &mut memo, &mut stack, all_traps, fetch);
    out.sort_by_key(|n| n.need);
    out
}

fn add(out: &mut Vec<NeedAt>, need: Need, span: SrcSpan, via: Vec<FuncId>, all_traps: bool) {
    let held = if all_traps && need == Need::Trap {
        out.iter().any(|n| n.need == need && n.span == span)
    } else {
        out.iter().any(|n| n.need == need)
    };
    if !held {
        out.push(NeedAt { need, span, via });
    }
}

fn go(
    p: &Program,
    f: FuncId,
    memo: &mut Vec<Option<Vec<NeedAt>>>,
    stack: &mut Vec<FuncId>,
    all_traps: bool,
    fetch: bool,
) -> Vec<NeedAt> {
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
            add(out, n, span, Vec::new(), all_traps);
        }
    };
    for l in &func.locals {
        type_needs(l.ty, l.span, &mut out);
    }
    let narrowed = exempt_f64_reads(p, func);
    let proven = crate::proof::prove(p, func);
    if func.fails.is_some() {
        let at = func
            .blocks
            .get(func.body.index())
            .and_then(|b| b.first())
            .and_then(|s| func.stmt(*s))
            .map(|s| s.span)
            .unwrap_or(SrcSpan::new(0, 0, 0));
        add(&mut out, Need::Fail, at, Vec::new(), all_traps);
    }
    for (i, e) in func.exprs.iter().enumerate() {
        if !narrowed.contains(&i) {
            type_needs(e.ty, e.span, &mut out);
        }
        let safe = proven.expr(ExprId(i as u32));
        match &e.kind {
            ExprKind::Int { op, .. } if int_traps(*op) && !safe => {
                add(&mut out, Need::Trap, e.span, Vec::new(), all_traps)
            }
            ExprKind::Int {
                op: IntOp::AddS | IntOp::SubS,
                ..
            } => add(&mut out, Need::Saturating, e.span, Vec::new(), all_traps),
            ExprKind::Float { op: FloatOp::Rem, .. } => add(&mut out, Need::FloatRem, e.span, Vec::new(), all_traps),
            // The core `abs` of an integer traps on the least value, as the operator form does.
            ExprKind::Prim { op, args }
                if op.0 == "abs"
                    && !safe
                    && args
                        .first()
                        .and_then(|a| func.expr(*a))
                        .is_some_and(|a| matches!(p.types.get(a.ty), Some(Ty::Int(_)))) =>
            {
                add(&mut out, Need::Trap, e.span, Vec::new(), all_traps)
            }
            ExprKind::Index(..) if !safe => add(&mut out, Need::Trap, e.span, Vec::new(), all_traps),
            ExprKind::Convert {
                kind: ConvKind::Checked,
                ..
            } if !safe => add(&mut out, Need::Trap, e.span, Vec::new(), all_traps),
            ExprKind::RangeConvert { .. } if !safe => add(&mut out, Need::Trap, e.span, Vec::new(), all_traps),
            ExprKind::Call { func: callee, .. } => {
                let inner = if stack.contains(callee) {
                    vec![NeedAt {
                        need: Need::Recursion,
                        span: e.span,
                        via: Vec::new(),
                    }]
                } else if fetch && crate::gpu::is_texel(p, *callee) {
                    // the shader's texture fetch: its Bench body is the CPU's meaning and the GPU
                    // lowering never reads it, so its needs (the bytes it would index) are the GPU's own
                    Vec::new()
                } else {
                    go(p, *callee, memo, stack, all_traps, fetch)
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
                    add(&mut out, n.need, span, via, all_traps);
                }
            }
            _ => {}
        }
    }
    for s in &func.stmts {
        match &s.kind {
            StmtKind::While { .. } | StmtKind::Loop { .. } => add(&mut out, Need::Loop, s.span, Vec::new(), all_traps),
            StmtKind::Change { op, .. } if !matches!(op, ChangeOp::Truncate | ChangeOp::Next) => {
                add(&mut out, Need::Trap, s.span, Vec::new(), all_traps)
            }
            // A store through a list index traps when the index is out of range
            // (unless the proof shows it in range: a store at the counter of a loop over the list's own count).
            StmtKind::Set(place, _)
                if place.path.iter().any(|st| matches!(st, Step::Index(_)))
                    && !matches!(place.path.first(), Some(Step::Index(l)) if proven.store(place.local, *l)) =>
            {
                add(&mut out, Need::Trap, s.span, Vec::new(), all_traps)
            }
            _ => {}
        }
    }
    stack.pop();
    memo[f.index()] = Some(out.clone());
    out
}

/// The `f64` expressions that are no `f64` the author wrote, which a GPU may run:
///
/// - the `value` of a `Param<f64>` converted to `f32` on the spot (`f32(<p>.value)`), which a GPU
///   takes narrowed at upload (the one `f64` a `gpu` function may hold);
/// - `f32(<k>)` of an `f64` literal or constant (`[gpu.f64]`), rounded once;
/// - the exact `f64` widening of an integer that `f32(<int>)` is lowered through.
fn exempt_f64_reads(p: &Program, func: &Function) -> HashSet<usize> {
    let mut out = HashSet::new();
    for e in &func.exprs {
        let ExprKind::Convert {
            kind: ConvKind::Round,
            a,
        } = &e.kind
        else {
            continue;
        };
        let Some(read) = func.expr(*a) else { continue };
        if !matches!(p.types.get(read.ty), Some(Ty::Float(crate::types::FloatTy::F64))) {
            continue;
        }
        match &read.kind {
            ExprKind::Field(base, _) => {
                let is_param = func.expr(*base).is_some_and(|b| {
                    matches!(
                        p.types.get(b.ty),
                        Some(Ty::Record {
                            kind: crate::types::RecordKind::Param,
                            ..
                        })
                    )
                });
                if is_param {
                    out.insert(a.index());
                }
            }
            // `f32(<k>)` of an `f64` known at build time: a literal, `pi`, a top-level `let`.
            ExprKind::Lit(_) | ExprKind::Const(_) => {
                out.insert(a.index());
            }
            ExprKind::Convert {
                kind: ConvKind::Widen,
                a: from,
            } if func
                .expr(*from)
                .is_some_and(|f| matches!(p.types.get(f.ty), Some(Ty::Int(_)))) =>
            {
                out.insert(a.index());
            }
            _ => {}
        }
    }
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
        Ty::Float(crate::types::FloatTy::F64) => out.extend([Need::F32, Need::F64]),
        Ty::Float(_) => out.push(Need::F32),
        // `vec2` to `vec4` hold `f64` components; `vec2f` to `vec4f` hold `f32` (`[decide.vectors-f32]`).
        Ty::Vec(v) if v.of == crate::types::FloatTy::F64 => out.extend([Need::F32, Need::F64]),
        Ty::Vec(_) => out.push(Need::F32),
        Ty::Int(IntTy::U8 | IntTy::U16 | IntTy::I16) => out.push(Need::SmallInt),
        Ty::Int(IntTy::I64 | IntTy::U64) => out.push(Need::WideInt),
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
