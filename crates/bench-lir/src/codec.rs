//! The codec: bench-rt `Val`s to and from a linear memory by the layout, for an entry's arguments,
//! result, failure and `inout` values. It is written once over [`CodecMem`], so the LIR engine
//! (the interpreter's region) and the wasm engine (an instance's memory) share it.
//!
//! A list or string is written as a fresh counted block (count 1) that the *host* owns: the entry
//! wrapper drops the value arguments it was given, and the host drops the pointers of what it read
//! back ([`Codec::pointers`]).
//!
//! **A boxed value is as deep as the program made it**, so no walk over one recurses: a write
//! allocates a box and puts its contents on a pending stack, and a read finds the boxes a value
//! reaches, builds each one after the boxes inside it, and builds the value last. Every other
//! recursion follows the *type*, which is bounded.

use crate::layout::{MAP_HEADER, MAP_INDEX_AT, Shape, align_up, box_contents, entry_layout, layout};
use crate::lir::{Mem, ParamSlot};
use bench_ir::{FloatTy, IntTy, ParamDecl, Ty, TypeId, TypeTable};
use bench_rt::{Key, ParamId, Rec, Val};
use std::collections::BTreeMap;
use std::rc::Rc;
use wb_base::OrderedMap;

/// The memory a codec reads and writes.
pub trait CodecMem {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64>;
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()>;
    /// A new counted block of `size` bytes (count 1, live), as the runtime's `rt_alloc`.
    fn alloc(&mut self, size: u32) -> Option<u32>;
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>>;
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()>;
    /// The items of the counted block at `at` (a list, `Bytes` or string): its count word is at
    /// `at + 4`, its items start at `at + items_at` and are `unit` bytes each. The count and the
    /// items' bytes, in one access where the memory can (a memory that finds a block by address
    /// finds it once), so a read costs the same however many items it holds.
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        let n = self.load(Mem::I32, at.checked_add(4)?)? as u32;
        let bytes = self.read_bytes(at.checked_add(items_at)?, n.checked_mul(unit)?)?;
        Some((n, bytes))
    }
    /// `f` on the `len` bytes at `addr`, where they lie: a memory that owns its bytes lends them,
    /// so a read allocates nothing. `f` must only look at the slice (copy from it): it runs while
    /// the memory is borrowed, so it must not reach the memory again.
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        f(&self.read_bytes(addr, len)?);
        Some(())
    }
    /// [`CodecMem::read_block`] lent: `f(count, items)`, under [`CodecMem::with_bytes`]'s rule.
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        let (n, bytes) = self.read_block(at, items_at, unit)?;
        f(n, &bytes);
        Some(())
    }
}

/// What a read needs of a memory: [`CodecMem`]'s reads, and [`Window`]'s.
pub trait ReadMem {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64>;
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>>;
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)>;
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()>;
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()>;
}

impl<M: CodecMem> ReadMem for M {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        CodecMem::load(self, mem, addr)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        CodecMem::read_bytes(self, addr, len)
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        CodecMem::read_block(self, at, items_at, unit)
    }
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        CodecMem::with_bytes(self, addr, len, f)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        CodecMem::with_block(self, at, items_at, unit, f)
    }
}

/// The most bytes a [`Window`] keeps on the stack: an args area is a few words, so a call's
/// window allocates nothing.
const INLINE: usize = 64;

/// The bytes of a [`Window`]: inline when they fit.
enum Held {
    Inline([u8; INLINE], usize),
    Heap(Vec<u8>),
}

impl Held {
    /// Keeps `b`, in place when it fits.
    fn keep(&mut self, b: &[u8]) {
        match self {
            Held::Inline(a, n) if b.len() <= INLINE => {
                a[..b.len()].copy_from_slice(b);
                *n = b.len();
            }
            _ => *self = Held::Heap(b.to_vec()),
        }
    }
    fn as_slice(&self) -> &[u8] {
        match self {
            Held::Inline(a, n) => &a[..*n],
            Held::Heap(v) => v,
        }
    }
}

/// A copy of a stretch of memory (an args area, a list's items) read in one access: loads inside
/// it come from the copy, anything else from the memory behind it (what the items point to).
pub struct Window<'a> {
    behind: &'a dyn ReadMem,
    base: u32,
    held: Held,
}

impl<'a> Window<'a> {
    /// The `len` bytes at `base` of `behind`.
    pub fn new(behind: &'a dyn ReadMem, base: u32, len: u32) -> Option<Window<'a>> {
        let mut w = Window {
            behind,
            base,
            held: Held::Inline([0; INLINE], 0),
        };
        behind.with_bytes(base, len, &mut |b| w.held.keep(b))?;
        Some(w)
    }

    /// `bytes`, which are the memory at `base`.
    pub fn of(behind: &'a dyn ReadMem, base: u32, bytes: Vec<u8>) -> Window<'a> {
        Window {
            behind,
            base,
            held: Held::Heap(bytes),
        }
    }

    fn inside(&self, addr: u32, len: u32) -> Option<&[u8]> {
        let off = addr.checked_sub(self.base)? as usize;
        self.held.as_slice().get(off..off.checked_add(len as usize)?)
    }
}

impl ReadMem for Window<'_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        let Some(b) = self.inside(addr, mem.bytes()) else {
            return self.behind.load(mem, addr);
        };
        Some(mem.decode(b))
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        match self.inside(addr, len) {
            Some(b) => Some(b.to_vec()),
            None => self.behind.read_bytes(addr, len),
        }
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        match self.inside(at, items_at) {
            Some(_) => {
                let n = ReadMem::load(self, Mem::I32, at.checked_add(4)?)? as u32;
                Some((
                    n,
                    ReadMem::read_bytes(self, at.checked_add(items_at)?, n.checked_mul(unit)?)?,
                ))
            }
            None => self.behind.read_block(at, items_at, unit),
        }
    }
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        match self.inside(addr, len) {
            Some(b) => {
                f(b);
                Some(())
            }
            None => self.behind.with_bytes(addr, len, f),
        }
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        if self.inside(at, items_at).is_none() {
            return self.behind.with_block(at, items_at, unit, f);
        }
        let n = ReadMem::load(self, Mem::I32, at.checked_add(4)?)? as u32;
        let (from, len) = (at.checked_add(items_at)?, n.checked_mul(unit)?);
        self.with_bytes(from, len, &mut |b| f(n, b))
    }
}

/// Writes a program's constants image (`Program::data`) at `base`, the address it was lowered for
/// (`lower_at`). A module has no data section, so the core does this once at instantiation and
/// nothing frees the image while the module is in use. `None` if it does not fit.
pub fn place_data<M: CodecMem>(m: &mut M, base: u32, image: &[u8]) -> Option<()> {
    if image.is_empty() {
        return Some(());
    }
    m.write_bytes(base, image)
}

/// A box whose contents are still to be written: its type, the value, and the box's address.
type Pending<'v> = (TypeId, &'v Val, u32);

/// What a write is in the middle of: the boxes still to fill, and the blocks written so far by
/// the identity of the host value that made them, so a value the host shares (a DAG) is one block
/// counted once per reference, as the program itself would hold it, and not one block per path.
#[derive(Default)]
struct Out<'v> {
    stack: Vec<Pending<'v>>,
    written: BTreeMap<(usize, TypeId), u32>,
}

/// Where a shared host value lives, when it has an identity worth sharing by.
fn identity(v: &Val) -> Option<usize> {
    Some(match v {
        Val::Str(r) => Rc::as_ptr(r) as *const () as usize,
        Val::List(r) => Rc::as_ptr(r) as *const () as usize,
        Val::Bytes(r) => Rc::as_ptr(r) as *const () as usize,
        Val::Map(r) => Rc::as_ptr(r) as *const () as usize,
        Val::Set(r) => Rc::as_ptr(r) as *const () as usize,
        Val::Record(r) | Val::Case(r) => Rc::as_ptr(r) as *const () as usize,
        _ => return None,
    })
}

impl Out<'_> {
    /// Points `at` (a pointer slot) at the block already written for `v` as a `ty`, counting the
    /// new reference: `Some(true)` when there was one.
    fn share<M: CodecMem>(&self, m: &mut M, ty: TypeId, v: &Val, at: u32) -> Option<bool> {
        let Some(p) = identity(v).and_then(|id| self.written.get(&(id, ty))) else {
            return Some(false);
        };
        let count = m.load(Mem::I32, *p)?;
        m.store(Mem::I32, *p, count + 1)?;
        m.store(Mem::I32, at, u64::from(*p))?;
        Some(true)
    }

    /// Remembers the block `p` written for `v` as a `ty`.
    fn note(&mut self, ty: TypeId, v: &Val, p: u32) {
        if let Some(id) = identity(v) {
            self.written.insert((id, ty), p);
        }
    }
}

/// What a read has built: boxes already read (by address), and the boxes a value needs that it
/// has not built yet; and what the caller keeps from read to read (see [`ReadCx::pool`] and
/// [`ReadCx::fixed`]).
#[derive(Default)]
pub struct ReadCx {
    resolved: BTreeMap<u32, Val>,
    missing: Vec<(TypeId, u32)>,
    /// Strings nothing else holds, to be filled again instead of allocating one: the caller gives
    /// each back (a string of a value it is done with) and the next read takes it.
    pub pool: Vec<Rc<String>>,
    /// Addresses where no *string block* ever changes while this context is used (a program's
    /// constants image: its immortal blocks; other bytes in the range, such as a bridge's args
    /// area, do change, and are never read as a string); empty by default. A string read from
    /// inside it is remembered by address and shared
    /// by the next read of it, so a constant argument is read once, not once a call.
    pub fixed: std::ops::Range<u32>,
    consts: [Option<(u32, Rc<String>)>; FIXED_SLOTS],
}

/// How many constant strings a context remembers (a direct-mapped table), and the longest.
const FIXED_SLOTS: usize = 16;
const FIXED_BYTES: usize = 1024;

impl ReadCx {
    /// The string block at `p`: remembered if it is in the fixed range, else filled from the
    /// pool where it has a string.
    fn str_at(&mut self, m: &dyn ReadMem, p: u32) -> Option<Rc<String>> {
        let slot = (p as usize >> 2) % FIXED_SLOTS;
        let fixed = self.fixed.contains(&p);
        if fixed
            && let Some((at, s)) = &self.consts[slot]
            && *at == p
        {
            return Some(Rc::clone(s));
        }
        let rc = read_str(m, p, &mut self.pool)?;
        if fixed && rc.len() <= FIXED_BYTES {
            self.consts[slot] = Some((p, Rc::clone(&rc)));
        }
        Some(rc)
    }
}

/// The string block at `p`, in a string from `pool` when it has one.
fn read_str(m: &dyn ReadMem, p: u32, pool: &mut Vec<Rc<String>>) -> Option<Rc<String>> {
    let mut rc = pool.pop().unwrap_or_default();
    let s = Rc::get_mut(&mut rc)?;
    s.clear();
    let mut text = false;
    m.with_block(p, 12, 1, &mut |_, b| {
        text = std::str::from_utf8(b).map(|t| s.push_str(t)).is_ok();
    })?;
    text.then_some(rc)
}

/// The most boxes a read may hold waiting, so a cycle in memory ends the read instead of looping.
const MAX_PENDING_BOXES: usize = 1 << 23;

/// Whether a value of this type kind, behind a pointer, is a box.
fn boxed_kind(t: &Ty) -> bool {
    matches!(t, Ty::Record { .. } | Ty::Union { .. } | Ty::Closures { .. })
}

pub struct Codec<'a> {
    pub types: &'a TypeTable,
    /// The IR program's params, in table order: a reference's slot holds one more than its
    /// param's place here (`bench_ir::Program::params`).
    pub params: &'a [ParamDecl],
}

/// The live value of each param of `prog`'s table (`lir::Program::params`), by id, for the host to
/// write before a call; a param not in `live` gets its build-time value. Each reference's copy of
/// a build-time value (`lir::Program::param_copies`) gets its param's too: a module made for
/// another build-time value holds that one in its image (`crate::rebase`).
pub fn write_params<M: CodecMem>(m: &mut M, prog: &crate::lir::Program, live: &[(ParamId, u64)]) -> Option<()> {
    for slot in &prog.params {
        let bits = live
            .iter()
            .find(|(id, _)| *id == slot.id)
            .map_or(slot.build, |(_, b)| *b);
        m.store(slot.mem, slot.at, bits)?;
    }
    for c in &prog.param_copies {
        m.store(c.mem, c.at, prog.params.get(c.param as usize)?.build)?;
    }
    Some(())
}

fn int_of(bits: u64, t: IntTy) -> i64 {
    if t.bits() == 64 {
        bits as i64
    } else if t.signed() {
        i64::from(bits as u32 as i32)
    } else {
        i64::from(bits as u32)
    }
}

impl Codec<'_> {
    /// The table bits of `v` as the live value of `slot`'s param: `None` unless `v` is a plain
    /// record of the param's own `Param` type holding a value of its form.
    pub fn param_bits(&self, slot: &ParamSlot, v: &Val) -> Option<u64> {
        let (Some(Ty::Record { decl, .. }), Val::Record(r)) = (self.types.get(slot.ty), v) else {
            return None;
        };
        if r.decl != *decl {
            return None;
        }
        match (slot.mem, r.fields.as_slice()) {
            (Mem::F64, [Val::F64(x)]) => Some(x.to_bits()),
            (Mem::I32, [Val::Int(i)]) => i32::try_from(*i).ok().map(|i| i as u64),
            _ => None,
        }
    }

    /// What a reference's slot holds for `id`: one more than its place in the table.
    fn param_ref(&self, id: ParamId) -> Option<u64> {
        self.params.iter().position(|p| p.id == id).map(|i| i as u64 + 1)
    }

    /// Writes `v` of type `ty` at `at`.
    pub fn write<M: CodecMem>(&self, m: &mut M, ty: TypeId, v: &Val, at: u32) -> Option<()> {
        let shape = layout(self.types, ty).ok()?.shape;
        self.write_shaped(m, ty, &shape, v, at)
    }

    /// [`Codec::write`] with `ty`'s shape already made.
    pub fn write_shaped<M: CodecMem>(&self, m: &mut M, ty: TypeId, shape: &Shape, v: &Val, at: u32) -> Option<()> {
        let mut pending = Out::default();
        self.put(m, ty, shape, v, at, &mut pending)?;
        while let Some((bty, bv, p)) = pending.stack.pop() {
            let cl = box_contents(self.types, bty).ok()?;
            self.put(m, bty, &cl.shape, bv, p + align_up(4, cl.align), &mut pending)?;
        }
        Some(())
    }

    /// Reads a value of type `ty` from `at`.
    pub fn read<M: CodecMem>(&self, m: &M, ty: TypeId, at: u32) -> Option<Val> {
        let shape = layout(self.types, ty).ok()?.shape;
        self.read_shaped(m, ty, &shape, at)
    }

    /// [`Codec::read`] with `ty`'s shape already made (the bridge makes each entry's once).
    pub fn read_shaped(&self, m: &dyn ReadMem, ty: TypeId, shape: &Shape, at: u32) -> Option<Val> {
        self.read_shaped_in(m, ty, shape, at, &mut ReadCx::default())
    }

    /// [`Codec::read_shaped`] in a context the caller keeps from read to read, so a read sets up
    /// nothing and fills a string from the context's pool instead of allocating one.
    pub fn read_shaped_in(&self, m: &dyn ReadMem, ty: TypeId, shape: &Shape, at: u32, cx: &mut ReadCx) -> Option<Val> {
        // A string is the common argument: read it without the general walk.
        if let (Shape::Pointer { offset, .. }, Some(Ty::Str)) = (shape, self.types.get(ty)) {
            let p = m.load(Mem::I32, at.checked_add(*offset)?)? as u32;
            return Some(Val::Str(cx.str_at(m, p)?));
        }
        cx.resolved.clear();
        cx.missing.clear();
        self.read_with(m, ty, shape, at, cx)
    }

    fn read_with(&self, m: &dyn ReadMem, ty: TypeId, shape: &Shape, at: u32, cx: &mut ReadCx) -> Option<Val> {
        let v = self.get(m, ty, shape, at, cx)?;
        if cx.missing.is_empty() {
            return Some(v);
        }
        drop(v);
        // Boxes first: a box is built once the boxes it holds are, and a retry rereads only it.
        let mut stack = std::mem::take(&mut cx.missing);
        let mut contents: BTreeMap<TypeId, crate::layout::Layout> = BTreeMap::new();
        while let Some(&(bty, p)) = stack.last() {
            if stack.len() > MAX_PENDING_BOXES {
                return None;
            }
            if cx.resolved.contains_key(&p) {
                stack.pop();
                continue;
            }
            if let std::collections::btree_map::Entry::Vacant(e) = contents.entry(bty) {
                e.insert(box_contents(self.types, bty).ok()?);
            }
            let cl = contents.get(&bty)?;
            let v = self.get(m, bty, &cl.shape, p + align_up(4, cl.align), cx)?;
            if cx.missing.is_empty() {
                cx.resolved.insert(p, v);
                stack.pop();
            } else {
                stack.append(&mut cx.missing);
            }
        }
        self.get(m, ty, shape, at, cx)
    }

    /// The counted pointers a value of type `ty` at `at` holds (not what they point to), each with
    /// its pointer type: what a host drops once it has read the value.
    pub fn pointers<M: CodecMem>(&self, m: &M, ty: TypeId, at: u32, out: &mut Vec<(TypeId, u32)>) -> Option<()> {
        let shape = layout(self.types, ty).ok()?.shape;
        Self::collect(m, &shape, at, out)
    }

    fn collect<M: CodecMem>(m: &M, shape: &Shape, at: u32, out: &mut Vec<(TypeId, u32)>) -> Option<()> {
        match shape {
            Shape::Scalar { .. } => Some(()),
            Shape::Pointer { offset, ty, .. } => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                if p != 0 {
                    out.push((*ty, p));
                }
                Some(())
            }
            Shape::Fields(parts) => parts.iter().try_for_each(|p| Self::collect(m, p, at, out)),
            Shape::Opt { offset, inner, .. } => {
                if m.load(Mem::I8U, at + offset)? == 0 {
                    return Some(());
                }
                Self::collect(m, inner, at, out)
            }
            Shape::Union { offset, mem, cases, .. } => {
                let tag = m.load(*mem, at + offset)? as usize;
                cases.get(tag)?.iter().try_for_each(|p| Self::collect(m, p, at, out))
            }
        }
    }

    fn put<'v, M: CodecMem>(
        &self,
        m: &mut M,
        ty: TypeId,
        shape: &Shape,
        v: &'v Val,
        at: u32,
        pending: &mut Out<'v>,
    ) -> Option<()> {
        let t = self.types.get(ty)?;
        match (t, shape) {
            (Ty::Unit, _) => Some(()),
            (Ty::Vec(_), Shape::Fields(parts)) => {
                let (Val::Vec(_, a) | Val::VecF(_, a)) = v else {
                    return None;
                };
                for (p, x) in parts.iter().zip(a.iter()) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return None;
                    };
                    let bits = if *mem == Mem::F32 {
                        u64::from((*x as f32).to_bits())
                    } else {
                        x.to_bits()
                    };
                    m.store(*mem, at + offset, bits)?;
                }
                Some(())
            }
            (Ty::Tuple(tys), Shape::Fields(parts)) => {
                let Val::Tuple(vs) = v else { return None };
                tys.iter()
                    .zip(parts)
                    .zip(vs.iter())
                    .try_for_each(|((t, p), x)| self.put(m, *t, p, x, at, pending))
            }
            (Ty::Record { fields, .. }, Shape::Fields(parts)) => {
                let rec = match v {
                    Val::Record(rec) | Val::Param(_, rec) => rec,
                    _ => return None,
                };
                fields
                    .iter()
                    .zip(parts)
                    .zip(&rec.fields)
                    .try_for_each(|((f, p), x)| self.put(m, f.ty, p, x, at, pending))?;
                if !self.types.is_param_record(ty) {
                    return Some(());
                }
                // A Param record's reference slot: 0 for a plain record.
                let Some(Shape::Scalar { offset, mem, .. }) = parts.last() else {
                    return None;
                };
                let r = match v {
                    Val::Param(id, _) => self.param_ref(*id)?,
                    _ => 0,
                };
                m.store(*mem, at + offset, r)
            }
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) => {
                if matches!(v, Val::None) {
                    return m.store(Mem::I8U, at + offset, 0);
                }
                m.store(Mem::I8U, at + offset, 1)?;
                self.put(m, *inner, s, v, at, pending)
            }
            (
                Ty::Union { cases, .. } | Ty::Closures { cases, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
            ) => {
                let (index, fields): (u32, Vec<&Val>) = if t.is_name_value() {
                    let i = match v {
                        Val::Int(_) => 0,
                        Val::F64(_) => 1,
                        Val::Str(_) => 2,
                        Val::Bool(_) => 3,
                        Val::Char(_) => 4,
                        _ => return None,
                    };
                    (i, vec![v])
                } else {
                    let Val::Case(rec) = v else { return None };
                    (rec.index, rec.fields.iter().collect())
                };
                m.store(*mem, at + offset, u64::from(index))?;
                let (case, ps) = (cases.get(index as usize)?, shapes.get(index as usize)?);
                case.fields
                    .iter()
                    .zip(ps)
                    .zip(&fields)
                    .try_for_each(|((f, p), x)| self.put(m, f.ty, p, x, at, pending))
            }
            (t, Shape::Pointer { offset, .. }) if boxed_kind(t) => {
                if pending.share(m, ty, v, at + offset)? {
                    return Some(());
                }
                let cl = box_contents(self.types, ty).ok()?;
                let p = m.alloc(align_up(4, cl.align).checked_add(cl.size)?)?;
                m.store(Mem::I32, at + offset, u64::from(p))?;
                pending.note(ty, v, p);
                pending.stack.push((ty, v, p));
                Some(())
            }
            (Ty::Str, Shape::Pointer { offset, .. }) => {
                let Val::Str(s) = v else { return None };
                if pending.share(m, ty, v, at + offset)? {
                    return Some(());
                }
                let p = m.alloc(12 + u32::try_from(s.len()).ok()?)?;
                pending.note(ty, v, p);
                m.store(Mem::I32, p + 4, s.len() as u64)?;
                m.store(Mem::I32, p + 8, s.chars().count() as u64)?;
                m.write_bytes(p + 12, s.as_bytes())?;
                m.store(Mem::I32, at + offset, u64::from(p))
            }
            (Ty::List { elem, .. }, Shape::Pointer { offset, .. }) => {
                let Val::List(xs) = v else { return None };
                if pending.share(m, ty, v, at + offset)? {
                    return Some(());
                }
                let l = layout(self.types, *elem).ok()?;
                let items_at = align_up(12, l.align);
                let n = u32::try_from(xs.len()).ok()?;
                let size = items_at.checked_add(n.checked_mul(l.size)?)?;
                let p = m.alloc(size)?;
                pending.note(ty, v, p);
                m.store(Mem::I32, p + 4, u64::from(n))?;
                m.store(Mem::I32, p + 8, u64::from(n))?;
                for (i, x) in xs.iter().enumerate() {
                    self.put(m, *elem, &l.shape, x, p + items_at + i as u32 * l.size, pending)?;
                }
                m.store(Mem::I32, at + offset, u64::from(p))
            }
            (Ty::Bytes, Shape::Pointer { offset, .. }) => {
                let owned;
                let bytes = match v {
                    Val::Bytes(bytes) => bytes.as_slice(),
                    // A host that built a `[u8]` where a `Bytes` is wanted still writes.
                    Val::List(xs) => {
                        owned = xs
                            .iter()
                            .map(|x| match x {
                                Val::Int(b) => u8::try_from(*b).ok(),
                                _ => None,
                            })
                            .collect::<Option<Vec<u8>>>()?;
                        owned.as_slice()
                    }
                    _ => return None,
                };
                if pending.share(m, ty, v, at + offset)? {
                    return Some(());
                }
                let n = u32::try_from(bytes.len()).ok()?;
                let p = m.alloc(12u32.checked_add(n)?)?;
                pending.note(ty, v, p);
                m.store(Mem::I32, p + 4, u64::from(n))?;
                m.store(Mem::I32, p + 8, u64::from(n))?;
                m.write_bytes(p + 12, bytes)?;
                m.store(Mem::I32, at + offset, u64::from(p))
            }
            (Ty::Map { key, val }, Shape::Pointer { offset, .. }) => {
                let Val::Map(map) = v else { return None };
                if pending.share(m, ty, v, at + offset)? {
                    return Some(());
                }
                let l = entry_layout(self.types, *key, Some(*val)).ok()?;
                let Shape::Fields(parts) = &l.shape else { return None };
                let (items_at, n) = (align_up(MAP_HEADER, l.align), u32::try_from(map.len()).ok()?);
                let p = m.alloc(items_at.checked_add(n.checked_mul(l.size)?)?)?;
                pending.note(ty, v, p);
                for (w, x) in [(4, n), (8, n), (MAP_INDEX_AT, 0)] {
                    m.store(Mem::I32, p + w, u64::from(x))?;
                }
                for (i, (k, x)) in map.iter().enumerate() {
                    let at = p + items_at + i as u32 * l.size;
                    self.put(m, *key, parts.first()?, &k.0, at, pending)?;
                    self.put(m, *val, parts.get(1)?, x, at, pending)?;
                }
                m.store(Mem::I32, at + offset, u64::from(p))
            }
            (Ty::Set { elem }, Shape::Pointer { offset, .. }) => {
                let Val::Set(set) = v else { return None };
                if pending.share(m, ty, v, at + offset)? {
                    return Some(());
                }
                let l = entry_layout(self.types, *elem, None).ok()?;
                let (items_at, n) = (align_up(MAP_HEADER, l.align), u32::try_from(set.len()).ok()?);
                let p = m.alloc(items_at.checked_add(n.checked_mul(l.size)?)?)?;
                pending.note(ty, v, p);
                for (w, x) in [(4, n), (8, n), (MAP_INDEX_AT, 0)] {
                    m.store(Mem::I32, p + w, u64::from(x))?;
                }
                for (i, (k, ())) in set.iter().enumerate() {
                    self.put(m, *elem, &l.shape, &k.0, p + items_at + i as u32 * l.size, pending)?;
                }
                m.store(Mem::I32, at + offset, u64::from(p))
            }
            (_, Shape::Scalar { offset, mem, .. }) => {
                let bits = match (t, v) {
                    (Ty::Int(_), Val::Int(i)) => *i as u64,
                    (Ty::Bool, Val::Bool(b)) => u64::from(*b),
                    (Ty::Char, Val::Char(c)) => u64::from(*c as u32),
                    (Ty::Enum { .. }, Val::Enum(_, i)) => u64::from(*i),
                    (Ty::Float(FloatTy::F64), Val::F64(x)) => x.to_bits(),
                    (Ty::Float(FloatTy::F32), Val::F64(x)) => u64::from((*x as f32).to_bits()),
                    _ => return None,
                };
                m.store(*mem, at + offset, bits)
            }
            _ => None,
        }
    }

    fn get(&self, m: &dyn ReadMem, ty: TypeId, shape: &Shape, at: u32, cx: &mut ReadCx) -> Option<Val> {
        let t = self.types.get(ty)?;
        Some(match (t, shape) {
            (Ty::Unit, _) => Val::Unit,
            (Ty::Vec(vt), Shape::Fields(parts)) => {
                let mut a = [0.0; 4];
                for (slot, p) in a.iter_mut().zip(parts) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return None;
                    };
                    let bits = m.load(*mem, at + offset)?;
                    *slot = if *mem == Mem::F32 {
                        f64::from(f32::from_bits(bits as u32))
                    } else {
                        f64::from_bits(bits)
                    };
                }
                match vt.of {
                    FloatTy::F64 => Val::Vec(vt.n, Rc::new(a)),
                    FloatTy::F32 => Val::VecF(vt.n, Rc::new(a)),
                }
            }
            (Ty::Tuple(tys), Shape::Fields(parts)) => Val::Tuple(Rc::new(
                tys.iter()
                    .zip(parts)
                    .map(|(t, p)| self.get(m, *t, p, at, cx))
                    .collect::<Option<Vec<_>>>()?,
            )),
            (Ty::Record { decl, fields, .. }, Shape::Fields(parts)) => {
                let rec = Rc::new(Rec {
                    decl: *decl,
                    index: 0,
                    fields: fields
                        .iter()
                        .zip(parts)
                        .map(|(f, p)| self.get(m, f.ty, p, at, cx))
                        .collect::<Option<Vec<_>>>()?,
                });
                // A Param record's reference slot: a reference to the param it names, or plain.
                let r = match (self.types.is_param_record(ty), parts.last()) {
                    (true, Some(Shape::Scalar { offset, mem, .. })) => m.load(*mem, at + offset)?,
                    (true, _) => return None,
                    (false, _) => 0,
                };
                match r {
                    0 => Val::Record(rec),
                    r => Val::Param(self.params.get(r as usize - 1)?.id, rec),
                }
            }
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) => {
                if m.load(Mem::I8U, at + offset)? == 0 {
                    Val::None
                } else {
                    self.get(m, *inner, s, at, cx)?
                }
            }
            (
                Ty::Union { decl, cases, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
            ) => {
                let index = m.load(*mem, at + offset)? as u32;
                let (case, ps) = (cases.get(index as usize)?, shapes.get(index as usize)?);
                let fields = case
                    .fields
                    .iter()
                    .zip(ps)
                    .map(|(f, p)| self.get(m, f.ty, p, at, cx))
                    .collect::<Option<Vec<_>>>()?;
                if t.is_name_value() {
                    fields.into_iter().next()?
                } else {
                    Val::Case(Rc::new(Rec {
                        decl: *decl,
                        index,
                        fields,
                    }))
                }
            }
            (t, Shape::Pointer { offset, .. }) if boxed_kind(t) => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                match cx.resolved.get(&p) {
                    Some(v) => v.clone(),
                    None => {
                        cx.missing.push((ty, p));
                        Val::Unit
                    }
                }
            }
            (Ty::Str, Shape::Pointer { offset, .. }) => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                Val::Str(cx.str_at(m, p)?)
            }
            (Ty::List { elem, .. }, Shape::Pointer { offset, .. }) => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                let l = layout(self.types, *elem).ok()?;
                let items_at = align_up(12, l.align);
                // The items in one access; what they point to is read through the memory behind.
                let (n, bytes) = m.read_block(p, items_at, l.size)?;
                let items_in = Window::of(m, p + items_at, bytes);
                let mut items = Vec::with_capacity(n as usize);
                for i in 0..n {
                    items.push(self.get(&items_in, *elem, &l.shape, p + items_at + i * l.size, cx)?);
                }
                Val::List(Rc::new(items))
            }
            (Ty::Bytes, Shape::Pointer { offset, .. }) => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                let (_, bytes) = m.read_block(p, 12, 1)?;
                Val::Bytes(Rc::new(bytes))
            }
            (Ty::Map { key, val }, Shape::Pointer { offset, .. }) => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                let n = m.load(Mem::I32, p + 4)? as u32;
                let l = entry_layout(self.types, *key, Some(*val)).ok()?;
                let Shape::Fields(parts) = &l.shape else { return None };
                let items_at = align_up(MAP_HEADER, l.align);
                let mut out: OrderedMap<Key, Val> = OrderedMap::new();
                for i in 0..n {
                    let at = p + items_at + i * l.size;
                    let k = self.get(m, *key, parts.first()?, at, cx)?;
                    let x = self.get(m, *val, parts.get(1)?, at, cx)?;
                    out.insert(Key(k), x);
                }
                Val::Map(Rc::new(out))
            }
            (Ty::Set { elem }, Shape::Pointer { offset, .. }) => {
                let p = m.load(Mem::I32, at + offset)? as u32;
                let n = m.load(Mem::I32, p + 4)? as u32;
                let l = entry_layout(self.types, *elem, None).ok()?;
                let items_at = align_up(MAP_HEADER, l.align);
                let mut out: OrderedMap<Key, ()> = OrderedMap::new();
                for i in 0..n {
                    let k = self.get(m, *elem, &l.shape, p + items_at + i * l.size, cx)?;
                    out.insert(Key(k), ());
                }
                Val::Set(Rc::new(out))
            }
            (_, Shape::Scalar { offset, mem, .. }) => {
                let bits = m.load(*mem, at + offset)?;
                match t {
                    Ty::Int(i) => Val::Int(int_of(bits, *i)),
                    Ty::Bool => Val::Bool(bits & 1 != 0),
                    Ty::Char => Val::Char(char::from_u32(bits as u32)?),
                    Ty::Enum { decl, .. } => Val::Enum(*decl, bits as u32),
                    Ty::Float(FloatTy::F64) => Val::F64(f64::from_bits(bits)),
                    Ty::Float(FloatTy::F32) => Val::F64(f64::from(f32::from_bits(bits as u32))),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
}
