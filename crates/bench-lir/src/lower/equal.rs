//! Equality on values of any type the lowering lays out, written once and used for `==`, `contains`,
//! `indexOf`, map keys and sets. The walk follows the *type* and the layout's shape together. A
//! typed name's value of one case never equals one of another (`[typed.value]`).
//!
//! Two modes (`Z`): IEEE (`==`: a `nan` is unequal to everything) and SameValueZero (keys,
//! `contains`: a `nan` equals a `nan`; `-0 == 0` holds in both). The code is the bar of bench-rt's
//! `eq_one` and `val_cmp`.
//!
//! **No recursion over a value.** What a value holds behind a counted pointer is compared by a loop
//! with a pending stack in the run block (`rt_walk_push`, like the drop loop): a step function per
//! list or box kind compares the block's own parts and pushes the pairs of blocks inside; one
//! driver `rt_eq` pops pairs and calls the step of each pair's kind. A string is compared in place.
//! Comparing never counts a step or a cell and never traps.

use super::emit::Emit;
use super::{Lowerer, NotCompiled, R};
use crate::layout::{Shape, align_up};
use crate::lir::{
    BinKind, Callee, Const, Func, FuncBuilder, FuncId, HeapId, LocalId, Mem, Op, Operand, ScalarTy, Stmt, UnKind,
};
use crate::run_block as rb;
use bench_ir::{SrcSpan, Ty, TypeId};

const I32: ScalarTy = ScalarTy::I32;

/// A stand-in for the prelude's `rt_walk_push`, whose id is known only once the prelude is added;
/// the lowering patches every call of it then.
pub(super) const WALK_PUSH: FuncId = FuncId(u32::MAX - 1);

pub(super) fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

/// How floats compare: IEEE, or SameValueZero, fixed here or by a flag the caller holds.
#[derive(Clone, Copy)]
pub(crate) enum Z {
    Ieee,
    Zero,
    Dyn(Operand),
}

impl Z {
    pub(super) fn op(self) -> Operand {
        match self {
            Z::Ieee => c32(0),
            Z::Zero => c32(1),
            Z::Dyn(o) => o,
        }
    }
}

/// What a walk does at a counted pointer: compare through the driver now (`Call`), or leave the pair
/// on the pending stack for the loop that is already running (`Push`, inside a step).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ptrs {
    Call,
    Push,
}

fn bin(em: &mut Emit, k: BinKind, ty: ScalarTy, a: Operand, b: Operand) -> Operand {
    em.tmp(I32, Op::Bin(k, ty, a, b))
}

fn and_all(em: &mut Emit, mut xs: Vec<Operand>) -> Operand {
    let Some(mut acc) = xs.pop() else {
        return c32(1);
    };
    while let Some(x) = xs.pop() {
        acc = bin(em, BinKind::And, I32, x, acc);
    }
    acc
}

/// `a == b` at one scalar slot: IEEE, with a `nan` pair also equal when `z` allows it.
fn scalar_eq(em: &mut Emit, ty: ScalarTy, a: Operand, b: Operand, z: Z) -> Operand {
    let e = bin(em, BinKind::Eq, ty, a, b);
    if ty.is_int() || matches!(z, Z::Ieee) {
        return e;
    }
    let (na, nb) = (bin(em, BinKind::Ne, ty, a, a), bin(em, BinKind::Ne, ty, b, b));
    let mut both = bin(em, BinKind::And, I32, na, nb);
    if let Z::Dyn(flag) = z {
        both = bin(em, BinKind::And, I32, both, flag);
    }
    bin(em, BinKind::Or, I32, e, both)
}

/// The types of a record's, tuple's or vector's parts, in order (a vector's lanes are scalars: the
/// type is not read).
fn part_types(ir: &bench_ir::Program, ty: TypeId, n: usize) -> Vec<TypeId> {
    match ir.types.get(ty) {
        Some(Ty::Record { fields, .. }) => fields.iter().map(|f| f.ty).collect(),
        Some(Ty::Tuple(items)) => items.clone(),
        _ => vec![ty; n],
    }
}

fn case_types(ir: &bench_ir::Program, ty: TypeId) -> Vec<Vec<TypeId>> {
    match ir.types.get(ty) {
        Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => {
            cases.iter().map(|c| c.fields.iter().map(|f| f.ty).collect()).collect()
        }
        _ => Vec::new(),
    }
}

/// Whether `ty` and everything it holds has no float or vector (a typed name's value holds a
/// float case, so it does not qualify).
fn float_free(types: &bench_ir::TypeTable, ty: TypeId) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![ty];
    while let Some(t) = todo.pop() {
        if !seen.insert(t) {
            continue;
        }
        match types.get(t) {
            Some(Ty::Float(_) | Ty::Vec(_)) => return false,
            Some(x) => todo.extend(x.children()),
            None => return false,
        }
    }
    true
}

fn stub(name: &str, params: usize, results: usize) -> Func {
    FuncBuilder::new(name, &vec![I32; params], &vec![I32; results], false).finish()
}

impl Lowerer<'_> {
    /// `a == b` of two values the checker takes as comparable across forms (`[decide.bytes-lists]`):
    /// a `[u8]` and a `Bytes` are the same memory, so the compare runs at one of the two types, and
    /// an optional unwrapped on one side takes its presence first.
    pub(super) fn eq_pair(
        &mut self,
        em: &mut Emit,
        ta: TypeId,
        tb: TypeId,
        a: &[Operand],
        b: &[Operand],
        at: SrcSpan,
    ) -> R<Operand> {
        if ta == tb {
            return self.eq_values(em, ta, a, b, Z::Ieee, Ptrs::Call, at);
        }
        if !self.ir.types.comparable(ta, tb) {
            return Err(NotCompiled::new("== on types of different forms", at));
        }
        match (
            matches!(self.ir.types.get(ta), Some(Ty::Opt(_))),
            matches!(self.ir.types.get(tb), Some(Ty::Opt(_))),
        ) {
            // One side optional, the other not: the optional's presence decides, and its payload
            // compares as the other side's type (the two are one memory).
            (true, false) => {
                let Some(Ty::Opt(inner)) = self.ir.types.get(ta) else {
                    unreachable!()
                };
                self.eq_present(em, ta, *inner, a, b, at)
            }
            (false, true) => {
                let Some(Ty::Opt(inner)) = self.ir.types.get(tb) else {
                    unreachable!()
                };
                self.eq_present(em, tb, *inner, b, a, at)
            }
            // Both optional or neither: the same memory under two names — compare at `ta`'s layout.
            _ => self.eq_values(em, ta, a, b, Z::Ieee, Ptrs::Call, at),
        }
    }

    /// `a == b` with `a` an optional of `inner` and `b` an `inner`'s same-form value: `b` when `a`
    /// holds one, else 0 without touching `a`'s payload (a none's pointer slot holds nothing).
    fn eq_present(
        &mut self,
        em: &mut Emit,
        opt_ty: TypeId,
        inner: TypeId,
        a: &[Operand],
        b: &[Operand],
        at: SrcSpan,
    ) -> R<Operand> {
        let lay = self.lay(opt_ty, at)?;
        let Shape::Opt { slot, .. } = &lay.shape else {
            return Err(NotCompiled::new("optional of a non-optional", at));
        };
        let (slot, pres) = (*slot as usize, a[*slot as usize]);
        let payload = &a[slot + 1..];
        let res = em.local(I32);
        em.set(res, Op::Move(c32(0)));
        em.open();
        let eqv = self.eq_values(em, inner, payload, b, Z::Ieee, Ptrs::Call, at)?;
        em.set(res, Op::Move(eqv));
        let then = em.close();
        em.emit(Stmt::If {
            cond: pres,
            then,
            els: None,
        });
        Ok(Operand::Local(res))
    }

    /// `a == b` of two values of type `ty` (flat slots): an `i32`.
    #[allow(clippy::too_many_arguments)]
    pub fn eq_values(
        &mut self,
        em: &mut Emit,
        ty: TypeId,
        a: &[Operand],
        b: &[Operand],
        z: Z,
        ptrs: Ptrs,
        at: SrcSpan,
    ) -> R<Operand> {
        if super::param::holds_param(&self.ir.types, ty) {
            return Err(NotCompiled::new("== on a Param", at));
        }
        self.eq_copies(em, ty, a, b, z, ptrs, at)
    }

    /// [`Lowerer::eq_values`] of any type, comparing what a `Param` copied and not its reference
    /// (a record's reference slot has no field, so the walk passes it by).
    #[allow(clippy::too_many_arguments)]
    pub fn eq_copies(
        &mut self,
        em: &mut Emit,
        ty: TypeId,
        a: &[Operand],
        b: &[Operand],
        z: Z,
        ptrs: Ptrs,
        at: SrcSpan,
    ) -> R<Operand> {
        let lay = self.lay(ty, at)?;
        self.eq_walk(em, ty, &lay.shape, &lay.flat, a, b, z, ptrs, at)
    }

    #[allow(clippy::too_many_arguments)]
    fn eq_walk(
        &mut self,
        em: &mut Emit,
        ty: TypeId,
        shape: &Shape,
        flat: &[ScalarTy],
        a: &[Operand],
        b: &[Operand],
        z: Z,
        ptrs: Ptrs,
        at: SrcSpan,
    ) -> R<Operand> {
        let ir = self.ir;
        Ok(match shape {
            Shape::Scalar { slot, .. } => {
                let i = *slot as usize;
                scalar_eq(em, flat[i], a[i], b[i], z)
            }
            Shape::Pointer { slot, ty: pty, .. } => {
                let i = *slot as usize;
                self.eq_ptr(em, *pty, a[i], b[i], z, ptrs, at)?
            }
            Shape::Fields(parts) => {
                let tys = part_types(ir, ty, parts.len());
                let mut xs = Vec::new();
                for (p, t) in parts.iter().zip(tys) {
                    xs.push(self.eq_walk(em, t, p, flat, a, b, z, ptrs, at)?);
                }
                and_all(em, xs)
            }
            Shape::Opt { slot, inner, .. } => {
                let i = *slot as usize;
                let Some(Ty::Opt(ity)) = ir.types.get(ty) else {
                    return Err(NotCompiled::new("optional of a non-optional", at));
                };
                let same = bin(em, BinKind::Eq, I32, a[i], b[i]);
                if inner.has_pointers() {
                    let r = em.local(I32);
                    // Set on every pass: this may sit in a loop (a list's step), and a stale 1
                    // from the last element would call a presence mismatch equal.
                    em.set(r, Op::Move(c32(0)));
                    em.open();
                    em.open();
                    let inner_eq = self.eq_walk(em, *ity, inner, flat, a, b, z, ptrs, at)?;
                    em.set(r, Op::Move(inner_eq));
                    let present = em.close();
                    em.open();
                    em.set(r, Op::Move(c32(1)));
                    let absent = em.close();
                    em.emit(Stmt::If {
                        cond: a[i],
                        then: present,
                        els: Some(absent),
                    });
                    let then = em.close();
                    em.emit(Stmt::If {
                        cond: same,
                        then,
                        els: None,
                    });
                    Operand::Local(r)
                } else {
                    let inner_eq = self.eq_walk(em, *ity, inner, flat, a, b, z, ptrs, at)?;
                    let absent = em.tmp(I32, Op::Un(UnKind::Eqz, I32, a[i]));
                    let either = bin(em, BinKind::Or, I32, absent, inner_eq);
                    bin(em, BinKind::And, I32, same, either)
                }
            }
            Shape::Union { slot, cases, .. } => {
                let i = *slot as usize;
                let tys = case_types(ir, ty);
                let eq_case = |me: &mut Self, em: &mut Emit, k: usize, fields: &[Shape]| -> R<Operand> {
                    let mut xs = Vec::new();
                    for (j, p) in fields.iter().enumerate() {
                        let t = tys.get(k).and_then(|c| c.get(j)).copied().unwrap_or(ty);
                        xs.push(me.eq_walk(em, t, p, flat, a, b, z, ptrs, at)?);
                    }
                    Ok(and_all(em, xs))
                };
                let same_tag = bin(em, BinKind::Eq, I32, a[i], b[i]);
                if shape.has_pointers() {
                    let r = em.local(I32);
                    em.open();
                    em.set(r, Op::Move(c32(1)));
                    for (k, fields) in cases.iter().enumerate() {
                        if fields.is_empty() {
                            continue;
                        }
                        let hit = bin(em, BinKind::Eq, I32, a[i], c32(k as i32));
                        em.open();
                        let all = eq_case(self, em, k, fields)?;
                        em.set(r, Op::Move(all));
                        let then = em.close();
                        em.emit(Stmt::If {
                            cond: hit,
                            then,
                            els: None,
                        });
                    }
                    let then = em.close();
                    // A tag mismatch is unequal: the flag starts at 0 and the arms set it.
                    em.set(r, Op::Move(c32(0)));
                    em.emit(Stmt::If {
                        cond: same_tag,
                        then,
                        els: None,
                    });
                    Operand::Local(r)
                } else {
                    let mut xs = vec![same_tag];
                    for (k, fields) in cases.iter().enumerate() {
                        let other = bin(em, BinKind::Ne, I32, a[i], c32(k as i32));
                        let all = eq_case(self, em, k, fields)?;
                        xs.push(bin(em, BinKind::Or, I32, other, all));
                    }
                    and_all(em, xs)
                }
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn eq_ptr(
        &mut self,
        em: &mut Emit,
        pty: TypeId,
        pa: Operand,
        pb: Operand,
        z: Z,
        ptrs: Ptrs,
        at: SrcSpan,
    ) -> R<Operand> {
        let ir = self.ir;
        let heap_kind = match ir.types.get(pty) {
            Some(Ty::Str) => {
                let f = self.str_eq_func();
                let d = em.local(I32);
                em.emit(Stmt::Call {
                    dsts: vec![d],
                    callee: Callee::Func(f),
                    args: vec![pa, pb],
                });
                return Ok(Operand::Local(d));
            }
            Some(Ty::List { .. } | Ty::Bytes | Ty::Map { .. } | Ty::Set { .. }) => true,
            Some(t) if t.is_nominal() && self.is_boxed_ty(pty) => true,
            _ => false,
        };
        if !heap_kind {
            return Err(NotCompiled::new("== on a pointer of no kind", at));
        }
        let h = self.heap_id(pty, at)?;
        self.eq_step(pty, at)?;
        let hop = c32(h.0 as i32);
        // A value with no float equals itself under IEEE too, so an identical pair may be skipped
        // (a doubling DAG compared with itself would otherwise visit every path); nothing inside
        // compares a float, so the flag changes nothing else.
        let zop = if float_free(&ir.types, pty) { c32(1) } else { z.op() };
        Ok(match ptrs {
            Ptrs::Call => {
                let f = self.eq_driver_id();
                let d = em.local(I32);
                em.emit(Stmt::Call {
                    dsts: vec![d],
                    callee: Callee::Func(f),
                    args: vec![pa, pb, hop, zop],
                });
                Operand::Local(d)
            }
            Ptrs::Push => {
                em.emit(Stmt::Call {
                    dsts: Vec::new(),
                    callee: Callee::Func(WALK_PUSH),
                    args: vec![pa, pb, hop, zop],
                });
                c32(1)
            }
        })
    }

    /// The driver's id, its body made when the program is finished (it dispatches on every step
    /// registered by then).
    pub(super) fn eq_driver_id(&mut self) -> FuncId {
        if let Some(f) = self.eq_driver {
            return f;
        }
        let f = self.out.add_func(stub("rt_eq", 4, 1));
        self.eq_driver = Some(f);
        f
    }

    /// The step function of pointer type `pty` (a list or a box): `step(p, q, z) -> i32` compares
    /// the two blocks' own parts and pushes what they hold behind pointers. Made once per type.
    fn eq_step(&mut self, pty: TypeId, at: SrcSpan) -> R<FuncId> {
        if let Some((_, f)) = self.eq_steps.get(&pty) {
            return Ok(*f);
        }
        let h = self.heap_id(pty, at)?;
        let id = self.out.add_func(stub("eq_step", 3, 1));
        // Registered before the body, so a type that holds itself finds its own step.
        self.eq_steps.insert(pty, (h, id));
        let mut em = Emit::new(&format!("eq_step_{}", h.0), &[I32, I32, I32], &[I32]);
        let (p, q) = (Operand::Local(LocalId(0)), Operand::Local(LocalId(1)));
        let z = Z::Dyn(Operand::Local(LocalId(2)));
        let ir = self.ir;
        let ret = |em: &mut Emit, cond: Operand, v: i32| {
            em.open();
            em.emit(Stmt::Return(vec![c32(v)]));
            let then = em.close();
            em.emit(Stmt::If { cond, then, els: None });
        };
        match ir.types.get(pty) {
            Some(Ty::Map { .. } | Ty::Set { .. }) => self.eq_map_step(&mut em, pty, z, at)?,
            Some(Ty::List { .. } | Ty::Bytes) => {
                let (elem, item) = match ir.types.get(pty) {
                    Some(Ty::List { elem, .. }) => (*elem, self.lay(*elem, at)?),
                    _ => (pty, std::rc::Rc::new(crate::layout::byte_layout())),
                };
                let (items_at, stride) = (align_up(12, item.align), item.size);
                let load_len = |em: &mut Emit, x: Operand| {
                    em.tmp(
                        I32,
                        Op::Load {
                            mem: Mem::I32,
                            addr: x,
                            offset: 4,
                        },
                    )
                };
                let (lp, lq) = (load_len(&mut em, p), load_len(&mut em, q));
                let differ = bin(&mut em, BinKind::Ne, I32, lp, lq);
                ret(&mut em, differ, 0);
                let i = em.local(I32);
                let (brk, top) = (em.label(), em.label());
                em.open();
                em.open();
                let done = bin(&mut em, BinKind::GeU, I32, Operand::Local(i), lp);
                em.emit(Stmt::BrIf { cond: done, label: brk });
                let off = bin(&mut em, BinKind::Mul, I32, Operand::Local(i), c32(stride as i32));
                let (aa, ab) = (
                    bin(&mut em, BinKind::Add, I32, p, off),
                    bin(&mut em, BinKind::Add, I32, q, off),
                );
                let (da, db) = (em.locals_of(&item.flat), em.locals_of(&item.flat));
                super::shape::load(&mut em, &item.shape, &da, aa, items_at);
                super::shape::load(&mut em, &item.shape, &db, ab, items_at);
                let (xa, xb): (Vec<Operand>, Vec<Operand>) = (
                    da.iter().map(|l| Operand::Local(*l)).collect(),
                    db.iter().map(|l| Operand::Local(*l)).collect(),
                );
                let r = self.eq_walk(&mut em, elem, &item.shape, &item.flat, &xa, &xb, z, Ptrs::Push, at)?;
                let ne = em.tmp(I32, Op::Un(UnKind::Eqz, I32, r));
                ret(&mut em, ne, 0);
                em.set(i, Op::Bin(BinKind::Add, I32, Operand::Local(i), c32(1)));
                em.emit(Stmt::Br(top));
                let body = em.close();
                em.emit(Stmt::Loop { label: top, body });
                let outer = em.close();
                em.emit(Stmt::Block {
                    label: brk,
                    body: outer,
                });
                em.emit(Stmt::Return(vec![c32(1)]));
            }
            _ => {
                let cl = self.box_layout(pty, at)?;
                let boxat = super::boxed::contents_at(&cl);
                let (da, db) = (em.locals_of(&cl.flat), em.locals_of(&cl.flat));
                super::shape::load(&mut em, &cl.shape, &da, p, boxat);
                super::shape::load(&mut em, &cl.shape, &db, q, boxat);
                let (xa, xb): (Vec<Operand>, Vec<Operand>) = (
                    da.iter().map(|l| Operand::Local(*l)).collect(),
                    db.iter().map(|l| Operand::Local(*l)).collect(),
                );
                let r = self.eq_walk(&mut em, pty, &cl.shape, &cl.flat, &xa, &xb, z, Ptrs::Push, at)?;
                em.emit(Stmt::Return(vec![r]));
            }
        }
        let mut f = em.finish();
        f.status = false;
        self.out.funcs[id.0 as usize] = f;
        Ok(id)
    }

    /// Writes the driver `rt_eq(p, q, h, z) -> i32` once every step is known: pops pending pairs
    /// and calls the step of each pair's heap kind, until none is left or a pair differs.
    pub(super) fn build_eq_driver(&mut self) {
        let Some(id) = self.eq_driver else { return };
        let mut steps: Vec<(HeapId, FuncId)> = self.eq_steps.values().copied().collect();
        steps.sort_by_key(|(h, _)| h.0);
        let memo_new = self.out.add_func(super::memo::memo_new());
        let memo_free = self.out.add_func(super::memo::memo_free());
        let memo_insert = self.out.add_func(super::memo::memo_insert());
        let mut b = FuncBuilder::new("rt_eq", &[I32, I32, I32, I32], &[I32], false);
        let (p, q, h, z) = (b.param(0), b.param(1), b.param(2), b.param(3));
        let same = b.let_(I32, Op::Bin(BinKind::Eq, I32, p.into(), q.into()));
        let skip = b.let_(I32, Op::Bin(BinKind::And, I32, same.into(), z.into()));
        b.if_(skip, |b| b.emit(Stmt::Return(vec![c32(1)])));
        let rbk = b.let_(I32, Op::RunBlock);
        let ld = |b: &mut FuncBuilder, addr: LocalId, off: u32| {
            b.let_(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: addr.into(),
                    offset: off,
                },
            )
        };
        let base = ld(&mut b, rbk, rb::WALK_LEN);
        b.emit(Stmt::Call {
            dsts: Vec::new(),
            callee: Callee::Func(WALK_PUSH),
            args: vec![p.into(), q.into(), h.into(), c32(0)],
        });
        // The pairs compared so far, and the memo of them once there are enough to be worth one.
        let compared = b.let_(I32, Op::Move(c32(0)));
        let memo = b.let_(I32, Op::Move(c32(0)));
        let free_memo = |b: &mut FuncBuilder| {
            b.if_(memo, |b| {
                b.emit(Stmt::Call {
                    dsts: Vec::new(),
                    callee: Callee::Func(memo_free),
                    args: vec![memo.into()],
                });
            });
        };
        b.block(|b, out| {
            b.loop_(|b, top| {
                let len = ld(b, rbk, rb::WALK_LEN);
                let empty = b.let_(I32, Op::Bin(BinKind::Eq, I32, len.into(), base.into()));
                b.emit(Stmt::BrIf {
                    cond: empty.into(),
                    label: out,
                });
                let last = b.let_(I32, Op::Bin(BinKind::Sub, I32, len.into(), c32(1)));
                b.emit(Stmt::Store {
                    mem: Mem::I32,
                    addr: rbk.into(),
                    offset: rb::WALK_LEN,
                    value: last.into(),
                });
                let stack = ld(b, rbk, rb::WALK);
                let off = b.let_(I32, Op::Bin(BinKind::Mul, I32, last.into(), c32(12)));
                let e = b.let_(I32, Op::Bin(BinKind::Add, I32, stack.into(), off.into()));
                let (cp, cq, ch) = (ld(b, e, 0), ld(b, e, 4), ld(b, e, 8));
                // As bench-rt's `eq`: after 64 pairs, one already seen is skipped.
                b.emit(Stmt::Set {
                    dst: compared,
                    op: Op::Bin(BinKind::Add, I32, compared.into(), c32(1)),
                });
                let memoizing = b.let_(
                    I32,
                    Op::Bin(BinKind::GtU, I32, compared.into(), c32(super::memo::UNMEMOIZED)),
                );
                b.if_(memoizing, |b| {
                    let none = b.let_(I32, Op::Un(UnKind::Eqz, I32, memo.into()));
                    b.if_(none, |b| {
                        b.emit(Stmt::Call {
                            dsts: vec![memo],
                            callee: Callee::Func(memo_new),
                            args: Vec::new(),
                        });
                    });
                    let fresh = b.local(I32);
                    b.emit(Stmt::Call {
                        dsts: vec![fresh],
                        callee: Callee::Func(memo_insert),
                        args: vec![memo.into(), cp.into(), cq.into()],
                    });
                    let seen = b.let_(I32, Op::Un(UnKind::Eqz, I32, fresh.into()));
                    b.if_(seen, |b| b.emit(Stmt::Br(top)));
                });
                for (hk, step) in &steps {
                    let is = b.let_(I32, Op::Bin(BinKind::Eq, I32, ch.into(), c32(hk.0 as i32)));
                    b.if_(is, |b| {
                        let r = b.local(I32);
                        b.emit(Stmt::Call {
                            dsts: vec![r],
                            callee: Callee::Func(*step),
                            args: vec![cp.into(), cq.into(), z.into()],
                        });
                        let bad = b.let_(I32, Op::Un(UnKind::Eqz, I32, r.into()));
                        b.if_(bad, |b| {
                            b.emit(Stmt::Store {
                                mem: Mem::I32,
                                addr: rbk.into(),
                                offset: rb::WALK_LEN,
                                value: base.into(),
                            });
                            free_memo(b);
                            b.emit(Stmt::Return(vec![c32(0)]));
                        });
                        b.emit(Stmt::Br(top));
                    });
                }
                b.emit(Stmt::Br(top));
            });
        });
        free_memo(&mut b);
        b.emit(Stmt::Return(vec![c32(1)]));
        self.out.funcs[id.0 as usize] = b.finish();
    }
}

/// A program of one function `eq$probe(a, b) -> i32` that compares the values of `ty` stored at the
/// addresses `a` and `b` (by the layout), IEEE or SameValueZero, for the tests that hold the
/// compare to bench-rt's `val_eq` and `same_value_zero` on values no source program can make.
#[doc(hidden)]
pub fn probe_eq(
    ir: &bench_ir::Program,
    ty: TypeId,
    same_value_zero: bool,
) -> Result<(crate::lir::Program, FuncId), NotCompiled> {
    let mut lw = Lowerer::new(ir);
    let at = super::none_span();
    let lay = lw.lay(ty, at)?;
    let mut em = Emit::new("eq$probe", &[I32, I32], &[I32]);
    let (da, db) = (em.locals_of(&lay.flat), em.locals_of(&lay.flat));
    super::shape::load(&mut em, &lay.shape, &da, Operand::Local(LocalId(0)), 0);
    super::shape::load(&mut em, &lay.shape, &db, Operand::Local(LocalId(1)), 0);
    let (va, vb): (Vec<Operand>, Vec<Operand>) = (
        da.iter().map(|l| Operand::Local(*l)).collect(),
        db.iter().map(|l| Operand::Local(*l)).collect(),
    );
    let z = if same_value_zero { Z::Zero } else { Z::Ieee };
    let r = lw.eq_values(&mut em, ty, &va, &vb, z, Ptrs::Call, at)?;
    em.emit(Stmt::Return(vec![r]));
    let mut f = em.finish();
    f.status = false;
    let id = lw.out.add_func(f);
    lw.finish().map(|p| (p, id))
}

impl Lowerer<'_> {
    /// A map's or set's step: the lengths agree, and each entry of the first has its key in the
    /// second (SameValueZero, in any order), with an equal value. The values are compared by the
    /// walk, so they go on the pending stack like any block's contents.
    fn eq_map_step(&mut self, em: &mut Emit, pty: TypeId, z: Z, at: SrcSpan) -> R<()> {
        let info = self.map_info(pty, at)?;
        let find = self.map_fn(pty, super::map_fn::MapFn::Find, at)?;
        let (p, q) = (Operand::Local(LocalId(0)), Operand::Local(LocalId(1)));
        let len = |em: &mut Emit, x: Operand| {
            em.tmp(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: x,
                    offset: 4,
                },
            )
        };
        let (lp, lq) = (len(em, p), len(em, q));
        let differ = bin(em, BinKind::Ne, I32, lp, lq);
        em.open();
        em.emit(Stmt::Return(vec![c32(0)]));
        let then = em.close();
        em.emit(Stmt::If {
            cond: differ,
            then,
            els: None,
        });
        let i = em.local(I32);
        let (brk, top) = (em.label(), em.label());
        em.open();
        em.open();
        let done = bin(em, BinKind::GeU, I32, Operand::Local(i), lp);
        em.emit(Stmt::BrIf { cond: done, label: brk });
        let ent_a = em.locals_of(&info.entry.flat);
        let addr_a = super::map_fn::entry_addr(em, p, Operand::Local(i), info.stride);
        super::shape::load(em, &info.entry.shape, &ent_a, addr_a, info.items_at);
        let ops_a: Vec<Operand> = ent_a.iter().map(|l| Operand::Local(*l)).collect();
        let mut args = vec![q];
        args.extend_from_slice(&ops_a[..info.nk]);
        let pos = em.local(I32);
        em.emit(Stmt::Call {
            dsts: vec![pos],
            callee: Callee::Func(find),
            args,
        });
        let missing = bin(em, BinKind::LtS, I32, Operand::Local(pos), c32(0));
        em.open();
        em.emit(Stmt::Return(vec![c32(0)]));
        let then = em.close();
        em.emit(Stmt::If {
            cond: missing,
            then,
            els: None,
        });
        if let (Some(vs), Some(vty)) = (info.val_shape.clone(), info.val) {
            let ent_b = em.locals_of(&info.entry.flat);
            let addr_b = super::map_fn::entry_addr(em, q, Operand::Local(pos), info.stride);
            super::shape::load(em, &info.entry.shape, &ent_b, addr_b, info.items_at);
            let ops_b: Vec<Operand> = ent_b.iter().map(|l| Operand::Local(*l)).collect();
            let r = self.eq_walk(em, vty, &vs, &info.entry.flat, &ops_a, &ops_b, z, Ptrs::Push, at)?;
            let bad = em.tmp(I32, Op::Un(UnKind::Eqz, I32, r));
            em.open();
            em.emit(Stmt::Return(vec![c32(0)]));
            let then = em.close();
            em.emit(Stmt::If {
                cond: bad,
                then,
                els: None,
            });
        }
        em.set(i, Op::Bin(BinKind::Add, I32, Operand::Local(i), c32(1)));
        em.emit(Stmt::Br(top));
        let body = em.close();
        em.emit(Stmt::Loop { label: top, body });
        let outer = em.close();
        em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
        em.emit(Stmt::Return(vec![c32(1)]));
        Ok(())
    }
}
