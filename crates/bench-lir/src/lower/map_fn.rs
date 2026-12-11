//! Maps and sets as counted blocks: `[count][len][cap][index]`, then `cap` entries in insertion
//! order, each laid out as the tuple `(key, value)` (a set's as the key alone). What a program does
//! to them is generated per type, as `rt_kids_<h>` is, and called:
//!
//! - `map_find(m, key...) -> position or -1`: a scan while the map is small, else a lookup in its
//!   **index**; the first lookup of a map past [`INDEX_THRESHOLD`] entries builds the index (but
//!   never in an immortal constant map, whose block is shared by every run).
//! - `map_slot(m, key...) -> (m, position, added)`: the entry of a key, added (the key, with a zero
//!   value) when missing, by one lookup: the key is hashed once and a new entry goes in the empty
//!   index slot that lookup ended at. `m` must be unique; a copy-on-write copy has no index.
//! - `map_remove(m, key...) -> m`: drops the entry and moves the later ones down.
//!
//! **The index** is a raw block `[slots]` then `slots` pairs `[hash][position + 1]` (0 for an empty
//! slot), open addressing with linear probing, kept at most half full: the map owns it, it is built
//! lazily (hashing every key), and an insert that would fill it half first grows it to twice the
//! slots by `rt_index_grow`, which puts each entry again by the hash its slot holds.
//! A removal drops it (the entries moved), a copy never has one. Keys compare as SameValueZero and
//! hash by `hash.rs`, so equal keys land in one chain. Entries never move for the index's sake, so
//! insertion order is what a program, the codec and the binary form see.
//!
//! Nothing here counts a cell or traps: the caller charges.

use super::emit::Emit;
use super::equal::{Ptrs, Z, c32};
use super::list::GROW;
use super::own::each_pointer;
use super::shape::{load, store, zeros};
use super::{Lowerer, NotCompiled, R};
use crate::layout::{Layout, MAP_HEADER, MAP_INDEX_AT, Shape, align_up, entry_layout};
use crate::lir::{BinKind, Callee, FuncBuilder, FuncId, HeapId, LocalId, Mem, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{SrcSpan, Ty, TypeId};
use std::rc::Rc;

const I32: ScalarTy = ScalarTy::I32;

/// Stand-ins for the prelude's `rt_alloc_raw` and `rt_free_raw`, patched when the prelude is added.
pub(super) const RAW_ALLOC: FuncId = FuncId(u32::MAX - 2);
pub(super) const RAW_FREE: FuncId = FuncId(u32::MAX - 3);

/// The entries a map is scanned for a key, without an index.
pub(super) const INDEX_THRESHOLD: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum MapFn {
    Find,
    Slot,
    Remove,
    Index,
}

/// What the lowering needs to know about one map or set type.
pub(super) struct MapInfo {
    pub ty: TypeId,
    pub key: TypeId,
    /// `None` for a set.
    pub val: Option<TypeId>,
    /// The most entries a map may hold.
    pub max: Option<u32>,
    /// The entry: a map's `(key, value)` tuple, a set's key. Its flat slots are the key's, then the
    /// value's.
    pub entry: Rc<Layout>,
    pub key_shape: Shape,
    pub val_shape: Option<Shape>,
    /// The key's flat slots (the first of the entry's).
    pub nk: usize,
    pub items_at: u32,
    pub stride: u32,
    pub heap: HeapId,
}

fn ld(em: &mut Emit, addr: Operand, off: u32) -> Operand {
    em.tmp(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr,
            offset: off,
        },
    )
}

fn st(em: &mut Emit, addr: Operand, off: u32, value: Operand) {
    em.emit(Stmt::Store {
        mem: Mem::I32,
        addr,
        offset: off,
        value,
    });
}

fn bin(em: &mut Emit, k: BinKind, a: Operand, b: Operand) -> Operand {
    em.tmp(I32, Op::Bin(k, I32, a, b))
}

fn local(i: usize) -> Operand {
    Operand::Local(LocalId(i as u32))
}

/// `base + position * stride`: an entry's address less `items_at`.
pub(super) fn entry_addr(em: &mut Emit, base: Operand, pos: Operand, stride: u32) -> Operand {
    match stride {
        0 => base,
        1 => bin(em, BinKind::Add, base, pos),
        n => {
            let off = bin(em, BinKind::Mul, pos, c32(n as i32));
            bin(em, BinKind::Add, base, off)
        }
    }
}

/// Runs `body` as the `then` of an `if cond`.
fn when(em: &mut Emit, cond: Operand, body: impl FnOnce(&mut Emit)) {
    em.open();
    body(em);
    let then = em.close();
    em.emit(Stmt::If { cond, then, els: None });
}

/// What a lookup that missed leaves: the index (0 while the map is scanned) and, with one, the
/// key's hash and the empty slot the probe ended at.
struct Probe {
    idx: LocalId,
    h: LocalId,
    sl: LocalId,
}

impl Lowerer<'_> {
    pub(super) fn map_info(&mut self, ty: TypeId, at: SrcSpan) -> R<Rc<MapInfo>> {
        if let Some(i) = self.maps.get(&ty) {
            return Ok(i.clone());
        }
        let (key, val, max) = match self.ir.types.get(ty) {
            Some(Ty::Map { key, val, max }) => (*key, Some(*val), *max),
            Some(Ty::Set { elem }) => (*elem, None, None),
            _ => return Err(NotCompiled::new("map of a non-map", at)),
        };
        let entry =
            entry_layout(&self.ir.types, key, val).map_err(|e| NotCompiled::new(format!("type ({e:?})"), at))?;
        let nk = self.lay(key, at)?.flat.len();
        let (key_shape, val_shape) = match (&entry.shape, val) {
            (Shape::Fields(parts), Some(_)) if parts.len() == 2 => (parts[0].clone(), Some(parts[1].clone())),
            (s, _) => (s.clone(), None),
        };
        let heap = self.heap_id(ty, at)?;
        let info = Rc::new(MapInfo {
            ty,
            key,
            val,
            max,
            items_at: align_up(MAP_HEADER, entry.align),
            stride: entry.size,
            entry: Rc::new(entry),
            key_shape,
            val_shape,
            nk,
            heap,
        });
        self.maps.insert(ty, info.clone());
        Ok(info)
    }

    /// The generated function `which` of a map type, made on first use.
    pub(super) fn map_fn(&mut self, ty: TypeId, which: MapFn, at: SrcSpan) -> R<FuncId> {
        if let Some(f) = self.map_fns.get(&(ty, which)) {
            return Ok(*f);
        }
        let info = self.map_info(ty, at)?;
        let key_flat = self.lay(info.key, at)?.flat.clone();
        let mut params = vec![I32];
        let (name, results) = match which {
            MapFn::Find => {
                params.extend(&key_flat);
                ("map_find", 1)
            }
            MapFn::Slot => {
                params.extend(&key_flat);
                ("map_slot", 3)
            }
            MapFn::Remove => {
                params.extend(&key_flat);
                ("map_remove", 1)
            }
            MapFn::Index => ("map_index", 1),
        };
        let id = self
            .out
            .add_func(FuncBuilder::new(name, &params, &vec![I32; results], false).finish());
        // Registered before the body, so a key type that holds a map of its own type finds it.
        self.map_fns.insert((ty, which), id);
        let mut em = Emit::new(&format!("{name}_{}", info.heap.0), &params, &vec![I32; results]);
        match which {
            MapFn::Find => self.build_find(&mut em, &info, at)?,
            MapFn::Slot => self.build_slot(&mut em, &info, at)?,
            MapFn::Remove => self.build_remove(&mut em, &info, at)?,
            MapFn::Index => self.build_index(&mut em, &info, at)?,
        }
        let mut f = em.finish();
        f.status = false;
        self.out.funcs[id.0 as usize] = f;
        Ok(id)
    }

    /// The key of the entry at `pos`, loaded: its flat slots.
    fn key_at(&mut self, em: &mut Emit, info: &MapInfo, m: Operand, pos: Operand) -> Vec<Operand> {
        let addr = entry_addr(em, m, pos, info.stride);
        let dst = em.locals_of(&info.entry.flat);
        load(em, &info.key_shape, &dst, addr, info.items_at);
        dst.iter().take(info.nk).map(|l| Operand::Local(*l)).collect()
    }

    /// `rt_index_put(idx, hash, position + 1)`: the first empty slot of the key's chain.
    fn index_put_func(&mut self) -> FuncId {
        if let Some(f) = self.index_put {
            return f;
        }
        let mut b = FuncBuilder::new("rt_index_put", &[I32, I32, I32], &[], false);
        let (idx, h, p1) = (b.param(0), b.param(1), b.param(2));
        let ld32 = |b: &mut FuncBuilder, a: LocalId, off: u32| {
            b.let_(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: a.into(),
                    offset: off,
                },
            )
        };
        let n = ld32(&mut b, idx, 0);
        let mask = b.let_(I32, Op::Bin(BinKind::Sub, I32, n.into(), c32(1)));
        let j = b.let_(I32, Op::Bin(BinKind::And, I32, h.into(), mask.into()));
        b.loop_(|b, top| {
            let off = b.let_(I32, Op::Bin(BinKind::Shl, I32, j.into(), c32(3)));
            let sl = b.let_(I32, Op::Bin(BinKind::Add, I32, idx.into(), off.into()));
            let sp = ld32(b, sl, 8);
            let empty = b.let_(I32, Op::Un(UnKind::Eqz, I32, sp.into()));
            b.if_(empty, |b| {
                b.emit(Stmt::Store {
                    mem: Mem::I32,
                    addr: sl.into(),
                    offset: 4,
                    value: h.into(),
                });
                b.emit(Stmt::Store {
                    mem: Mem::I32,
                    addr: sl.into(),
                    offset: 8,
                    value: p1.into(),
                });
                b.emit(Stmt::Return(vec![]));
            });
            let next = b.let_(I32, Op::Bin(BinKind::Add, I32, j.into(), c32(1)));
            b.set(j, Op::Bin(BinKind::And, I32, next.into(), mask.into()));
            b.emit(Stmt::Br(top));
        });
        b.emit(Stmt::Return(vec![]));
        let id = self.out.add_func(b.finish());
        self.index_put = Some(id);
        id
    }

    /// `rt_index_drop(m)`: frees the map's index, if it has one.
    fn index_drop_func(&mut self) -> FuncId {
        if let Some(f) = self.index_drop {
            return f;
        }
        let mut b = FuncBuilder::new("rt_index_drop", &[I32], &[], false);
        let m = b.param(0);
        let idx = b.let_(
            I32,
            Op::Load {
                mem: Mem::I32,
                addr: m.into(),
                offset: MAP_INDEX_AT,
            },
        );
        b.if_(idx, |b| {
            let n = b.let_(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: idx.into(),
                    offset: 0,
                },
            );
            let bytes = b.let_(I32, Op::Bin(BinKind::Shl, I32, n.into(), c32(3)));
            let size = b.let_(I32, Op::Bin(BinKind::Add, I32, bytes.into(), c32(4)));
            b.emit(Stmt::Call {
                dsts: vec![],
                callee: Callee::Func(RAW_FREE),
                args: vec![idx.into(), size.into()],
            });
            b.emit(Stmt::Store {
                mem: Mem::I32,
                addr: m.into(),
                offset: MAP_INDEX_AT,
                value: c32(0),
            });
        });
        b.emit(Stmt::Return(vec![]));
        let id = self.out.add_func(b.finish());
        self.index_drop = Some(id);
        id
    }

    /// `rt_index_grow(idx) -> bigger`: an index of twice the slots, each entry put again by the
    /// hash its slot holds (no key is hashed), and `idx` freed.
    fn index_grow_func(&mut self) -> FuncId {
        if let Some(f) = self.index_grow {
            return f;
        }
        let put = self.index_put_func();
        let mut b = FuncBuilder::new("rt_index_grow", &[I32], &[I32], false);
        let idx = b.param(0);
        let ld32 = |b: &mut FuncBuilder, a: LocalId, off: u32| {
            b.let_(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: a.into(),
                    offset: off,
                },
            )
        };
        let n = ld32(&mut b, idx, 0);
        let n2 = b.let_(I32, Op::Bin(BinKind::Shl, I32, n.into(), c32(1)));
        let bytes = b.let_(I32, Op::Bin(BinKind::Shl, I32, n2.into(), c32(3)));
        let size = b.let_(I32, Op::Bin(BinKind::Add, I32, bytes.into(), c32(4)));
        let new = b.local(I32);
        b.emit(Stmt::Call {
            dsts: vec![new],
            callee: Callee::Func(RAW_ALLOC),
            args: vec![size.into()],
        });
        let slots = b.let_(I32, Op::Bin(BinKind::Add, I32, new.into(), c32(4)));
        b.emit(Stmt::Fill {
            dst: slots.into(),
            byte: c32(0),
            len: bytes.into(),
        });
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: new.into(),
            offset: 0,
            value: n2.into(),
        });
        let i = b.local(I32);
        b.block(|b, brk| {
            b.loop_(|b, top| {
                let done = b.let_(I32, Op::Bin(BinKind::GeU, I32, i.into(), n.into()));
                b.emit(Stmt::BrIf {
                    cond: done.into(),
                    label: brk,
                });
                let off = b.let_(I32, Op::Bin(BinKind::Shl, I32, i.into(), c32(3)));
                let sl = b.let_(I32, Op::Bin(BinKind::Add, I32, idx.into(), off.into()));
                let p1 = ld32(b, sl, 8);
                b.if_(p1, |b| {
                    let h = ld32(b, sl, 4);
                    b.emit(Stmt::Call {
                        dsts: vec![],
                        callee: Callee::Func(put),
                        args: vec![new.into(), h.into(), p1.into()],
                    });
                });
                b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c32(1)));
                b.emit(Stmt::Br(top));
            });
        });
        let old_bytes = b.let_(I32, Op::Bin(BinKind::Shl, I32, n.into(), c32(3)));
        let old_size = b.let_(I32, Op::Bin(BinKind::Add, I32, old_bytes.into(), c32(4)));
        b.emit(Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(RAW_FREE),
            args: vec![idx.into(), old_size.into()],
        });
        b.emit(Stmt::Return(vec![new.into()]));
        let id = self.out.add_func(b.finish());
        self.index_grow = Some(id);
        id
    }

    /// The lookup `map_find` and `map_slot` share: returns `found(position)` when the key is
    /// there, else falls through with `idx` the map's index (0 while it is scanned) and, when there
    /// is one, `h` the key's hash and `sl` the empty slot its probe ended at.
    fn probe(
        &mut self,
        em: &mut Emit,
        info: &MapInfo,
        found: &dyn Fn(Operand) -> Vec<Operand>,
        at: SrcSpan,
    ) -> R<Probe> {
        let m = local(0);
        let keys: Vec<Operand> = (0..info.nk).map(|i| local(1 + i)).collect();
        let len = ld(em, m, 4);
        let idx = em.local(I32);
        let first = ld(em, m, MAP_INDEX_AT);
        em.set(idx, Op::Move(first));
        let none = em.tmp(I32, Op::Un(UnKind::Eqz, I32, Operand::Local(idx)));
        let index_fn = self.map_fn(info.ty, MapFn::Index, at)?;
        em.open();
        {
            // A small map is scanned, and so is an immortal one (count 0, a constant): its block is
            // in the constants image, which every call of a module shares while the region its
            // index would live in is freed between calls.
            let few = bin(em, BinKind::LeU, len, c32(INDEX_THRESHOLD as i32));
            let count = ld(em, m, 0);
            let immortal = em.tmp(I32, Op::Un(UnKind::Eqz, I32, count));
            let small = bin(em, BinKind::Or, few, immortal);
            em.open();
            let i = em.local(I32);
            let (brk, top) = (em.label(), em.label());
            em.open();
            em.open();
            let done = bin(em, BinKind::GeU, Operand::Local(i), len);
            em.emit(Stmt::BrIf { cond: done, label: brk });
            let ek = self.key_at(em, info, m, Operand::Local(i));
            let eq = self.eq_values(em, info.key, &ek, &keys, Z::Zero, Ptrs::Call, at)?;
            when(em, eq, |em| em.emit(Stmt::Return(found(Operand::Local(i)))));
            em.set(i, Op::Bin(BinKind::Add, I32, Operand::Local(i), c32(1)));
            em.emit(Stmt::Br(top));
            let body = em.close();
            em.emit(Stmt::Loop { label: top, body });
            let outer = em.close();
            em.emit(Stmt::Block {
                label: brk,
                body: outer,
            });
            let then = em.close();
            em.open();
            em.emit(Stmt::Call {
                dsts: vec![idx],
                callee: Callee::Func(index_fn),
                args: vec![m],
            });
            let els = em.close();
            em.emit(Stmt::If {
                cond: small,
                then,
                els: Some(els),
            });
        }
        let then = em.close();
        em.emit(Stmt::If {
            cond: none,
            then,
            els: None,
        });
        // The index: probe from the key's slot until the key or an empty slot.
        let (h, sl) = (em.local(I32), em.local(I32));
        em.open();
        let hv = self.hash_values(em, info.key, &keys, at)?;
        em.set(h, Op::Move(hv));
        let n = ld(em, Operand::Local(idx), 0);
        let mask = bin(em, BinKind::Sub, n, c32(1));
        let j = em.local(I32);
        em.set(j, Op::Bin(BinKind::And, I32, Operand::Local(h), mask));
        let (brk, top) = (em.label(), em.label());
        em.open();
        em.open();
        let off = bin(em, BinKind::Shl, Operand::Local(j), c32(3));
        em.set(sl, Op::Bin(BinKind::Add, I32, Operand::Local(idx), off));
        let sp = ld(em, Operand::Local(sl), 8);
        let empty = em.tmp(I32, Op::Un(UnKind::Eqz, I32, sp));
        em.emit(Stmt::BrIf {
            cond: empty,
            label: brk,
        });
        let sh = ld(em, Operand::Local(sl), 4);
        let same = bin(em, BinKind::Eq, sh, Operand::Local(h));
        em.open();
        let pos = bin(em, BinKind::Sub, sp, c32(1));
        let ek = self.key_at(em, info, m, pos);
        let eq = self.eq_values(em, info.key, &ek, &keys, Z::Zero, Ptrs::Call, at)?;
        when(em, eq, |em| em.emit(Stmt::Return(found(pos))));
        let then = em.close();
        em.emit(Stmt::If {
            cond: same,
            then,
            els: None,
        });
        let next = bin(em, BinKind::Add, Operand::Local(j), c32(1));
        em.set(j, Op::Bin(BinKind::And, I32, next, mask));
        em.emit(Stmt::Br(top));
        let body = em.close();
        em.emit(Stmt::Loop { label: top, body });
        let outer = em.close();
        em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
        let then = em.close();
        em.emit(Stmt::If {
            cond: Operand::Local(idx),
            then,
            els: None,
        });
        Ok(Probe { idx, h, sl })
    }

    fn build_find(&mut self, em: &mut Emit, info: &MapInfo, at: SrcSpan) -> R<()> {
        self.probe(em, info, &|pos| vec![pos], at)?;
        em.emit(Stmt::Return(vec![c32(-1)]));
        Ok(())
    }

    fn build_index(&mut self, em: &mut Emit, info: &MapInfo, at: SrcSpan) -> R<()> {
        let m = local(0);
        let len = ld(em, m, 4);
        // Slots: a power of two, at least twice the entries and at least 16.
        let twice = bin(em, BinKind::Shl, len, c32(1));
        let less = bin(em, BinKind::Sub, twice, c32(1));
        let lz = em.tmp(I32, Op::Un(UnKind::Clz, I32, less));
        let bits = bin(em, BinKind::Sub, c32(32), lz);
        let pow = bin(em, BinKind::Shl, c32(1), bits);
        let small = bin(em, BinKind::LtU, pow, c32(16));
        let n = em.tmp(
            I32,
            Op::Select {
                cond: small,
                a: c32(16),
                b: pow,
            },
        );
        let bytes = bin(em, BinKind::Shl, n, c32(3));
        let size = bin(em, BinKind::Add, bytes, c32(4));
        let idx = em.local(I32);
        em.emit(Stmt::Call {
            dsts: vec![idx],
            callee: Callee::Func(RAW_ALLOC),
            args: vec![size],
        });
        let slots = bin(em, BinKind::Add, Operand::Local(idx), c32(4));
        em.emit(Stmt::Fill {
            dst: slots,
            byte: c32(0),
            len: bytes,
        });
        st(em, Operand::Local(idx), 0, n);
        let put = self.index_put_func();
        let i = em.local(I32);
        let (brk, top) = (em.label(), em.label());
        em.open();
        em.open();
        let done = bin(em, BinKind::GeU, Operand::Local(i), len);
        em.emit(Stmt::BrIf { cond: done, label: brk });
        let ek = self.key_at(em, info, m, Operand::Local(i));
        let h = self.hash_values(em, info.key, &ek, at)?;
        let p1 = bin(em, BinKind::Add, Operand::Local(i), c32(1));
        em.emit(Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(put),
            args: vec![Operand::Local(idx), h, p1],
        });
        em.set(i, Op::Move(p1));
        em.emit(Stmt::Br(top));
        let body = em.close();
        em.emit(Stmt::Loop { label: top, body });
        let outer = em.close();
        em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
        st(em, m, MAP_INDEX_AT, Operand::Local(idx));
        em.emit(Stmt::Return(vec![Operand::Local(idx)]));
        Ok(())
    }

    fn build_slot(&mut self, em: &mut Emit, info: &MapInfo, at: SrcSpan) -> R<()> {
        let m = local(0);
        let keys: Vec<Operand> = (0..info.nk).map(|i| local(1 + i)).collect();
        let Probe { idx, h, sl } = self.probe(em, info, &|pos| vec![m, pos, c32(0)], at)?;
        // A new entry at the end: the key (its pointers counted for the map), a zero value.
        let len = ld(em, m, 4);
        let cap = ld(em, m, 8);
        let m2 = em.local(I32);
        em.set(m2, Op::Move(m));
        let full = bin(em, BinKind::GeU, len, cap);
        em.open();
        let need = bin(em, BinKind::Add, len, c32(1));
        em.emit(Stmt::Call {
            dsts: vec![m2],
            callee: Callee::Func(GROW),
            args: vec![m, need, c32(info.items_at as i32), c32(info.stride as i32)],
        });
        let then = em.close();
        em.emit(Stmt::If {
            cond: full,
            then,
            els: None,
        });
        let m2o = Operand::Local(m2);
        let addr = entry_addr(em, m2o, len, info.stride);
        let mut spread = zeros(&info.entry.flat);
        spread[..info.nk].copy_from_slice(&keys);
        store(em, &info.key_shape, &spread, addr, info.items_at);
        if let Some(vs) = &info.val_shape {
            store(em, vs, &spread, addr, info.items_at);
        }
        each_pointer(em, &info.key_shape, &spread, &mut |em, _, p| em.emit(Stmt::Dup(p)));
        let len1 = bin(em, BinKind::Add, len, c32(1));
        st(em, m2o, 4, len1);
        // The index (`rt_grow` moved it with the header): told of the entry in the slot the probe
        // ended at, or grown first when the entry would fill it half.
        let idx_o = Operand::Local(idx);
        em.open();
        let n = ld(em, idx_o, 0);
        let twice = bin(em, BinKind::Shl, len1, c32(1));
        let crowded = bin(em, BinKind::GtU, twice, n);
        let grow_fn = self.index_grow_func();
        let put = self.index_put_func();
        em.open();
        let bigger = em.local(I32);
        em.emit(Stmt::Call {
            dsts: vec![bigger],
            callee: Callee::Func(grow_fn),
            args: vec![idx_o],
        });
        st(em, m2o, MAP_INDEX_AT, Operand::Local(bigger));
        em.emit(Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(put),
            args: vec![Operand::Local(bigger), Operand::Local(h), len1],
        });
        let then = em.close();
        em.open();
        st(em, Operand::Local(sl), 4, Operand::Local(h));
        st(em, Operand::Local(sl), 8, len1);
        let els = em.close();
        em.emit(Stmt::If {
            cond: crowded,
            then,
            els: Some(els),
        });
        let then = em.close();
        em.emit(Stmt::If {
            cond: idx_o,
            then,
            els: None,
        });
        em.emit(Stmt::Return(vec![m2o, len, c32(1)]));
        Ok(())
    }

    fn build_remove(&mut self, em: &mut Emit, info: &MapInfo, at: SrcSpan) -> R<()> {
        let m = local(0);
        let keys: Vec<Operand> = (0..info.nk).map(|i| local(1 + i)).collect();
        let find = self.map_fn(info.ty, MapFn::Find, at)?;
        let pos = em.local(I32);
        let mut args = vec![m];
        args.extend(&keys);
        em.emit(Stmt::Call {
            dsts: vec![pos],
            callee: Callee::Func(find),
            args,
        });
        let missing = bin(em, BinKind::LtS, Operand::Local(pos), c32(0));
        when(em, missing, |em| em.emit(Stmt::Return(vec![m])));
        let len = ld(em, m, 4);
        let at_pos = entry_addr(em, m, Operand::Local(pos), info.stride);
        // The entry's counts go; the later entries move down, and the index, now wrong, goes.
        let old = em.locals_of(&info.entry.flat);
        load(em, &info.entry.shape, &old, at_pos, info.items_at);
        let ops: Vec<Operand> = old.iter().map(|l| Operand::Local(*l)).collect();
        let mut err = None;
        let shape = info.entry.shape.clone();
        each_pointer(em, &shape, &ops, &mut |em, ty, p| match self.heap_id(ty, at) {
            Ok(h) => em.emit(Stmt::Drop { value: p, heap: h }),
            Err(e) => err = Some(e),
        });
        if let Some(e) = err {
            return Err(e);
        }
        let next = bin(em, BinKind::Add, Operand::Local(pos), c32(1));
        let after = bin(em, BinKind::Sub, len, next);
        let bytes = if info.stride == 1 {
            after
        } else {
            bin(em, BinKind::Mul, after, c32(info.stride as i32))
        };
        let from = entry_addr(em, m, next, info.stride);
        let (dst, src) = (
            bin(em, BinKind::Add, at_pos, c32(info.items_at as i32)),
            bin(em, BinKind::Add, from, c32(info.items_at as i32)),
        );
        em.emit(Stmt::Copy { dst, src, len: bytes });
        let len1 = bin(em, BinKind::Sub, len, c32(1));
        st(em, m, 4, len1);
        let drop_fn = self.index_drop_func();
        em.emit(Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(drop_fn),
            args: vec![m],
        });
        em.emit(Stmt::Return(vec![m]));
        Ok(())
    }
}
