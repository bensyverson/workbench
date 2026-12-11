//! The forms over maps and sets: literals, `get`, `contains`, `keys`, `values`, `Set(<xs>)`, a place
//! step through an entry (`m[k]`, adding the key when a store or a change walks through a missing
//! one), `KeyMissing`, `insert` and `remove`. The functions they call are `map_fn.rs`'s; cells are
//! bench-rt's: a key a walk adds is one cell each, charged once the walk is done (inside an open
//! hold they add to the held count), `keys` and `values` charge their length before they build,
//! `Set(<xs>)` the distinct members it made, and `insert` one for a new member.

use super::R;
use super::equal::c32;
use super::fx::{Fx, Vals};
use super::map_fn::{MapFn, MapInfo, entry_addr};
use super::own::Ev;
use super::place::{Medium, Target};
use super::shape::{load, slots_of};
use crate::lir::{BinKind, Callee, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ChangeOp, ExprId, Place, SrcSpan, Ty, TypeId};
use bench_rt::TrapKind;
use std::rc::Rc;

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    fn map_call(
        &mut self,
        ty: TypeId,
        which: MapFn,
        args: Vec<Operand>,
        results: usize,
        span: SrcSpan,
    ) -> R<Vec<Operand>> {
        let f = self.lw.map_fn(ty, which, span)?;
        let dsts: Vec<_> = (0..results).map(|_| self.em.local(I32)).collect();
        self.em.emit(Stmt::Call {
            dsts: dsts.clone(),
            callee: Callee::Func(f),
            args,
        });
        Ok(dsts.into_iter().map(Operand::Local).collect())
    }

    /// The position of `key` in `m`, or -1.
    pub fn map_find(&mut self, ty: TypeId, m: Operand, key: &[Operand], span: SrcSpan) -> R<Operand> {
        let mut args = vec![m];
        args.extend_from_slice(key);
        Ok(self.map_call(ty, MapFn::Find, args, 1, span)?[0])
    }

    /// `(m, position, added)`: the entry of `key` in the unique map `m`, added when it is missing.
    pub fn map_slot(
        &mut self,
        ty: TypeId,
        m: Operand,
        key: &[Operand],
        span: SrcSpan,
    ) -> R<(Operand, Operand, Operand)> {
        let mut args = vec![m];
        args.extend_from_slice(key);
        let r = self.map_call(ty, MapFn::Slot, args, 3, span)?;
        Ok((r[0], r[1], r[2]))
    }

    /// The `capacity` trap when `key` is not in the map `m` and adding it would take `m` past its
    /// `max`; before [`Fx::map_slot`], so a map never holds more.
    pub fn refuse_past_max(&mut self, info: &MapInfo, m: Operand, key: &[Operand], span: SrcSpan) -> R<()> {
        let Some(max) = info.max else {
            return Ok(());
        };
        let count = self.load_u32(m, 4);
        let full = self.bin32(BinKind::GeU, count, c32(max as i32));
        self.em.open();
        let pos = self.map_find(info.ty, m, key, span)?;
        let missing = self.bin32(BinKind::LtS, pos, c32(0));
        self.trap_if(missing, TrapKind::Capacity, span);
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: full,
            then,
            els: None,
        });
        Ok(())
    }

    /// The map's entry `pos` as a place: its value, in memory.
    pub fn entry_target(&mut self, info: &Rc<MapInfo>, m: Operand, pos: Operand) -> Option<Target> {
        let addr = entry_addr(&mut self.em, m, pos, info.stride);
        Some(Target {
            medium: Medium::Mem {
                addr,
                base: info.items_at,
            },
            shape: info.val_shape.clone()?,
            layout: info.entry.clone(),
            param_ref: None,
        })
    }

    /// One cell per key a walk added, one at a time as bench-eval charges them.
    pub fn charge_each(&mut self, n: Operand, span: SrcSpan) {
        let site = self.site(&[TrapKind::Cells], span);
        self.counted_loop(n, &mut |fx, _| {
            fx.em.emit(Stmt::Charge { n: c32(1), site });
        });
    }

    /// A new map block of room for `n` entries, empty, count 1.
    fn new_map(&mut self, info: &MapInfo, n: Operand) -> Operand {
        let bytes = if info.stride == 1 {
            n
        } else {
            self.bin32(BinKind::Mul, n, c32(info.stride as i32))
        };
        let size = self.bin32(BinKind::Add, bytes, c32(info.items_at as i32));
        let m = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: m, size });
        let m = Operand::Local(m);
        self.store_u32(m, 4, c32(0));
        self.store_u32(m, 8, n);
        self.store_u32(m, 12, c32(0));
        m
    }

    /// A map or set literal: the entries in order, a repeated key keeping its first place and
    /// taking the last value.
    pub fn make_map(&mut self, es: &[(ExprId, Option<ExprId>)], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let info = self.lw.map_info(ty, span)?;
        let all: Vec<ExprId> = es.iter().flat_map(|(k, v)| std::iter::once(*k).chain(*v)).collect();
        let evs = self.evs(&all)?;
        let mut owned: Vec<Vals> = Vec::new();
        for (ev, e) in evs.into_iter().zip(&all) {
            let ety = self.ty_of(*e);
            owned.push(self.own(ev, ety, span)?);
        }
        let first = self.new_map(&info, c32(es.len() as i32));
        let m = self.em.local(I32);
        self.em.set(m, Op::Move(first));
        let key_lay = self.lay_of(info.key, span)?;
        let mut parts = owned.into_iter();
        for (_, v) in es {
            let key = parts.next().unwrap_or_default();
            let (m2, pos, _) = self.map_slot(ty, Operand::Local(m), &key, span)?;
            self.em.set(m, Op::Move(m2));
            if v.is_some() {
                let val = parts.next().unwrap_or_default();
                if let Some(t) = self.entry_target(&info, Operand::Local(m), pos) {
                    self.target_write(&t, &val, span);
                }
            }
            // The map took its own count of the key when it added it.
            self.drop_vals(&key_lay.shape, &key, span);
        }
        Ok(Ev::owned(vec![Operand::Local(m)]))
    }

    /// `m[k]` of a map: the value when the key is there (borrowed from the map, or counted when the
    /// map was a temporary). Typed `V?`, it is an optional; typed `V` (a key the Program declares,
    /// `[name.read]`), it is the value itself, with no found flag.
    pub fn map_get(&mut self, args: &[ExprId], tys: &[TypeId], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let info = self.lw.map_info(tys[0], span)?;
        let m = evs[0].vals[0];
        let pos = self.map_find(tys[0], m, &evs[1].vals, span)?;
        let found = self.bin32(BinKind::GeS, pos, c32(0));
        let lay = self.lay_of(ty, span)?;
        let res = self.em.locals_of(&lay.flat);
        for (r, t) in res.iter().zip(&lay.flat) {
            self.em.set(*r, Op::Move(super::shape::zero(*t)));
        }
        // The checker holds a declared key present, so a missing one (never) reads as zeros.
        let flag = usize::from(info.val != Some(ty));
        if flag == 1 {
            self.em.set(res[0], Op::Move(found));
        }
        let Some(vs) = info.val_shape.clone() else {
            return self.err("get of a set", span);
        };
        self.em.open();
        let addr = entry_addr(&mut self.em, m, pos, info.stride);
        let ent = self.em.locals_of(&info.entry.flat);
        load(&mut self.em, &vs, &ent, addr, info.items_at);
        let ops: Vals = ent.iter().map(|l| Operand::Local(*l)).collect();
        let val: Vals = slots_of(&vs).into_iter().map(|s| ops[s as usize]).collect();
        if evs[0].owned {
            self.dup_vals(&vs, &ops, span);
        }
        if res.len() != flag + val.len() {
            return self.err("a map read whose type is neither the value nor its optional", span);
        }
        for (r, v) in res.iter().skip(flag).zip(&val) {
            self.em.set(*r, Op::Move(*v));
        }
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: found,
            then,
            els: None,
        });
        self.release(&evs[0], tys[0], span)?;
        self.release(&evs[1], tys[1], span)?;
        let out: Vals = res.into_iter().map(Operand::Local).collect();
        Ok(Ev {
            vals: out,
            owned: evs[0].owned,
        })
    }

    /// `contains(key)` of a map or a set.
    pub fn map_contains(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let pos = self.map_find(tys[0], evs[0].vals[0], &evs[1].vals, span)?;
        let r = self.bin32(BinKind::GeS, pos, c32(0));
        self.release(&evs[0], tys[0], span)?;
        self.release(&evs[1], tys[1], span)?;
        Ok(Ev::borrowed(vec![r]))
    }

    /// `keys`, `values` of a map and `items` of a set: a new list, charged by its length first.
    pub fn map_to_list(&mut self, name: &str, arg: ExprId, list: TypeId, span: SrcSpan) -> R<Ev> {
        let mt = self.ty_of(arg);
        let info = self.lw.map_info(mt, span)?;
        let ev = self.ev(arg)?;
        let m = ev.vals[0];
        let len = self.load_u32(m, 4);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n: len, site });
        let want_keys = name != "values";
        let part = match (want_keys, &info.val_shape) {
            (false, Some(vs)) => vs.clone(),
            _ => info.key_shape.clone(),
        };
        let linfo = self.list_info(list, span)?;
        let first = self.bin32(BinKind::Mul, len, c32(linfo.stride as i32));
        let size = self.bin32(BinKind::Add, first, c32(linfo.items_at as i32));
        let p = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: p, size });
        let p = Operand::Local(p);
        self.store_u32(p, 4, len);
        self.store_u32(p, 8, len);
        let (stride, items_at) = (info.stride, info.items_at);
        let (lstride, litems_at, item_shape) = (linfo.stride, linfo.items_at, linfo.item.shape.clone());
        self.counted_loop(len, &mut |fx, i| {
            let src = entry_addr(&mut fx.em, m, i, stride);
            let ent = fx.em.locals_of(&info.entry.flat);
            load(&mut fx.em, &part, &ent, src, items_at);
            let ops: Vals = ent.iter().map(|l| Operand::Local(*l)).collect();
            let vals: Vals = slots_of(&part).into_iter().map(|s| ops[s as usize]).collect();
            fx.dup_vals(&part, &ops, span);
            let dst = fx.item_addr(p, i, lstride);
            super::shape::store(&mut fx.em, &item_shape, &vals, dst, litems_at);
        });
        self.release(&ev, mt, span)?;
        Ok(Ev::owned(vec![p]))
    }

    /// `Set(<list>)`: the distinct members in order, then one cell for each.
    pub fn set_of_list(&mut self, arg: ExprId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let lt = self.ty_of(arg);
        let info = self.lw.map_info(ty, span)?;
        let linfo = self.list_info(lt, span)?;
        let ev = self.ev(arg)?;
        let list = ev.vals[0];
        let n = self.load_u32(list, 4);
        let first = self.new_map(&info, n);
        let m = self.em.local(I32);
        self.em.set(m, Op::Move(first));
        let (lstride, litems_at, item_shape, item_flat) = (
            linfo.stride,
            linfo.items_at,
            linfo.item.shape.clone(),
            linfo.item.flat.clone(),
        );
        let mut failed = None;
        self.counted_loop(n, &mut |fx, i| {
            let src = fx.item_addr(list, i, lstride);
            let dst = fx.em.locals_of(&item_flat);
            load(&mut fx.em, &item_shape, &dst, src, litems_at);
            let key: Vals = dst.iter().map(|l| Operand::Local(*l)).collect();
            match fx.map_slot(ty, Operand::Local(m), &key, span) {
                Ok((m2, _, _)) => fx.em.set(m, Op::Move(m2)),
                Err(e) => failed = Some(e),
            }
        });
        if let Some(e) = failed {
            return Err(e);
        }
        let distinct = self.load_u32(Operand::Local(m), 4);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n: distinct, site });
        self.release(&ev, lt, span)?;
        Ok(Ev::owned(vec![Operand::Local(m)]))
    }

    /// `KeyMissing`: true when the map the place names has no `key`, or the place cannot be walked
    /// (an index out of range, an entry on the way missing): it never traps.
    pub fn key_missing(&mut self, place: &Place, key: bench_ir::LocalId, span: SrcSpan) -> R<Ev> {
        let miss = self.em.local(I32);
        self.em.set(miss, Op::Move(c32(1)));
        let keep = self.known_test(place, key);
        if let Some(k) = keep {
            self.em.set(k, Op::Move(c32(-1)));
        }
        let out = self.em.label();
        self.em.open();
        let saved = self.bail.replace(out);
        let walked = self.walk(place, span, false);
        self.bail = saved;
        let t = walked?;
        let ptr = self.target_ptr(&t)?;
        let crate::layout::Shape::Pointer { ty: mt, .. } = t.shape.clone() else {
            return self.err("key test of a non-map", span);
        };
        let kv: Vals = self.local_slots(key, span)?.into_iter().map(Operand::Local).collect();
        let pos = self.map_find(mt, ptr, &kv, span)?;
        if let Some(k) = keep {
            self.em.set(k, Op::Move(pos));
        }
        let r = self.bin32(BinKind::LtS, pos, c32(0));
        self.em.set(miss, Op::Move(r));
        let body = self.em.close();
        self.em.emit(Stmt::Block { label: out, body });
        Ok(Ev::borrowed(vec![Operand::Local(miss)]))
    }

    /// `insert` on a set and `remove` on a set or map, through a place whose containers are made
    /// unique first. Anything else (a list's) is not compiled.
    pub fn keyed_change(&mut self, op: ChangeOp, place: &Place, args: &[ExprId], span: SrcSpan) -> R<()> {
        let evs = self.evs(args)?;
        let t = self.walk(place, span, true)?;
        let crate::layout::Shape::Pointer { ty: mt, .. } = t.shape.clone() else {
            return self.err(format!("change {}", op.name()), span);
        };
        if !matches!(self.lw.ir.types.get(mt), Some(Ty::Map { .. } | Ty::Set { .. })) || evs.len() != 1 {
            return self.err(format!("change {}", op.name()), span);
        }
        let info = self.lw.map_info(mt, span)?;
        let ptr = self.target_ptr(&t)?;
        let q = self.unique(ptr, info.heap);
        let key = evs[0].vals.clone();
        match op {
            ChangeOp::Insert => {
                let (m2, _, added) = self.map_slot(mt, q, &key, span)?;
                self.target_set_ptr(&t, m2);
                let site = self.site(&[TrapKind::Cells], span);
                self.em.open();
                self.em.emit(Stmt::Charge { n: c32(1), site });
                let then = self.em.close();
                self.em.emit(Stmt::If {
                    cond: added,
                    then,
                    els: None,
                });
            }
            _ => {
                let mut a = vec![q];
                a.extend_from_slice(&key);
                let m2 = self.map_call(mt, MapFn::Remove, a, 1, span)?[0];
                self.target_set_ptr(&t, m2);
            }
        }
        let kty = self.ty_of(args[0]);
        self.release(&evs[0], kty, span)?;
        Ok(())
    }
}
