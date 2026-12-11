//! Places: a local and a path into it. A walk to *read* follows the path and borrows what it
//! finds. A walk to *change* makes every counted block on the path unique first (copy-on-write: a
//! block held once is changed where it is, a shared one is copied, once) and writes the unique
//! pointer back where it was found, so the change is private to this place.

use super::fx::{Fx, Vals};
use super::shape::{load, slots_of, store, zero};
use super::{NotCompiled, R};
use crate::layout::{Layout, Shape};
use crate::lir::{BinKind, Const, LocalId, Mem, Op, Operand, ScalarTy, Stmt};
use bench_ir::{Place, SrcSpan, Step};
use bench_rt::TrapKind;
use std::rc::Rc;

const I32: ScalarTy = ScalarTy::I32;

/// The type one place step leads to from `ty`.
fn step_ty(types: &bench_ir::TypeTable, ty: bench_ir::TypeId, s: &Step) -> Option<bench_ir::TypeId> {
    use bench_ir::Ty;
    match (types.get(ty)?, s) {
        (Ty::Record { fields, .. }, Step::Field(i)) => fields.get(*i as usize).map(|f| f.ty),
        (Ty::Tuple(items), Step::Item(i)) => items.get(*i as usize).copied(),
        (Ty::Opt(inner), Step::Unwrap) => Some(*inner),
        (Ty::List { elem, .. }, Step::Index(_)) => Some(*elem),
        _ => None,
    }
}

/// Where a value sits: in the flat locals of a root, or in memory at `addr` (an item's start;
/// `base` is where the shapes' offsets begin).
pub(super) enum Medium {
    Slots(Vec<LocalId>),
    Mem { addr: Operand, base: u32 },
}

/// A (sub)value of a place: its medium, its shape (slots and offsets absolute in the medium's
/// root value) and the root's layout.
pub(super) struct Target {
    pub medium: Medium,
    pub shape: Shape,
    pub layout: Rc<Layout>,
    /// For the `value` of a `Param` record: the record's reference slot (in the same medium). A
    /// read goes through the param it names; a write makes the record plain (`param.rs`).
    pub param_ref: Option<(Shape, Mem)>,
}

/// What a place holds when a value is stored into it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Old {
    /// A value of its own, whose counts the store drops.
    Value,
    /// Zeros: [`Fx::target_take`] moved the value out (an `inout` argument's place until the call
    /// writes it back; nothing else names the place meanwhile, A051), so there is nothing to drop.
    MovedOut,
}

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Fx<'_, '_> {
    /// The operand of the pointer stored in a `Shape::Pointer` target.
    pub fn target_ptr(&mut self, t: &Target) -> R<Operand> {
        let Shape::Pointer { slot, offset, .. } = &t.shape else {
            return self.err("index of a non-list", super::none_span());
        };
        Ok(match &t.medium {
            Medium::Slots(ids) => Operand::Local(ids[*slot as usize]),
            Medium::Mem { addr, base } => self.em.tmp(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: *addr,
                    offset: base + offset,
                },
            ),
        })
    }

    pub fn target_set_ptr(&mut self, t: &Target, p: Operand) {
        let Shape::Pointer { slot, offset, .. } = &t.shape else {
            return;
        };
        match &t.medium {
            Medium::Slots(ids) => self.em.set(ids[*slot as usize], Op::Move(p)),
            Medium::Mem { addr, base } => self.em.emit(Stmt::Store {
                mem: Mem::I32,
                addr: *addr,
                offset: base + offset,
                value: p,
            }),
        }
    }

    /// Follows `p`. With `change`, each list on the path is made unique first.
    pub fn walk(&mut self, p: &Place, at: SrcSpan, change: bool) -> R<Target> {
        let span = p.span.unwrap_or(at);
        let root = self.local_slots(p.local, span)?;
        let ty = self
            .f
            .local(p.local)
            .map(|l| l.ty)
            .ok_or_else(|| NotCompiled::new("bad local", span))?;
        let layout = self.lay_of(ty, span)?;
        let mut t = Target {
            medium: Medium::Slots(root),
            shape: layout.shape.clone(),
            layout,
            param_ref: None,
        };
        let mut added: Option<LocalId> = None;
        let mut started = false;
        // The IR type at the walk's position, to know a step into a `Param` record.
        let mut cur = Some(ty);
        for (at_step, s) in p.path.iter().enumerate() {
            // A step into a boxed value goes through its box: unique when changing.
            if matches!(s, Step::Field(_) | Step::Item(_) | Step::Comp(_))
                && let Shape::Pointer { ty: bty, .. } = &t.shape
                && self.is_boxed_ty(*bty)
            {
                let bty = *bty;
                let heap = self.heap_of(bty, span)?;
                let mut ptr = self.target_ptr(&t)?;
                if change {
                    let q = self.em.local(I32);
                    self.em.emit(Stmt::Unique {
                        dst: q,
                        value: ptr,
                        heap,
                    });
                    self.target_set_ptr(&t, Operand::Local(q));
                    ptr = Operand::Local(q);
                }
                let cl = self.lw.box_layout(bty, span)?;
                t = Target {
                    medium: Medium::Mem {
                        addr: ptr,
                        base: super::boxed::contents_at(&cl),
                    },
                    shape: cl.shape.clone(),
                    layout: cl,
                    param_ref: None,
                };
            }
            let types = &self.lw.ir.types;
            let into_param = matches!(s, Step::Field(_)) && cur.is_some_and(|c| types.is_param_record(c));
            cur = cur.and_then(|c| step_ty(types, c, s));
            match s {
                Step::Field(i) | Step::Item(i) | Step::Comp(i) => {
                    let Shape::Fields(mut parts) = std::mem::replace(&mut t.shape, Shape::Fields(Vec::new())) else {
                        return self.err("bad place step", span);
                    };
                    if (*i as usize) >= parts.len() {
                        return self.err("bad place step", span);
                    }
                    if into_param {
                        let (Some(Shape::Scalar { mem, .. }), Some(r)) = (parts.first(), parts.last()) else {
                            return self.err("bad place step", span);
                        };
                        t.param_ref = Some((r.clone(), *mem));
                    }
                    t.shape = parts.swap_remove(*i as usize);
                }
                Step::Unwrap => {
                    let Shape::Opt { slot, offset, inner } = std::mem::replace(&mut t.shape, Shape::Fields(Vec::new()))
                    else {
                        return self.err("bad place step", span);
                    };
                    if let Some(label) = self.bail {
                        let flag = match &t.medium {
                            Medium::Slots(ids) => Operand::Local(ids[slot as usize]),
                            Medium::Mem { addr, base } => self.em.tmp(
                                I32,
                                Op::Load {
                                    mem: Mem::I8U,
                                    addr: *addr,
                                    offset: base + offset,
                                },
                            ),
                        };
                        let none = self.em.tmp(I32, Op::Un(crate::lir::UnKind::Eqz, I32, flag));
                        self.em.emit(Stmt::BrIf { cond: none, label });
                    }
                    t.shape = *inner;
                }
                Step::Index(l) => {
                    let Shape::Pointer { ty: lt, .. } = &t.shape else {
                        return self.err("place index", span);
                    };
                    let info = self.list_info(*lt, span)?;
                    let ptr = self.target_ptr(&t)?;
                    let idx = self.local_slots(*l, span)?[0];
                    let len = self.em.tmp(
                        I32,
                        Op::Load {
                            mem: Mem::I32,
                            addr: ptr,
                            offset: 4,
                        },
                    );
                    let oob = self.em.tmp(I32, Op::Bin(BinKind::GeU, I32, Operand::Local(idx), len));
                    match self.bail {
                        Some(label) => self.em.emit(Stmt::BrIf { cond: oob, label }),
                        None => self.trap_if(oob, TrapKind::Index, span),
                    }
                    let ptr = if change {
                        let q = self.em.local(I32);
                        self.em.emit(Stmt::Unique {
                            dst: q,
                            value: ptr,
                            heap: info.heap,
                        });
                        self.target_set_ptr(&t, Operand::Local(q));
                        Operand::Local(q)
                    } else {
                        ptr
                    };
                    let addr = self.item_addr(ptr, Operand::Local(idx), info.stride);
                    t = Target {
                        medium: Medium::Mem {
                            addr,
                            base: info.items_at,
                        },
                        shape: info.item.shape.clone(),
                        layout: info.item,
                        param_ref: None,
                    };
                }
                Step::Entry(k) => {
                    let Shape::Pointer { ty: mt, .. } = &t.shape else {
                        return self.err("place entry", span);
                    };
                    let mt = *mt;
                    let info = self.lw.map_info(mt, span)?;
                    let key: Vals = self.local_slots(*k, span)?.into_iter().map(Operand::Local).collect();
                    let mut ptr = self.target_ptr(&t)?;
                    let known = self.known_pos(p, at_step);
                    let pos;
                    if let (true, Some(kp)) = (change, known) {
                        // The entry's position is known (`known.rs`): the map is made unique, and
                        // the key looked up and added only while the position is -1.
                        let q = self.unique(ptr, info.heap);
                        let (m, now) = (self.em.local(I32), self.em.local(I32));
                        self.em.set(m, Op::Move(q));
                        self.em.set(now, Op::Move(c32(0)));
                        let missing = self.em.tmp(I32, Op::Bin(BinKind::LtS, I32, Operand::Local(kp), c32(0)));
                        self.em.open();
                        self.refuse_past_max(&info, q, &key, span)?;
                        let (m2, p2, added_now) = self.map_slot(mt, q, &key, span)?;
                        self.em.set(m, Op::Move(m2));
                        self.em.set(kp, Op::Move(p2));
                        self.em.set(now, Op::Move(added_now));
                        let then = self.em.close();
                        self.em.emit(Stmt::If {
                            cond: missing,
                            then,
                            els: None,
                        });
                        self.target_set_ptr(&t, Operand::Local(m));
                        let total = *added.get_or_insert_with(|| self.em.local(I32));
                        if !started {
                            started = true;
                            self.em.set(total, Op::Move(c32(0)));
                        }
                        self.em.set(
                            total,
                            Op::Bin(BinKind::Add, I32, Operand::Local(total), Operand::Local(now)),
                        );
                        ptr = Operand::Local(m);
                        pos = Operand::Local(kp);
                    } else if let Some(kp) = known {
                        pos = Operand::Local(kp);
                        if let Some(label) = self.bail {
                            let missing = self.em.tmp(I32, Op::Bin(BinKind::LtS, I32, pos, c32(0)));
                            self.em.emit(Stmt::BrIf { cond: missing, label });
                        }
                    } else if change {
                        // The map is made unique; a missing key is added with a zero value, a
                        // cell each, charged once the whole walk is done.
                        let q = self.unique(ptr, info.heap);
                        self.refuse_past_max(&info, q, &key, span)?;
                        let (m2, p, now) = self.map_slot(mt, q, &key, span)?;
                        self.target_set_ptr(&t, m2);
                        let total = *added.get_or_insert_with(|| self.em.local(I32));
                        if !started {
                            started = true;
                            self.em.set(total, Op::Move(c32(0)));
                        }
                        self.em
                            .set(total, Op::Bin(BinKind::Add, I32, Operand::Local(total), now));
                        ptr = m2;
                        pos = p;
                    } else {
                        pos = self.map_find(mt, ptr, &key, span)?;
                        if let Some(label) = self.bail {
                            let missing = self.em.tmp(I32, Op::Bin(BinKind::LtS, I32, pos, c32(0)));
                            self.em.emit(Stmt::BrIf { cond: missing, label });
                        }
                    }
                    let Some(next) = self.entry_target(&info, ptr, pos) else {
                        return self.err("place entry of a set", span);
                    };
                    t = next;
                }
            }
        }
        if let Some(total) = added {
            self.charge_each(Operand::Local(total), span);
        }
        Ok(t)
    }

    /// `ptr + idx * stride`: the address of an item's start (less `items_at`).
    pub fn item_addr(&mut self, ptr: Operand, idx: Operand, stride: u32) -> Operand {
        let off = match stride {
            0 => return ptr,
            1 => idx,
            n => self.em.tmp(I32, Op::Bin(BinKind::Mul, I32, idx, c32(n as i32))),
        };
        self.em.tmp(I32, Op::Bin(BinKind::Add, I32, ptr, off))
    }

    /// The target's value, its slots in `slots_of` order; a `Param` record's `value` through the
    /// param its reference names.
    pub fn target_read(&mut self, t: &Target) -> Vals {
        let vals = self.target_read_raw(t, &t.shape);
        let Some((r, mem)) = &t.param_ref else {
            return vals;
        };
        let (Some(v), Some(r)) = (vals.first().copied(), self.target_read_raw(t, r).first().copied()) else {
            return vals;
        };
        vec![self.param_value(v, r, *mem)]
    }

    fn target_read_raw(&mut self, t: &Target, shape: &Shape) -> Vals {
        match &t.medium {
            Medium::Slots(ids) => slots_of(shape)
                .into_iter()
                .map(|i| Operand::Local(ids[i as usize]))
                .collect(),
            Medium::Mem { addr, base } => {
                let dst = self.em.locals_of(&t.layout.flat);
                load(&mut self.em, shape, &dst, *addr, *base);
                slots_of(shape)
                    .into_iter()
                    .map(|i| Operand::Local(dst[i as usize]))
                    .collect()
            }
        }
    }

    /// `vals` (in `slots_of` order) spread to a root's flat slots, zero elsewhere.
    fn spread(&self, t: &Target, vals: &[Operand]) -> Vals {
        let mut out: Vals = t.layout.flat.iter().map(|ty| zero(*ty)).collect();
        for (s, v) in slots_of(&t.shape).into_iter().zip(vals) {
            out[s as usize] = *v;
        }
        out
    }

    /// Replaces the target's value by the owned `vals`, dropping the old one's counts. A write to a
    /// `Param` record's `value` makes the record plain: the change is this value's, not the param's.
    pub fn target_write(&mut self, t: &Target, vals: &[Operand], at: SrcSpan) {
        self.target_store(t, vals, Old::Value, at);
    }

    /// [`Fx::target_write`] into a place that holds `holds`.
    fn target_store(&mut self, t: &Target, vals: &[Operand], holds: Old, at: SrcSpan) {
        let drop_old = holds == Old::Value && t.shape.has_pointers();
        if let Some((Shape::Scalar { slot, offset, mem }, _)) = &t.param_ref {
            match &t.medium {
                Medium::Slots(ids) => self.em.set(ids[*slot as usize], Op::Move(c32(0))),
                Medium::Mem { addr, base } => self.em.emit(Stmt::Store {
                    mem: *mem,
                    addr: *addr,
                    offset: base + offset,
                    value: c32(0),
                }),
            }
        }
        match &t.medium {
            Medium::Slots(ids) => {
                let pos = slots_of(&t.shape);
                if drop_old {
                    let old: Vals = ids.iter().map(|l| Operand::Local(*l)).collect();
                    // The old value is kept in temporaries: the new one may be built from it.
                    let old = self.snapshot(&old);
                    let dsts: Vec<LocalId> = pos.iter().map(|i| ids[*i as usize]).collect();
                    self.assign(&dsts, vals);
                    self.drop_vals(&t.shape, &old, at);
                } else {
                    let dsts: Vec<LocalId> = pos.iter().map(|i| ids[*i as usize]).collect();
                    self.assign(&dsts, vals);
                }
            }
            Medium::Mem { addr, base } => {
                let src = self.spread(t, vals);
                if drop_old {
                    let old = self.em.locals_of(&t.layout.flat);
                    load(&mut self.em, &t.shape, &old, *addr, *base);
                    store(&mut self.em, &t.shape, &src, *addr, *base);
                    let old_ops: Vals = old.iter().map(|l| Operand::Local(*l)).collect();
                    self.drop_vals(&t.shape, &old_ops, at);
                } else {
                    store(&mut self.em, &t.shape, &src, *addr, *base);
                }
            }
        }
    }

    /// Reads the target and leaves zeros in it, so the value moves out (an `inout` argument).
    pub fn target_take(&mut self, t: &Target) -> Vals {
        let vals = self.target_read(t);
        let vals = self.snapshot(&vals);
        let zeros: Vals = vals
            .iter()
            .map(|v| match v {
                Operand::Local(l) => zero(self.em.locals[l.0 as usize]),
                Operand::Const(k) => zero(k.ty()),
            })
            .collect();
        match &t.medium {
            Medium::Slots(ids) => {
                let dsts: Vec<LocalId> = slots_of(&t.shape).iter().map(|i| ids[*i as usize]).collect();
                self.assign(&dsts, &zeros);
            }
            Medium::Mem { addr, base } => {
                let src = self.spread(t, &zeros);
                store(&mut self.em, &t.shape, &src, *addr, *base);
            }
        }
        vals
    }

    pub fn read_place(&mut self, p: &Place, at: SrcSpan) -> R<Vals> {
        let t = self.walk(p, at, false)?;
        Ok(self.target_read(&t))
    }

    /// Stores the owned `vals` into the place, dropping what it held.
    pub fn write_place(&mut self, p: &Place, vals: &[Operand], at: SrcSpan) -> R<()> {
        let t = self.walk(p, at, true)?;
        self.target_write(&t, vals, p.span.unwrap_or(at));
        Ok(())
    }

    /// Stores an `inout` argument's value back into the place [`Fx::take_place`] moved it out of.
    pub fn write_back_place(&mut self, p: &Place, vals: &[Operand], at: SrcSpan) -> R<()> {
        let t = self.walk(p, at, true)?;
        self.target_store(&t, vals, Old::MovedOut, p.span.unwrap_or(at));
        Ok(())
    }

    /// Moves the value out of the place for an `inout` argument.
    pub fn take_place(&mut self, p: &Place, at: SrcSpan) -> R<Vals> {
        let t = self.walk(p, at, true)?;
        Ok(self.target_take(&t))
    }
}
