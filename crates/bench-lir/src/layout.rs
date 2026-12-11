//! The layout function: one definition, for the lowering, the prelude, the codec and the
//! interpreter, of how a bench-ir type sits in flat scalar slots (locals, parameters, results) and
//! in memory (list items, boxes). The table is in the README.

use std::collections::BTreeMap;

use bench_ir::{Case, Field, IntTy, RecordKind, Ty, TypeId, TypeTable};

use crate::lir::{Heap, HeapKind, Mem, ScalarTy};

/// The deepest type nesting the layout follows; past it, [`LayoutError::TooDeep`].
pub const MAX_TYPE_DEPTH: usize = 256;

/// The most flat slots one value may take; past it, [`LayoutError::TooLarge`]. A value's shape has
/// one leaf per slot, so this also bounds the work of a layout (a doubling type would otherwise
/// build 2^n leaves before its size overflowed).
pub const MAX_FLAT_SLOTS: usize = 1 << 16;

/// The largest size or stride in memory, in bytes: below the wasm region's 4 GiB, with room to add.
pub const MAX_VALUE_BYTES: u32 = 1 << 30;

/// Where each scalar of a value sits: `slot` indexes [`Layout::flat`], `offset` is bytes from the
/// value's start in memory. A nested shape carries absolute slots and offsets within the outer
/// value, so a consumer reads a field's slots and offsets off its sub-shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A number, `bool`, `Char` or enum member: one slot, `mem` in memory.
    Scalar { slot: u32, offset: u32, mem: Mem },
    /// A counted block's address (`i32`, 4 bytes in memory); `ty` is the type whose values point
    /// there: a list, `String`, `Bytes`, map or set, or a boxed (self-containing) nominal type.
    Pointer { slot: u32, offset: u32, ty: TypeId },
    /// A record's, tuple's or vector's parts in declaration order (empty for `Unit`).
    Fields(Vec<Shape>),
    /// `T?`: the presence flag (an `i32` slot, a byte at `offset`), then `T`.
    Opt { slot: u32, offset: u32, inner: Box<Shape> },
    /// A union or closure union: the tag (an `i32` slot; `mem` at `offset`), then each case's
    /// fields, overlaid: in slots on a shared pool of typed slots, in memory from one payload
    /// offset.
    Union {
        slot: u32,
        offset: u32,
        mem: Mem,
        cases: Vec<Vec<Shape>>,
    },
}

impl Shape {
    /// Moves every slot by `slots` and every offset by `bytes`.
    fn shift(&mut self, slots: u32, bytes: u32) {
        self.remap(&|s| s + slots, bytes);
    }

    fn remap(&mut self, slot: &dyn Fn(u32) -> u32, bytes: u32) {
        match self {
            Shape::Scalar { slot: s, offset, .. } | Shape::Pointer { slot: s, offset, .. } => {
                *s = slot(*s);
                *offset += bytes;
            }
            Shape::Fields(parts) => parts.iter_mut().for_each(|p| p.remap(slot, bytes)),
            Shape::Opt { slot: s, offset, inner } => {
                *s = slot(*s);
                *offset += bytes;
                inner.remap(slot, bytes);
            }
            Shape::Union {
                slot: s, offset, cases, ..
            } => {
                *s = slot(*s);
                *offset += bytes;
                for c in cases {
                    c.iter_mut().for_each(|p| p.remap(slot, bytes));
                }
            }
        }
    }

    /// True when the value holds a counted pointer anywhere (in any union case).
    pub fn has_pointers(&self) -> bool {
        match self {
            Shape::Scalar { .. } => false,
            Shape::Pointer { .. } => true,
            Shape::Fields(parts) => parts.iter().any(Shape::has_pointers),
            Shape::Opt { inner, .. } => inner.has_pointers(),
            Shape::Union { cases, .. } => cases.iter().flatten().any(Shape::has_pointers),
        }
    }
}

/// A type's flat slots, its size and alignment in memory, and the shape that maps one to the
/// other. `size` is a multiple of `align`, so it is also the stride of a list of the type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub flat: Vec<ScalarTy>,
    pub size: u32,
    pub align: u32,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// A type id outside the table.
    BadType(TypeId),
    /// Nested past [`MAX_TYPE_DEPTH`].
    TooDeep(TypeId),
    /// More than [`MAX_FLAT_SLOTS`] slots or [`MAX_VALUE_BYTES`] bytes: refused, never wrapped.
    TooLarge(TypeId),
}

/// A map's header: `[count][len][cap][index]`; its entries start at `align_up(MAP_HEADER, align)`.
pub const MAP_HEADER: u32 = 16;
/// Where a map block holds its index pointer: 0, or a raw block `[slots: u32]` then `slots` pairs
/// `[hash: u32][position + 1: u32]` (0 for an empty slot), owned by the map.
pub const MAP_INDEX_AT: u32 = 12;

/// `n` rounded up to a multiple of `align` (at least 1); `u32::MAX` past the top, never a panic.
pub fn align_up(n: u32, align: u32) -> u32 {
    n.checked_next_multiple_of(align.max(1)).unwrap_or(u32::MAX)
}

/// The layout of `ty`. A self-containing nominal type ([`is_boxed`]) is one pointer to its box.
pub fn layout(types: &TypeTable, ty: TypeId) -> Result<Layout, LayoutError> {
    lay(types, ty, 0, false, &mut Memo::new())
}

/// Finished layouts by (type, unbox): a type met again (a doubling tuple) is laid out once.
type Memo = BTreeMap<(TypeId, bool), Layout>;

/// The layout of a boxed type's contents: its own fields, unboxed one level (a field of the same
/// type is still a pointer). For a type that is not boxed, the same as [`layout`].
pub fn box_contents(types: &TypeTable, ty: TypeId) -> Result<Layout, LayoutError> {
    lay(types, ty, 0, true, &mut Memo::new())
}

/// A map's or set's entry: the key and, for a map, the value as a tuple; a set's is the key alone.
pub fn entry_layout(types: &TypeTable, key: TypeId, val: Option<TypeId>) -> Result<Layout, LayoutError> {
    let parts: Vec<TypeId> = std::iter::once(key).chain(val).collect();
    let (flat, size, align, mut shapes) = record(types, &parts, 0, &mut Memo::new(), key)?;
    let shape = match val {
        Some(_) => Shape::Fields(shapes),
        None => shapes.pop().unwrap_or(Shape::Fields(Vec::new())),
    };
    Ok(Layout {
        flat,
        size,
        align,
        shape,
    })
}

/// The layout of a `Bytes` item: a `u8`.
pub fn byte_layout() -> Layout {
    scalar(Mem::I8U)
}

fn scalar(mem: Mem) -> Layout {
    Layout {
        flat: vec![mem.ty()],
        size: mem.bytes(),
        align: mem.bytes(),
        shape: Shape::Scalar {
            slot: 0,
            offset: 0,
            mem,
        },
    }
}

fn pointer(ty: TypeId) -> Layout {
    Layout {
        flat: vec![ScalarTy::I32],
        size: 4,
        align: 4,
        shape: Shape::Pointer { slot: 0, offset: 0, ty },
    }
}

fn flat_too_big(n: usize) -> bool {
    n > MAX_FLAT_SLOTS
}

/// The member width of an enum or a union's tag: a byte up to 256, then 16 and 32 bits.
fn tag_mem(n: usize) -> Mem {
    if n <= 256 {
        Mem::I8U
    } else if n <= 65536 {
        Mem::I16U
    } else {
        Mem::I32
    }
}

fn int_mem(t: IntTy) -> Mem {
    match t {
        IntTy::U8 => Mem::I8U,
        IntTy::I16 => Mem::I16S,
        IntTy::U16 => Mem::I16U,
        IntTy::I32 | IntTy::U32 => Mem::I32,
        IntTy::I64 | IntTy::U64 => Mem::I64,
    }
}

/// Parts laid out as a record: each at its alignment, in order.
fn record(
    types: &TypeTable,
    parts: &[TypeId],
    depth: usize,
    memo: &mut Memo,
    whole: TypeId,
) -> Result<(Vec<ScalarTy>, u32, u32, Vec<Shape>), LayoutError> {
    let (mut flat, mut size, mut align, mut shapes) = (Vec::new(), 0u32, 1, Vec::new());
    for &p in parts {
        let mut l = lay(types, p, depth + 1, false, memo)?;
        let at = align_up(size, l.align);
        let end = at.checked_add(l.size).filter(|e| *e <= MAX_VALUE_BYTES);
        let (Some(end), true) = (end, flat.len() + l.flat.len() <= MAX_FLAT_SLOTS) else {
            return Err(LayoutError::TooLarge(whole));
        };
        l.shape.shift(flat.len() as u32, at);
        flat.extend(l.flat);
        size = end;
        align = align.max(l.align);
        shapes.push(l.shape);
    }
    Ok((flat, align_up(size, align), align, shapes))
}

const POOL_ORDER: [ScalarTy; 4] = [ScalarTy::I32, ScalarTy::I64, ScalarTy::F32, ScalarTy::F64];

fn union(
    types: &TypeTable,
    cases: &[Case],
    depth: usize,
    memo: &mut Memo,
    whole: TypeId,
) -> Result<Layout, LayoutError> {
    let tag = tag_mem(cases.len());
    let mut laid = Vec::new();
    for c in cases {
        let parts: Vec<TypeId> = c.fields.iter().map(|f: &Field| f.ty).collect();
        laid.push(record(types, &parts, depth, memo, whole)?);
    }
    // The pool: after the tag, for each scalar type in POOL_ORDER, as many slots as the case that
    // needs most of that type.
    let mut most = [0u32; 4];
    for (flat, ..) in &laid {
        for (i, t) in POOL_ORDER.iter().enumerate() {
            most[i] = most[i].max(flat.iter().filter(|x| *x == t).count() as u32);
        }
    }
    let mut start = [0u32; 4];
    let mut flat = vec![ScalarTy::I32];
    for (i, t) in POOL_ORDER.iter().enumerate() {
        start[i] = flat.len() as u32;
        flat.extend(std::iter::repeat_n(*t, most[i] as usize));
    }
    let align = laid.iter().map(|l| l.2).fold(tag.bytes(), u32::max);
    let payload_align = laid.iter().map(|l| l.2).fold(1, u32::max);
    let payload = align_up(tag.bytes(), payload_align);
    let largest = laid.iter().map(|l| l.1).max().unwrap_or(0);
    let size = payload.checked_add(largest).filter(|s| *s <= MAX_VALUE_BYTES);
    let (Some(size), true) = (size, flat.len() <= MAX_FLAT_SLOTS) else {
        return Err(LayoutError::TooLarge(whole));
    };
    let mut shapes = Vec::new();
    for (case_flat, _, _, mut parts) in laid {
        // The k-th slot of type t in this case goes to the k-th pool slot of type t.
        let mut seen = [0u32; 4];
        let map: Vec<u32> = case_flat
            .iter()
            .map(|t| {
                let i = POOL_ORDER.iter().position(|p| p == t).unwrap_or(0);
                seen[i] += 1;
                start[i] + seen[i] - 1
            })
            .collect();
        let remap = |s: u32| map.get(s as usize).copied().unwrap_or(s);
        parts.iter_mut().for_each(|p| p.remap(&remap, payload));
        shapes.push(parts);
    }
    Ok(Layout {
        flat,
        size: align_up(size, align),
        align,
        shape: Shape::Union {
            slot: 0,
            offset: 0,
            mem: tag,
            cases: shapes,
        },
    })
}

fn lay(types: &TypeTable, ty: TypeId, depth: usize, unbox: bool, memo: &mut Memo) -> Result<Layout, LayoutError> {
    if let Some(l) = memo.get(&(ty, unbox)) {
        return Ok(l.clone());
    }
    let l = lay_uncached(types, ty, depth, unbox, memo)?;
    memo.insert((ty, unbox), l.clone());
    Ok(l)
}

fn lay_uncached(
    types: &TypeTable,
    ty: TypeId,
    depth: usize,
    unbox: bool,
    memo: &mut Memo,
) -> Result<Layout, LayoutError> {
    if depth > MAX_TYPE_DEPTH {
        return Err(LayoutError::TooDeep(ty));
    }
    let t = types.get(ty).ok_or(LayoutError::BadType(ty))?;
    if t.is_nominal() && !unbox && is_boxed(types, ty) {
        return Ok(pointer(ty));
    }
    Ok(match t {
        Ty::Int(i) => scalar(int_mem(*i)),
        Ty::Float(bench_ir::FloatTy::F64) => scalar(Mem::F64),
        Ty::Float(bench_ir::FloatTy::F32) => scalar(Mem::F32),
        Ty::Bool => scalar(Mem::I8U),
        Ty::Char => scalar(Mem::I32),
        Ty::Enum { members, .. } => scalar(tag_mem(members.len())),
        Ty::Str | Ty::Bytes | Ty::List { .. } | Ty::Map { .. } | Ty::Set { .. } => pointer(ty),
        Ty::Vec(v) => {
            let mem = match v.of {
                bench_ir::FloatTy::F64 => Mem::F64,
                bench_ir::FloatTy::F32 => Mem::F32,
            };
            let n = u32::from(v.n);
            Layout {
                flat: vec![mem.ty(); v.n as usize],
                size: n * mem.bytes(),
                align: mem.bytes(),
                shape: Shape::Fields(
                    (0..n)
                        .map(|i| Shape::Scalar {
                            slot: i,
                            offset: i * mem.bytes(),
                            mem,
                        })
                        .collect(),
                ),
            }
        }
        Ty::Tuple(items) => {
            let (flat, size, align, parts) = record(types, items, depth, memo, ty)?;
            Layout {
                flat,
                size,
                align,
                shape: Shape::Fields(parts),
            }
        }
        Ty::Record { fields, kind, .. } => {
            let parts: Vec<TypeId> = fields.iter().map(|f| f.ty).collect();
            let (mut flat, mut size, mut align, mut parts) = record(types, &parts, depth, memo, ty)?;
            if *kind == RecordKind::Param {
                // The reference after the fields: 0 for a plain record, else one more than the
                // param's place in the program's param table (`Program::params`).
                let at = align_up(size, 4);
                parts.push(Shape::Scalar {
                    slot: flat.len() as u32,
                    offset: at,
                    mem: Mem::I32,
                });
                flat.push(ScalarTy::I32);
                align = align.max(4);
                size = align_up(at + 4, align);
            }
            Layout {
                flat,
                size,
                align,
                shape: Shape::Fields(parts),
            }
        }
        Ty::Opt(inner) => {
            let mut l = lay(types, *inner, depth + 1, false, memo)?;
            let at = align_up(1, l.align);
            if flat_too_big(l.flat.len() + 1) || l.size > MAX_VALUE_BYTES {
                return Err(LayoutError::TooLarge(ty));
            }
            l.shape.shift(1, at);
            let align = l.align.max(1);
            let mut flat = vec![ScalarTy::I32];
            flat.extend(l.flat);
            Layout {
                flat,
                size: align_up(at + l.size, align),
                align,
                shape: Shape::Opt {
                    slot: 0,
                    offset: 0,
                    inner: Box::new(l.shape),
                },
            }
        }
        Ty::Union { cases, .. } | Ty::Closures { cases, .. } => union(types, cases, depth, memo, ty)?,
        Ty::Unit => Layout {
            flat: Vec::new(),
            size: 0,
            align: 1,
            shape: Shape::Fields(Vec::new()),
        },
    })
}

/// True for a nominal type that contains itself without passing through a counted block (a list,
/// string, map or set): it cannot be laid out inline, so its values are pointers to a counted box.
/// Every nominal type on such a cycle is boxed.
pub fn is_boxed(types: &TypeTable, ty: TypeId) -> bool {
    if !types.get(ty).is_some_and(Ty::is_nominal) {
        return false;
    }
    let mut seen = vec![false; types.len()];
    let mut stack = inline_children(types, ty);
    while let Some(t) = stack.pop() {
        if t == ty {
            return true;
        }
        match seen.get_mut(t.0 as usize) {
            Some(s) if !*s => *s = true,
            _ => continue,
        }
        stack.extend(inline_children(types, t));
    }
    false
}

/// The types a value of `ty` holds inline (not behind a counted block).
fn inline_children(types: &TypeTable, ty: TypeId) -> Vec<TypeId> {
    match types.get(ty) {
        Some(Ty::Tuple(_) | Ty::Opt(_) | Ty::Record { .. } | Ty::Union { .. }) | Some(Ty::Closures { .. }) => {
            types.get(ty).map(Ty::children).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// Every counted block kind a value of the `roots` can reach, in the order first met (roots in
/// order, then each kind's items or contents): the program's heap table. Deterministic.
pub fn heap_table(types: &TypeTable, roots: &[TypeId]) -> Result<Vec<Heap>, LayoutError> {
    let mut out: Vec<Heap> = Vec::new();
    let mut index: BTreeMap<TypeId, usize> = BTreeMap::new();
    let mut queue: Vec<TypeId> = Vec::new();
    for &r in roots {
        pointers_of(&layout(types, r)?.shape, &mut queue);
    }
    let mut next = 0;
    while next < queue.len() {
        let ty = queue[next];
        next += 1;
        if index.contains_key(&ty) {
            continue;
        }
        let kind = match types.get(ty).ok_or(LayoutError::BadType(ty))? {
            Ty::Str => HeapKind::Str,
            Ty::Bytes => HeapKind::List {
                items_at: 12,
                stride: 1,
                item: Shape::Scalar {
                    slot: 0,
                    offset: 0,
                    mem: Mem::I8U,
                },
            },
            Ty::List { elem, .. } => {
                let l = layout(types, *elem)?;
                HeapKind::List {
                    items_at: align_up(12, l.align),
                    stride: l.size,
                    item: l.shape,
                }
            }
            Ty::Map { key, val, .. } => {
                let l = entry_layout(types, *key, Some(*val))?;
                HeapKind::Map {
                    items_at: align_up(MAP_HEADER, l.align),
                    stride: l.size,
                    entry: l.shape,
                }
            }
            Ty::Set { elem } => {
                let l = entry_layout(types, *elem, None)?;
                HeapKind::Map {
                    items_at: align_up(MAP_HEADER, l.align),
                    stride: l.size,
                    entry: l.shape,
                }
            }
            _ => {
                let l = box_contents(types, ty)?;
                HeapKind::Box {
                    at: align_up(4, l.align),
                    size: l.size,
                    value: l.shape,
                }
            }
        };
        match &kind {
            HeapKind::List { item, .. } => pointers_of(item, &mut queue),
            HeapKind::Box { value, .. } => pointers_of(value, &mut queue),
            HeapKind::Map { entry, .. } => pointers_of(entry, &mut queue),
            HeapKind::Str => {}
        }
        index.insert(ty, out.len());
        out.push(Heap { ty, kind });
    }
    Ok(out)
}

/// The pointer types in a shape, in order (every union case).
pub fn pointers_of(shape: &Shape, out: &mut Vec<TypeId>) {
    match shape {
        Shape::Scalar { .. } => {}
        Shape::Pointer { ty, .. } => out.push(*ty),
        Shape::Fields(parts) => parts.iter().for_each(|p| pointers_of(p, out)),
        Shape::Opt { inner, .. } => pointers_of(inner, out),
        Shape::Union { cases, .. } => cases.iter().flatten().for_each(|p| pointers_of(p, out)),
    }
}
