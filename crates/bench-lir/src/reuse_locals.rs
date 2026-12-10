//! Reuses LIR locals by liveness: locals of one scalar type whose live ranges do not overlap share
//! a slot, so a function's frame (its locals, 8 bytes each on the wasm engine's stack) is as wide
//! as its live values, not as the number of temporaries the lowering minted. Parameters keep their
//! slots and order; nothing else about a function changes.
//!
//! A linear scan over statement positions (one per statement, in the order the printer shows
//! them). A local's range runs from its first occurrence to its last, with three corrections that
//! make the straight-line range exact in this LIR's structured control:
//!
//! - **Zero.** Every local starts at zero, so a read that some path reaches before any write sees
//!   that zero. Such a local (and every parameter) is live from position 0; sharing its slot with an
//!   earlier local would show it the earlier value. "Some path reaches a read before a write" is a
//!   forward definite-assignment walk: blocks join the states of their `Br`s, an `if` joins its
//!   arms, a loop body is walked from the state on entry (a later pass only has more written).
//! - **Loops.** A local live when a loop begins and read inside it is live on the next pass too, so
//!   its range runs to the loop's end. Nested loops repeat this until nothing changes.
//! - **Hand-over.** A statement reads all its operands before it writes its results, so a local
//!   whose last occurrence is a read-only one at statement `p` may give its slot to a local first
//!   written at `p` (`x = x + 1`-shaped chains collapse to one slot). Two results of one call never
//!   share, nor does a dead result with a live one.

use std::collections::HashMap;

use crate::lir::*;

/// Reuses locals in every function of the program.
pub fn reuse_locals(p: &mut Program) {
    for f in &mut p.funcs {
        reuse_func_locals(f);
    }
}

/// Reuses the locals of one function (see the module docs).
pub fn reuse_func_locals(f: &mut Func) {
    let n = f.locals.len();
    let mut scan = Scan::new(f);
    let mut entry = Bits::new(n);
    (0..f.params).for_each(|i| entry.set(LocalId(i)));
    scan.block(f, f.body, Some(entry));
    let slots = scan.assign(f);
    let used = slots
        .iter()
        .flatten()
        .map(|s| s + 1)
        .max()
        .unwrap_or(0)
        .max(f.params as usize);
    let mut tys: Vec<Option<ScalarTy>> = vec![None; used];
    for (l, s) in slots.iter().enumerate() {
        if let Some(s) = s {
            tys[*s] = Some(f.locals[l]);
        }
    }
    let map = |l: LocalId| LocalId(slots[l.0 as usize].unwrap_or(0) as u32);
    for stmt in f.blocks.iter_mut().flatten() {
        map_locals(stmt, &map);
    }
    // A slot only a dropped, never-occurring local would have used cannot exist; every slot below
    // `used` holds a type unless it is an unused parameter's (kept as is).
    let old = std::mem::take(&mut f.locals);
    f.locals = (0..used)
        .map(|s| tys[s].unwrap_or_else(|| old.get(s).copied().unwrap_or(ScalarTy::I32)))
        .collect();
}

/// A set of locals.
#[derive(Clone, PartialEq)]
struct Bits(Vec<u64>);

impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }
    fn has(&self, l: LocalId) -> bool {
        self.0[l.0 as usize / 64] >> (l.0 % 64) & 1 == 1
    }
    fn set(&mut self, l: LocalId) {
        self.0[l.0 as usize / 64] |= 1 << (l.0 % 64);
    }
    fn meet(&mut self, other: &Bits) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a &= b;
        }
    }
}

/// The locals definitely written on every path here; `None` where nothing reaches (after a branch
/// or a return), which no read cares about.
type State = Option<Bits>;

fn meet(a: State, b: State) -> State {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(mut a), Some(b)) => {
            a.meet(&b);
            Some(a)
        }
    }
}

/// One local's range so far.
#[derive(Clone, Copy)]
struct Range {
    first: u32,
    last: u32,
    /// The last occurrence only reads the local (so a result of that statement may take its slot).
    last_reads_only: bool,
    /// Some path reads it before writing it, or it is a parameter: live from position 0.
    from_start: bool,
    seen: bool,
}

struct Scan {
    ranges: Vec<Range>,
    pos: u32,
    /// Block labels in scope, each with the state of the branches to it so far.
    labels: HashMap<Label, State>,
    /// Each loop's first and last position.
    loops: Vec<(u32, u32)>,
}

impl Scan {
    fn new(f: &Func) -> Scan {
        let mut ranges = vec![
            Range {
                first: 0,
                last: 0,
                last_reads_only: false,
                from_start: false,
                seen: false,
            };
            f.locals.len()
        ];
        for r in ranges.iter_mut().take(f.params as usize) {
            r.from_start = true;
            r.seen = true;
        }
        Scan {
            ranges,
            pos: 0,
            labels: HashMap::new(),
            loops: Vec::new(),
        }
    }

    fn touch(&mut self, l: LocalId, reads: bool, writes: bool) {
        let p = self.pos;
        let Some(r) = self.ranges.get_mut(l.0 as usize) else {
            return;
        };
        if !r.seen {
            *r = Range {
                first: p,
                last: p,
                last_reads_only: reads && !writes,
                seen: true,
                ..*r
            };
            return;
        }
        if r.last == p {
            r.last_reads_only &= reads && !writes;
        } else {
            r.last = p;
            r.last_reads_only = reads && !writes;
        }
    }

    fn read(&mut self, o: &Operand, st: &State) {
        if let Operand::Local(l) = o {
            if !st.as_ref().is_none_or(|s| s.has(*l))
                && let Some(r) = self.ranges.get_mut(l.0 as usize)
            {
                r.from_start = true;
            }
            self.touch(*l, true, false);
        }
    }

    fn branch(&mut self, l: Label, st: &State) {
        if let Some(seen) = self.labels.get_mut(&l) {
            *seen = meet(seen.take(), st.clone());
        }
    }

    fn block(&mut self, f: &Func, b: BlockId, mut st: State) -> State {
        let Some(stmts) = f.blocks.get(b.0 as usize) else {
            return st;
        };
        for s in stmts {
            self.pos += 1;
            let p = self.pos;
            match s {
                Stmt::Block { label, body } => {
                    self.labels.insert(*label, None);
                    let end = self.block(f, *body, st);
                    let joined = self.labels.remove(label).unwrap_or(None);
                    st = meet(end, joined);
                }
                Stmt::Loop { body, .. } => {
                    // A `Br` to the loop's own label starts another pass, whose state has only more
                    // written than this one, so it adds no constraint.
                    st = self.block(f, *body, st);
                    self.loops.push((p, self.pos));
                }
                Stmt::If { cond, then, els } => {
                    self.read(cond, &st);
                    let a = self.block(f, *then, st.clone());
                    let b = match els {
                        Some(e) => self.block(f, *e, st.clone()),
                        None => st.clone(),
                    };
                    st = meet(a, b);
                }
                Stmt::Br(l) => {
                    self.branch(*l, &st);
                    st = None;
                }
                Stmt::BrIf { cond, label } => {
                    self.read(cond, &st);
                    self.branch(*label, &st);
                }
                Stmt::BrTable { index, labels, default } => {
                    self.read(index, &st);
                    for l in labels.iter().chain([default]) {
                        self.branch(*l, &st);
                    }
                    st = None;
                }
                Stmt::Return(vs) | Stmt::Fail(vs) => {
                    for v in vs {
                        self.read(v, &st);
                    }
                    st = None;
                }
                _ => {
                    let (mut reads, mut writes) = (Vec::new(), Vec::new());
                    simple_locals(s, &mut reads, &mut writes);
                    for o in &reads {
                        self.read(o, &st);
                    }
                    for w in writes {
                        self.touch(w, false, true);
                        if let Some(s) = st.as_mut() {
                            s.set(w);
                        }
                    }
                }
            }
        }
        st
    }

    /// Assigns each occurring local a slot (`None` for one that never occurs and is not a
    /// parameter), parameters first in their own order.
    fn assign(&mut self, f: &Func) -> Vec<Option<usize>> {
        // A local live when a loop starts and used inside it lives to the loop's end; repeat for
        // the loops that extension reaches.
        loop {
            let mut changed = false;
            for &(s, e) in &self.loops {
                for r in self.ranges.iter_mut().filter(|r| r.seen) {
                    let first = if r.from_start { 0 } else { r.first };
                    if first < s && r.last >= s && r.last < e {
                        r.last = e;
                        r.last_reads_only = false;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let n = f.locals.len();
        let mut order: Vec<usize> = (0..n).filter(|&l| self.ranges[l].seen).collect();
        let start = |l: usize| {
            if self.ranges[l].from_start {
                0
            } else {
                self.ranges[l].first
            }
        };
        order.sort_by_key(|&l| (start(l), l));
        let mut slots = vec![None; n];
        let mut slot_ty: Vec<ScalarTy> = Vec::new();
        // Occupied slots: (last position, whether that last use only reads, slot).
        let mut active: Vec<(u32, bool, usize)> = Vec::new();
        let mut free: Vec<usize> = Vec::new();
        for l in order {
            let (s, ty) = (start(l), f.locals[l]);
            // Written first at `s` (not from the start): a read-only last use at `s` hands over.
            let handover = !self.ranges[l].from_start;
            active.retain(|&(end, ro, slot)| {
                let done = end < s || (handover && end == s && ro);
                if done {
                    free.push(slot);
                }
                !done
            });
            let pick = free.iter().rposition(|&x| slot_ty[x] == ty);
            let slot = match pick {
                Some(i) if l >= f.params as usize => free.remove(i),
                _ => {
                    slot_ty.push(ty);
                    slot_ty.len() - 1
                }
            };
            slots[l] = Some(slot);
            active.push((self.ranges[l].last, self.ranges[l].last_reads_only, slot));
        }
        slots
    }
}

/// The operands a non-control statement reads and the locals it writes.
fn simple_locals(s: &Stmt, reads: &mut Vec<Operand>, writes: &mut Vec<LocalId>) {
    match s {
        Stmt::Set { dst, op } => {
            match op {
                Op::Move(a) | Op::Un(_, _, a) | Op::Convert { a, .. } | Op::Reinterpret { a, .. } => reads.push(*a),
                Op::Bin(_, _, a, b) => reads.extend([*a, *b]),
                Op::Select { cond, a, b } => reads.extend([*cond, *a, *b]),
                Op::Load { addr, .. } => reads.push(*addr),
                Op::RunBlock => {}
            }
            writes.push(*dst);
        }
        Stmt::Store { addr, value, .. } => reads.extend([*addr, *value]),
        Stmt::Copy { dst, src, len } => reads.extend([*dst, *src, *len]),
        Stmt::Fill { dst, byte, len } => reads.extend([*dst, *byte, *len]),
        Stmt::Call { dsts, args, .. } => {
            reads.extend(args.iter().copied());
            writes.extend(dsts.iter().copied());
        }
        Stmt::Charge { n, .. } | Stmt::Reserve { n, .. } => reads.push(*n),
        Stmt::TrapIf { cond, .. } => reads.push(*cond),
        Stmt::Alloc { dst, size } => {
            reads.push(*size);
            writes.push(*dst);
        }
        Stmt::Dup(v) | Stmt::Drop { value: v, .. } => reads.push(*v),
        Stmt::Unique { dst, value, .. } => {
            reads.push(*value);
            writes.push(*dst);
        }
        Stmt::Tick(_) | Stmt::Enter(_) | Stmt::Leave | Stmt::Hold | Stmt::Settle(_) | Stmt::Site(_) | Stmt::Halt => {}
        // Control statements are the scan's own.
        Stmt::Block { .. }
        | Stmt::Loop { .. }
        | Stmt::If { .. }
        | Stmt::Br(_)
        | Stmt::BrIf { .. }
        | Stmt::BrTable { .. }
        | Stmt::Return(_)
        | Stmt::Fail(_) => {}
    }
}

/// Renames every local a statement names (its own operands only, not its nested blocks').
fn map_locals(s: &mut Stmt, m: &impl Fn(LocalId) -> LocalId) {
    let o = |x: &mut Operand| {
        if let Operand::Local(l) = x {
            *l = m(*l);
        }
    };
    match s {
        Stmt::Set { dst, op } => {
            *dst = m(*dst);
            match op {
                Op::Move(a) | Op::Un(_, _, a) | Op::Convert { a, .. } | Op::Reinterpret { a, .. } => o(a),
                Op::Bin(_, _, a, b) => {
                    o(a);
                    o(b);
                }
                Op::Select { cond, a, b } => {
                    o(cond);
                    o(a);
                    o(b);
                }
                Op::Load { addr, .. } => o(addr),
                Op::RunBlock => {}
            }
        }
        Stmt::Store { addr, value, .. } => {
            o(addr);
            o(value);
        }
        Stmt::Copy { dst, src, len } => {
            o(dst);
            o(src);
            o(len);
        }
        Stmt::Fill { dst, byte, len } => {
            o(dst);
            o(byte);
            o(len);
        }
        Stmt::Call { dsts, args, .. } => {
            for d in dsts {
                *d = m(*d);
            }
            args.iter_mut().for_each(o);
        }
        Stmt::If { cond, .. } => o(cond),
        Stmt::BrIf { cond, .. } => o(cond),
        Stmt::BrTable { index, .. } => o(index),
        Stmt::Return(vs) | Stmt::Fail(vs) => vs.iter_mut().for_each(o),
        Stmt::Charge { n, .. } | Stmt::Reserve { n, .. } => o(n),
        Stmt::TrapIf { cond, .. } => o(cond),
        Stmt::Alloc { dst, size } => {
            *dst = m(*dst);
            o(size);
        }
        Stmt::Dup(v) | Stmt::Drop { value: v, .. } => o(v),
        Stmt::Unique { dst, value, .. } => {
            *dst = m(*dst);
            o(value);
        }
        Stmt::Block { .. }
        | Stmt::Loop { .. }
        | Stmt::Br(_)
        | Stmt::Tick(_)
        | Stmt::Enter(_)
        | Stmt::Leave
        | Stmt::Hold
        | Stmt::Settle(_)
        | Stmt::Site(_)
        | Stmt::Halt => {}
    }
}
