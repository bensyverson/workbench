//! A static estimate of a shader's cost: operations for one pixel in the worst case, from each loop's trip bound and
//! the operations of its body over the LIR. Information only: nothing is judged by it, for no measurement says how
//! many operations a GPU survives.
//!
//! **Counted**, one each: a unary or binary operator, a builtin call (`sin` as much as `abs`), a conversion, a
//! `select`, a data-texture word or a texel fetched; a loop adds one per trip for its test and step. A helper counts
//! at every call. An `if` and a `select` take the costlier side.
//!
//! **Ignored**: what an operation really costs on a GPU, the insides of the emitter's guarded functions (`wb_pow`,
//! `wb_word`), moves, field reads and constructors, `break`, `continue` and an early `return` (every loop runs to its
//! bound), and whatever the GLSL compiler removes or shares.
//!
//! **A trip bound** comes from literals, a list's `max` (the count uniform of a data texture and a list struct's
//! `count` alike), `.clamped()`, `min`, `max`, integer `+ - *`, a `let` never stored to and the arguments a helper is
//! called with. A loop with no such bound is counted once and listed in [`Cost::unbounded`].
//!
//! A helper is walked once for each set of argument ranges it is called with, up to [`WALKS`] walks in all. Past that its
//! arguments are taken as unknown and [`Cost::cut_short`] is set, so a chain of calls with ever new ranges stays cheap.

use crate::lir::*;
use bench_ir::SrcSpan;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The estimate for one pixel of a module's entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost {
    pub per_pixel: u64,
    /// The loop whose own operations (its body's, less the loops inside it) are the most for one pixel.
    pub heaviest: Option<HeavyLoop>,
    /// The loops with no static trip bound, each counted as one trip.
    pub unbounded: Vec<SrcSpan>,
    /// The walk ran out of [`WALKS`], so some call's bounds were not followed: a loop bounded by them is unbounded here.
    pub cut_short: bool,
}

/// The most helper walks that follow their arguments' ranges.
pub const WALKS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeavyLoop {
    pub span: SrcSpan,
    /// How many times its body runs for one pixel.
    pub iterations: u64,
    /// The operations those runs take, the loops inside it left out.
    pub operations: u64,
}

pub fn estimate(m: &Module) -> Cost {
    let mut counts = HashMap::new();
    for d in m.data_captures() {
        counts.insert(d.count, i64::from(d.items));
    }
    let mut e = Estimator {
        m,
        counts,
        done: HashMap::new(),
        walks: 0,
        cut_short: false,
    };
    let tally = match m.funcs.len().checked_sub(1) {
        Some(entry) => e.func(entry, Vec::new()),
        None => Tally::default(),
    };
    let mut heaviest: Option<HeavyLoop> = None;
    for l in tally.loops.values() {
        if heaviest.is_none_or(|h| l.operations > h.operations) {
            heaviest = Some(*l);
        }
    }
    Cost {
        per_pixel: tally.operations,
        heaviest,
        unbounded: tally.unbounded.into_values().collect(),
        cut_short: e.cut_short,
    }
}

/// The least and most an integer value can be, each when it is known.
type Range = (Option<i64>, Option<i64>);

const UNKNOWN: Range = (None, None);

type Key = (u32, usize, usize);

fn key(s: SrcSpan) -> Key {
    (s.file.0, s.range.start, s.range.end)
}

/// The operations of some code, and the loops in it.
#[derive(Clone, Default)]
struct Tally {
    operations: u64,
    loops: BTreeMap<Key, HeavyLoop>,
    unbounded: BTreeMap<Key, SrcSpan>,
}

impl Tally {
    fn of(operations: u64) -> Tally {
        Tally {
            operations,
            ..Tally::default()
        }
    }

    fn add(&mut self, other: Tally) {
        self.operations = self.operations.saturating_add(other.operations);
        for (k, l) in other.loops {
            let at = self.loops.entry(k).or_insert(HeavyLoop {
                iterations: 0,
                operations: 0,
                ..l
            });
            at.iterations = at.iterations.saturating_add(l.iterations);
            at.operations = at.operations.saturating_add(l.operations);
        }
        self.unbounded.extend(other.unbounded);
    }

    /// The costlier of two branches; a loop with no bound in either is named.
    fn worse(mut self, mut other: Tally) -> Tally {
        if other.operations > self.operations {
            std::mem::swap(&mut self, &mut other);
        }
        self.unbounded.extend(other.unbounded);
        self
    }

    fn own_loops(&self) -> u64 {
        self.loops.values().fold(0, |a, l| a.saturating_add(l.operations))
    }

    fn times(&mut self, k: u64) {
        self.operations = self.operations.saturating_mul(k);
        for l in self.loops.values_mut() {
            l.iterations = l.iterations.saturating_mul(k);
            l.operations = l.operations.saturating_mul(k);
        }
    }
}

struct Estimator<'m> {
    m: &'m Module,
    /// The count uniform of each data texture, with its list's `max`.
    counts: HashMap<UniformId, i64>,
    /// Each function's tally for the argument ranges it has been called with.
    done: HashMap<(usize, Vec<Range>), Tally>,
    walks: usize,
    cut_short: bool,
}

/// One function's variables while it is walked.
struct Frame {
    ranges: HashMap<VarId, Range>,
    /// The variables some statement stores to: their first value bounds nothing.
    stored: HashSet<VarId>,
}

impl Estimator<'_> {
    fn func(&mut self, i: usize, mut args: Vec<Range>) -> Tally {
        if let Some(t) = self.done.get(&(i, args.clone())) {
            return t.clone();
        }
        if self.walks >= WALKS && args.iter().any(|a| *a != UNKNOWN) {
            self.cut_short = true;
            args.fill(UNKNOWN);
            if let Some(t) = self.done.get(&(i, args.clone())) {
                return t.clone();
            }
        }
        self.walks += 1;
        let m = self.m;
        let Some(f) = m.funcs.get(i) else {
            return Tally::default();
        };
        let mut frame = Frame {
            ranges: HashMap::new(),
            stored: HashSet::new(),
        };
        stored(&f.body, &mut frame.stored);
        for (p, r) in args.iter().enumerate() {
            let v = VarId(p as u32);
            if !frame.stored.contains(&v) {
                frame.ranges.insert(v, *r);
            }
        }
        let t = self.block(&f.body, &mut frame);
        self.done.insert((i, args), t.clone());
        t
    }

    fn block(&mut self, body: &[Stmt], frame: &mut Frame) -> Tally {
        let mut t = Tally::default();
        for s in body {
            match &s.kind {
                StmtKind::Let(v, e) => {
                    if let Some(e) = e {
                        t.add(self.expr(e, frame));
                        if !frame.stored.contains(v) {
                            let r = self.range(e, frame);
                            frame.ranges.insert(*v, r);
                        }
                    }
                }
                StmtKind::Set { index, value, .. } => {
                    if let Some(i) = index {
                        t.add(self.expr(i, frame));
                    }
                    t.add(self.expr(value, frame));
                }
                StmtKind::If { cond, then, els } => {
                    t.add(self.expr(cond, frame));
                    let (a, b) = (self.block(then, frame), self.block(els, frame));
                    t.add(a.worse(b));
                }
                StmtKind::For { var, start, end, body } => {
                    t.add(self.expr(start, frame));
                    t.add(self.expr(end, frame));
                    let (from, to) = (self.range(start, frame), self.range(end, frame));
                    frame.ranges.insert(*var, (from.0, to.1.map(|h| h.saturating_sub(1))));
                    let trips = match (from.0, to.1) {
                        (Some(a), Some(b)) => Some(b.saturating_sub(a).max(0) as u64),
                        _ => None,
                    };
                    let mut inner = self.block(body, frame);
                    if trips.is_none() {
                        inner.unbounded.insert(key(s.span), s.span);
                    }
                    let trips = trips.unwrap_or(1);
                    // the test and step of each trip
                    inner.operations = inner.operations.saturating_add(1);
                    let own = inner.operations.saturating_sub(inner.own_loops());
                    inner.times(trips);
                    let mut mine = Tally::default();
                    mine.loops.insert(
                        key(s.span),
                        HeavyLoop {
                            span: s.span,
                            iterations: trips,
                            operations: own.saturating_mul(trips),
                        },
                    );
                    t.add(inner);
                    t.add(mine);
                }
                StmtKind::Return(e) => t.add(self.expr(e, frame)),
                StmtKind::Break | StmtKind::Continue => {}
            }
        }
        t
    }

    fn expr(&mut self, e: &Expr, frame: &Frame) -> Tally {
        use ExprKind::*;
        let mut t = Tally::default();
        match &e.kind {
            F32(_) | I32(_) | U32(_) | Bool(_) | Var(_) | Uniform(_) | Zero => {}
            Unary(_, a) | Convert(a) | ToInt(a) => {
                t = Tally::of(1);
                t.add(self.expr(a, frame));
            }
            Swizzle(a, _) | Field(a, _) | Bits(a) => t = self.expr(a, frame),
            TextureSize(a) => {
                t = Tally::of(1);
                t.add(self.expr(a, frame));
            }
            Binary(_, a, b) | DataWord(a, b) | TexelFetch(a, b) => {
                t = Tally::of(1);
                t.add(self.expr(a, frame));
                t.add(self.expr(b, frame));
            }
            Index(a, b) => {
                t = self.expr(a, frame);
                t.add(self.expr(b, frame));
            }
            Select(c, a, b) => {
                t = Tally::of(1);
                t.add(self.expr(c, frame));
                let (a, b) = (self.expr(a, frame), self.expr(b, frame));
                t.add(a.worse(b));
            }
            Call(_, xs) => {
                t = Tally::of(1);
                xs.iter().for_each(|x| t.add(self.expr(x, frame)));
            }
            Vector(xs) | MakeStruct(xs) | MakeArray(xs) => xs.iter().for_each(|x| t.add(self.expr(x, frame))),
            Helper(i, xs) => {
                xs.iter().for_each(|x| t.add(self.expr(x, frame)));
                let args = xs.iter().map(|x| self.range(x, frame)).collect();
                t.add(self.func(*i, args));
            }
        }
        t
    }

    fn range(&self, e: &Expr, frame: &Frame) -> Range {
        use ExprKind::*;
        match &e.kind {
            I32(v) => (Some(i64::from(*v)), Some(i64::from(*v))),
            U32(v) => (Some(i64::from(*v)), Some(i64::from(*v))),
            Var(v) => frame.ranges.get(v).copied().unwrap_or(UNKNOWN),
            Uniform(u) => self.counts.get(u).map_or(UNKNOWN, |max| (Some(0), Some(*max))),
            // `<list>.count`
            Field(a, 0) => match self.list_max(a.ty) {
                Some(max) => (Some(0), Some(max)),
                None => UNKNOWN,
            },
            Binary(op, a, b) => {
                let (a, b) = (self.range(a, frame), self.range(b, frame));
                let both = |x: Option<i64>, y: Option<i64>, f: fn(i64, i64) -> i64| Some(f(x?, y?));
                match op {
                    BinOp::AddW => (both(a.0, b.0, i64::saturating_add), both(a.1, b.1, i64::saturating_add)),
                    BinOp::SubW => (both(a.0, b.1, i64::saturating_sub), both(a.1, b.0, i64::saturating_sub)),
                    // of two values known to be 0 or more
                    BinOp::MulW if a.0.is_some_and(|x| x >= 0) && b.0.is_some_and(|x| x >= 0) => {
                        (both(a.0, b.0, i64::saturating_mul), both(a.1, b.1, i64::saturating_mul))
                    }
                    _ => UNKNOWN,
                }
            }
            Call(Builtin::Min, xs) if xs.len() == 2 => {
                let (a, b) = (self.range(&xs[0], frame), self.range(&xs[1], frame));
                let hi = match (a.1, b.1) {
                    (Some(x), Some(y)) => Some(x.min(y)),
                    (x, y) => x.or(y),
                };
                (a.0.zip(b.0).map(|(x, y)| x.min(y)), hi)
            }
            Call(Builtin::Max, xs) if xs.len() == 2 => {
                let (a, b) = (self.range(&xs[0], frame), self.range(&xs[1], frame));
                let lo = match (a.0, b.0) {
                    (Some(x), Some(y)) => Some(x.max(y)),
                    (x, y) => x.or(y),
                };
                (lo, a.1.zip(b.1).map(|(x, y)| x.max(y)))
            }
            Select(c, a, b) => {
                let mut x = self.range(a, frame);
                // `a` is taken only where it passed the test: `.clamped()` is two such selects
                if let Binary(op @ (BinOp::Le | BinOp::Lt), p, q) = &c.kind
                    && p == a
                    && let Some(top) = self.range(q, frame).1
                {
                    let top = if *op == BinOp::Lt { top.saturating_sub(1) } else { top };
                    x.1 = Some(x.1.map_or(top, |h| h.min(top)));
                }
                let y = self.range(b, frame);
                (x.0.zip(y.0).map(|(a, b)| a.min(b)), x.1.zip(y.1).map(|(a, b)| a.max(b)))
            }
            _ => UNKNOWN,
        }
    }

    /// The `max` of a list struct.
    fn list_max(&self, ty: GType) -> Option<i64> {
        let GType::Struct(s) = ty else { return None };
        let d = self.m.structs.get(s.0 as usize)?;
        if d.kind != StructKind::List {
            return None;
        }
        let GType::Array(a) = d.fields.get(1)?.ty else {
            return None;
        };
        self.m.arrays.get(a.0 as usize).map(|a| i64::from(a.len))
    }
}

fn stored(body: &[Stmt], out: &mut HashSet<VarId>) {
    for s in body {
        match &s.kind {
            StmtKind::Set { var, .. } => {
                out.insert(*var);
            }
            StmtKind::If { then, els, .. } => {
                stored(then, out);
                stored(els, out);
            }
            StmtKind::For { body, .. } => stored(body, out),
            _ => {}
        }
    }
}
