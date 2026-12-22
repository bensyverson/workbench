//! The trap proof pass (MODULES.md `[gpu.proven]`, `[gpu.whole]`): which trapping operations of a function cannot
//! trap, shown by the interval each value is known to lie in. A GPU cannot trap, so `needs_of` records `Trap` only for
//! an operation this pass does not prove, and the GPU lowering emits a proven operation as written.
//!
//! What is proven, by construction and never by a runtime check:
//! - integer `+ - * -x abs` whose result interval fits the type (an operand's interval comes from a literal, a
//!   `.clamped()`, a mask `& <mask>`, a loop counter, a conversion, or a `let` that is bound once and never set);
//! - integer `/` and `%` by a literal that is not 0 and not -1, when the dividend is an unsigned type or known to be
//!   0 or more and the divisor positive (a signed dividend that may be negative stays refused: GLSL's rounding of a
//!   negative operand is not Bench's);
//! - `int(<x>)` and `u32(<x>)` of a float that is whole and inside the target type, as floor, ceil, trunc or a round
//!   of a clamped value gives;
//! - a vector's `<v>[<k>]` with `<k>` a literal in range;
//! - a list's `<xs>[<i>]` with `<i>` the counter of `for <i> in <a> ..< <xs>.count`, `<a>` 0 or more and `<xs>`, `<i>`
//!   never stored to or rebound;
//! - a list's store `<xs>[<i>] = <v>` with `<i>` the counter of `for <i> in <a> ..< <xs>.count`, `<a>` 0 or more:
//!   the store writes an item only, so the count — the bound the counter stays under — cannot change under it,
//!   even though the list itself is stored to.

use crate::ir::*;
use crate::types::{FloatTy, IntTy, Ty};
use std::collections::HashSet;

/// The values an expression can take: bounds (infinite when unknown), and whether every finite value is a whole number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
    pub whole: bool,
}

impl Interval {
    fn point(v: f64) -> Interval {
        Interval {
            lo: v,
            hi: v,
            whole: v.fract() == 0.0,
        }
    }
    fn finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite()
    }
    fn within(self, ity: IntTy) -> bool {
        // An `f64` interval cannot say a 64-bit result fits: nothing is proven for them.
        ity.bits() < 64 && self.finite() && self.lo >= ity.min() as f64 && self.hi <= ity.max() as f64
    }
}

/// The operations of one function that cannot trap, by expression and statement index.
#[derive(Clone, Debug, Default)]
pub struct Proven {
    exprs: HashSet<usize>,
    /// The list stores that cannot trap: `xs`'s and the index's local index.
    stores: HashSet<(usize, usize)>,
}

impl Proven {
    /// Whether the expression `e` is a trapping operation shown never to trap.
    pub fn expr(&self, e: ExprId) -> bool {
        self.exprs.contains(&e.index())
    }

    /// Whether the store `<xs>[<i>] = <v>` into the list local `xs` at the index local `i` is shown never to
    /// trap: `<i>` is the counter of `for <i> in <a> ..< <xs>.count` with `<a>` 0 or more, and nothing but
    /// stores into items touches `<xs>` (a store into an item writes the item only, so the count — and any
    /// loop bound reading it — stays what it was when the loop began).
    pub fn store(&self, xs: LocalId, index: LocalId) -> bool {
        self.stores.contains(&(xs.index(), index.index()))
    }
}

/// What `f` proves.
pub fn prove(p: &Program, f: &Function) -> Proven {
    let a = Analysis::new(p, f);
    let mut out = Proven::default();
    for i in 0..f.exprs.len() {
        if a.trap_is_proven(ExprId(i as u32)) {
            out.exprs.insert(i);
        }
    }
    for s in &f.stmts {
        if let StmtKind::Set(pl, _) = &s.kind
            && let Some(Step::Index(l)) = pl.path.first()
            && a.store_index_in_range(pl.local, *l)
        {
            out.stores.insert((pl.local.index(), l.index()));
        }
    }
    out
}

/// The interval of expression `e` of `f`, when the pass knows one.
pub fn interval_of(p: &Program, f: &Function, e: ExprId) -> Option<Interval> {
    Analysis::new(p, f).iv(e, 0)
}

struct Analysis<'a> {
    p: &'a Program,
    f: &'a Function,
    /// A local bound by exactly one `let` and never set: its initializer.
    once: Vec<Option<ExprId>>,
    /// A loop counter's bounds: `start ..< end`.
    counters: Vec<Option<(ExprId, ExprId)>>,
}

const DEPTH: u32 = 24;

impl<'a> Analysis<'a> {
    fn new(p: &'a Program, f: &'a Function) -> Analysis<'a> {
        let n = f.locals.len();
        let mut lets: Vec<u32> = vec![0; n];
        let mut init: Vec<Option<ExprId>> = vec![None; n];
        let mut spoiled = vec![false; n];
        let mut counters = vec![None; n];
        for s in &f.stmts {
            match &s.kind {
                StmtKind::Let(l, e) => {
                    if let Some(c) = lets.get_mut(l.index()) {
                        *c += 1;
                        init[l.index()] = Some(*e);
                    }
                }
                StmtKind::Set(place, _) => {
                    if let Some(x) = spoiled.get_mut(place.local.index()) {
                        *x = true;
                    }
                }
                StmtKind::Change { place, dst, .. } => {
                    if let Some(x) = spoiled.get_mut(place.local.index()) {
                        *x = true;
                    }
                    if let Some(d) = dst
                        && let Some(x) = spoiled.get_mut(d.index())
                    {
                        *x = true;
                    }
                }
                StmtKind::ForRange {
                    counter, start, end, ..
                } => {
                    if let Some(c) = counters.get_mut(counter.index()) {
                        *c = Some((*start, *end));
                    }
                }
                _ => {}
            }
        }
        // a parameter, or a place passed `inout`, may be changed where this pass does not look
        for par in &f.params {
            if let Some(x) = spoiled.get_mut(par.local.index()) {
                *x = true;
            }
        }
        for e in &f.exprs {
            if let ExprKind::Call { args, .. } = &e.kind {
                for a in args {
                    if let Arg::Place(pl) = a
                        && let Some(x) = spoiled.get_mut(pl.local.index())
                    {
                        *x = true;
                    }
                }
            }
        }
        let once = (0..n)
            .map(|i| {
                (lets[i] == 1 && !spoiled[i] && counters[i].is_none())
                    .then(|| init[i])
                    .flatten()
            })
            .collect();
        Analysis { p, f, once, counters }
    }

    fn ty(&self, e: ExprId) -> Option<&'a Ty> {
        self.f.expr(e).and_then(|x| self.p.types.get(x.ty))
    }

    fn int_ty(&self, e: ExprId) -> Option<IntTy> {
        match self.ty(e) {
            Some(Ty::Int(t)) => Some(*t),
            _ => None,
        }
    }

    fn lit_int(&self, e: ExprId) -> Option<i64> {
        match &self.f.expr(e)?.kind {
            ExprKind::Lit(Value::Int(i)) => Some(*i),
            _ => None,
        }
    }

    /// The interval of `e`: a sound over-approximation, or `None` when nothing is known.
    fn iv(&self, e: ExprId, depth: u32) -> Option<Interval> {
        if depth > DEPTH {
            return None;
        }
        let x = self.f.expr(e)?;
        let d = depth + 1;
        let by_type = || {
            self.int_ty(e).map(|t| Interval {
                lo: t.min() as f64,
                hi: t.max() as f64,
                whole: true,
            })
        };
        let known = match &x.kind {
            ExprKind::Lit(Value::Int(i)) if self.int_ty(e).is_none_or(|t| t.bits() < 64) => {
                Some(Interval::point(*i as f64))
            }
            ExprKind::Lit(Value::F32(v)) if v.is_finite() => Some(Interval::point(*v as f64)),
            ExprKind::Lit(Value::F64(v)) if v.is_finite() => Some(Interval::point(*v)),
            ExprKind::Clamp { a, lo, hi } => {
                let int = matches!(self.ty(e), Some(Ty::Int(_)));
                let whole = lo.fract() == 0.0 && hi.fract() == 0.0 && (int || self.iv(*a, d).is_some_and(|i| i.whole));
                Some(Interval {
                    lo: *lo,
                    hi: *hi,
                    whole,
                })
            }
            ExprKind::Convert { kind, a } => {
                let inner = self.iv(*a, d)?;
                match kind {
                    ConvKind::Widen | ConvKind::ExactFloat | ConvKind::Checked => Some(inner),
                    // a rounding to `f32` keeps a whole number exact up to 2^24
                    ConvKind::Round => {
                        (inner.finite() && inner.lo.abs().max(inner.hi.abs()) <= 16_777_216.0).then_some(inner)
                    }
                }
            }
            // whole wherever it is finite: a `nan` or an infinity stays one, until a clamp holds it
            ExprKind::Prim { op, args }
                if matches!(op.0.as_str(), "floor" | "ceil" | "trunc") || op.0.starts_with("round") =>
            {
                let unknown = Interval {
                    lo: f64::NEG_INFINITY,
                    hi: f64::INFINITY,
                    whole: true,
                };
                Some(match self.iv(*args.first()?, d) {
                    Some(a) if a.finite() => Interval {
                        lo: a.lo.floor(),
                        hi: a.hi.ceil(),
                        whole: true,
                    },
                    _ => unknown,
                })
            }
            ExprKind::Prim { op, args } if op.0 == "abs" => match self.int_ty(*args.first()?) {
                Some(t) => self.int_iv(IntOp::Abs, t, *args.first()?, None, d),
                None => None,
            },
            ExprKind::Local(l) => {
                if let Some(Some(init)) = self.once.get(l.index()) {
                    self.iv(*init, d)
                } else if let Some(Some((start, end))) = self.counters.get(l.index()) {
                    let lo = self.iv(*start, d)?;
                    let hi = self.iv(*end, d)?;
                    Some(Interval {
                        lo: lo.lo,
                        hi: hi.hi - 1.0,
                        whole: true,
                    })
                } else {
                    None
                }
            }
            ExprKind::Int { op, ity, a, b } => self.int_iv(*op, *ity, *a, *b, d),
            _ => None,
        };
        known.or_else(by_type)
    }

    fn int_iv(&self, op: IntOp, ity: IntTy, a: ExprId, b: Option<ExprId>, d: u32) -> Option<Interval> {
        let whole = |lo: f64, hi: f64| Interval { lo, hi, whole: true };
        let full = whole(ity.min() as f64, ity.max() as f64);
        let fit = |lo: f64, hi: f64| {
            let r = whole(lo, hi);
            if r.within(ity) { r } else { full }
        };
        match op {
            IntOp::And | IntOp::Or | IntOp::Xor | IntOp::Not => {
                if op == IntOp::And {
                    // a mask of 0 or more bounds the result to `0 ..= mask`
                    for m in [Some(a), b].into_iter().flatten() {
                        if let Some(v) = self.lit_int(m).filter(|v| *v >= 0) {
                            return Some(whole(0.0, v as f64));
                        }
                    }
                }
                Some(full)
            }
            IntOp::Add | IntOp::Sub | IntOp::Mul => {
                let (x, y) = (self.iv(a, d)?, self.iv(b?, d)?);
                if !(x.finite() && y.finite()) {
                    return Some(full);
                }
                let c = match op {
                    IntOp::Add => [x.lo + y.lo, x.hi + y.hi, x.lo + y.lo, x.hi + y.hi],
                    IntOp::Sub => [x.lo - y.hi, x.hi - y.lo, x.lo - y.hi, x.hi - y.lo],
                    _ => [x.lo * y.lo, x.lo * y.hi, x.hi * y.lo, x.hi * y.hi],
                };
                let lo = c.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = c.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                Some(fit(lo, hi))
            }
            IntOp::Neg => {
                let x = self.iv(a, d)?;
                Some(fit(-x.hi, -x.lo))
            }
            IntOp::Abs => {
                let x = self.iv(a, d)?;
                let hi = x.lo.abs().max(x.hi.abs());
                let lo = if x.lo <= 0.0 && x.hi >= 0.0 {
                    0.0
                } else {
                    x.lo.abs().min(x.hi.abs())
                };
                Some(fit(lo, hi))
            }
            IntOp::Rem => {
                let c = self.lit_int(b?).filter(|c| *c > 0)?;
                let x = self.iv(a, d)?;
                let m = (c - 1) as f64;
                Some(whole(if x.lo >= 0.0 { 0.0 } else { -m }, m))
            }
            IntOp::Div => {
                let c = self.lit_int(b?).filter(|c| *c > 0)?;
                let x = self.iv(a, d)?;
                x.finite()
                    .then(|| whole((x.lo / c as f64).trunc(), (x.hi / c as f64).trunc()))
            }
            _ => Some(full),
        }
    }

    /// The local `e` reads whole, when it is one.
    fn local_of(&self, e: ExprId) -> Option<LocalId> {
        match &self.f.expr(e)?.kind {
            ExprKind::Local(l) => Some(*l),
            ExprKind::Read(pl) if pl.path.is_empty() => Some(pl.local),
            _ => None,
        }
    }

    /// How many places bind `l` (a parameter, a `let`, a loop counter or binding, a `match` binder, a `try`'s names, a
    /// change's `dst`): a local with one is never rebound while a loop that reads it runs.
    fn binding_sites(&self, l: LocalId) -> usize {
        let mut n = self.f.params.iter().filter(|p| p.local == l).count();
        for s in &self.f.stmts {
            n += match &s.kind {
                StmtKind::Let(x, _) | StmtKind::Declare(x) => usize::from(*x == l),
                StmtKind::ForRange { counter, .. } => usize::from(*counter == l),
                StmtKind::ForEach { binding, .. } => usize::from(*binding == l),
                StmtKind::Switch { arms, .. } => arms.iter().map(|a| a.binds.iter().filter(|b| **b == l).count()).sum(),
                StmtKind::TryCall { ok, err, .. } => usize::from(*ok == Some(l)) + usize::from(*err == l),
                StmtKind::Change { dst, .. } => usize::from(*dst == Some(l)),
                _ => 0,
            };
        }
        n
    }

    /// Whether `l` is stored to, changed or handed on as an `inout` place anywhere in the function.
    fn assigned(&self, l: LocalId) -> bool {
        let stmt = self.f.stmts.iter().any(|s| match &s.kind {
            StmtKind::Set(pl, _) => pl.local == l,
            StmtKind::Change { place, .. } => place.local == l,
            _ => false,
        });
        stmt || self.f.exprs.iter().any(|e| match &e.kind {
            ExprKind::Call { args, .. } => args.iter().any(|a| matches!(a, Arg::Place(pl) if pl.local == l)),
            _ => false,
        })
    }

    /// `<xs>[<i>]` of a list is in range when `<i>` is the counter of `for <i> in <a> ..< <xs>.count` with `<a>` known to
    /// be 0 or more, and neither `<xs>` nor `<i>` is stored to or rebound anywhere in the function. The count is read once,
    /// before the loop, and the list cannot change under it, so the counter stays below the count. (A bound of the list's
    /// `max` alone is not enough: the list may hold fewer items than its max, and Bench traps past the count.)
    fn list_index_in_range(&self, list: ExprId, index: ExprId) -> bool {
        let (Some(l), Some(c)) = (self.local_of(list), self.local_of(index)) else {
            return false;
        };
        if self.indexes(c, l) {
            return self.binding_sites(l) <= 1 && !self.assigned(l);
        }
        let Some(Some((start, end))) = self.counters.get(c.index()) else {
            return false;
        };
        if !self.iv(*start, 0).is_some_and(|s| s.lo >= 0.0) {
            return false;
        }
        let counts_l = match self.f.expr(*end).map(|x| &x.kind) {
            Some(ExprKind::Prim { op, args }) => {
                op.0 == "count" && args.len() == 1 && self.local_of(args[0]) == Some(l)
            }
            _ => false,
        };
        counts_l && self.binding_sites(l) <= 1 && self.binding_sites(c) == 1 && !self.assigned(l) && !self.assigned(c)
    }

    /// The list under a change of its `max`.
    fn unretyped(&self, e: ExprId) -> ExprId {
        match self.f.expr(e).map(|x| &x.kind) {
            Some(ExprKind::Retype(a)) => *a,
            _ => e,
        }
    }

    /// Whether `i` is the index of `for (<i>, <x>) in <xs>.indexed()`, bound there once and never stored to.
    fn indexes(&self, i: LocalId, xs: LocalId) -> bool {
        let Some(ExprKind::Item(pair, 0)) = self
            .once
            .get(i.index())
            .copied()
            .flatten()
            .and_then(|init| self.f.expr(init))
            .map(|e| &e.kind)
        else {
            return false;
        };
        let Some(pair) = self.local_of(*pair) else {
            return false;
        };
        let looped = self.f.stmts.iter().any(|s| match &s.kind {
            StmtKind::ForEach { binding, source, .. } if *binding == pair => {
                matches!(self.f.expr(*source).map(|e| &e.kind), Some(ExprKind::Prim { op, args })
                    if op.0 == "indexed" && args.len() == 1 && self.local_of(self.unretyped(args[0])) == Some(xs))
            }
            _ => false,
        });
        looped && self.binding_sites(pair) == 1 && self.binding_sites(i) == 1 && !self.assigned(i)
    }

    /// Whether the store `<xs>[<i>] = <v>` is in range: `<i>` is the counter of `for <i> in <a> ..< <xs>.count`
    /// with `<a>` known to be 0 or more, `<xs>` is bound once and nothing but a store into an item touches it,
    /// and `<i>` is bound once and never stored to. The store writes the item only, so the count — and the
    /// bound the counter stays under — cannot change under it.
    fn store_index_in_range(&self, xs: LocalId, index: LocalId) -> bool {
        // A place holds its index as a spilled local (`let k = <i>`, the store's own copy); resolve it
        // to what it reads, so the counter's bounds are the ones checked.
        let index = self
            .once
            .get(index.index())
            .copied()
            .flatten()
            .and_then(|init| self.local_of(init))
            .unwrap_or(index);
        let Some(Some((start, end))) = self.counters.get(index.index()) else {
            return false;
        };
        if !self.iv(*start, 0).is_some_and(|s| s.lo >= 0.0) {
            return false;
        }
        let counts_xs = match self.f.expr(*end).map(|x| &x.kind) {
            Some(ExprKind::Prim { op, args }) => {
                op.0 == "count" && args.len() == 1 && self.local_of(args[0]) == Some(xs)
            }
            _ => false,
        };
        counts_xs
            && self.binding_sites(index) == 1
            && !self.assigned(index)
            && self.binding_sites(xs) <= 1
            && !self.count_changing(xs)
    }

    /// Whether anything but a store into an item touches the list local `l`: a store to another place of it
    /// (a rebind), a `change`, or a call taking it as an `inout` place. A store into an item writes the item
    /// only, so the count — and any loop bound reading it — stays what it was.
    fn count_changing(&self, l: LocalId) -> bool {
        self.f.stmts.iter().any(|s| match &s.kind {
            StmtKind::Set(pl, _) => pl.local == l && !pl.path.first().is_some_and(|st| matches!(st, Step::Index(_))),
            StmtKind::Change { place, .. } => place.local == l,
            _ => false,
        }) || self.f.exprs.iter().any(|e| match &e.kind {
            ExprKind::Call { args, .. } => args.iter().any(|a| matches!(a, Arg::Place(pl) if pl.local == l)),
            _ => false,
        })
    }

    /// Whether `e`, which may trap, cannot.
    fn trap_is_proven(&self, e: ExprId) -> bool {
        let Some(x) = self.f.expr(e) else { return false };
        match &x.kind {
            ExprKind::Int { op, ity, a, b } => self.int_proven(*op, *ity, *a, *b),
            ExprKind::Prim { op, args } if op.0 == "abs" => {
                let Some(a) = args.first() else { return false };
                match self.int_ty(*a) {
                    Some(t) => self.int_proven(IntOp::Abs, t, *a, None),
                    None => false,
                }
            }
            ExprKind::Convert {
                kind: ConvKind::Checked,
                a,
            } => {
                let Some(Ty::Int(to)) = self.p.types.get(x.ty) else {
                    return false;
                };
                let from_float = matches!(self.ty(*a), Some(Ty::Float(FloatTy::F32 | FloatTy::F64)));
                match self.iv(*a, 0) {
                    Some(i) => i.within(*to) && (i.whole || !from_float),
                    None => false,
                }
            }
            ExprKind::Index(v, i) => match self.ty(*v) {
                Some(Ty::Vec(vt)) => self.lit_int(*i).is_some_and(|k| (0..vt.n as i64).contains(&k)),
                Some(Ty::List { .. }) => self.list_index_in_range(*v, *i),
                _ => false,
            },
            _ => false,
        }
    }

    fn int_proven(&self, op: IntOp, ity: IntTy, a: ExprId, b: Option<ExprId>) -> bool {
        match op {
            IntOp::Add | IntOp::Sub | IntOp::Mul | IntOp::Neg | IntOp::Abs => {
                let fits = |lo: f64, hi: f64| Interval { lo, hi, whole: true }.within(ity);
                let (Some(x), y) = (self.iv(a, 0), b.and_then(|b| self.iv(b, 0))) else {
                    return false;
                };
                if !x.finite() {
                    return false;
                }
                match (op, y) {
                    (IntOp::Neg, _) => fits(-x.hi, -x.lo),
                    (IntOp::Abs, _) => fits(x.lo.abs().min(x.hi.abs()), x.lo.abs().max(x.hi.abs())),
                    (_, Some(y)) if y.finite() => {
                        let c = match op {
                            IntOp::Add => [x.lo + y.lo, x.hi + y.hi],
                            IntOp::Sub => [x.lo - y.hi, x.hi - y.lo],
                            _ => {
                                let p = [x.lo * y.lo, x.lo * y.hi, x.hi * y.lo, x.hi * y.hi];
                                [
                                    p.iter().copied().fold(f64::INFINITY, f64::min),
                                    p.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                                ]
                            }
                        };
                        fits(c[0], c[1])
                    }
                    _ => false,
                }
            }
            IntOp::Div | IntOp::Rem => {
                let Some(c) = b.and_then(|b| self.lit_int(b)) else {
                    return false;
                };
                if c == 0 || (c == -1 && ity.signed()) {
                    return false;
                }
                if !ity.signed() {
                    return true;
                }
                c > 0 && self.iv(a, 0).is_some_and(|x| x.lo >= 0.0)
            }
            _ => false,
        }
    }
}
