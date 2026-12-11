//! The layout reader: bench-rt's canonical encoder (`binary::encode_with`) asks a
//! [`ValueReader`] what a value is at each step; this one answers from a value that lies in region
//! memory by the layout function, so a resident state is hashed where it is, with no `Val` made.
//! It answers exactly what bench-rt's `ValReader` would answer of the `Val` [`crate::codec`] reads
//! from the same bytes (the tests hold the two to each other, byte for byte): a name is a string, a
//! ranged number its base, a typed-name value the transparent union (read by its tag), a `Param`
//! record's reference slot is not a field (the hash sees the copy), a map's or set's entries and a
//! list's items are in insertion order, and a boxed value is read through its box. Nothing here
//! recurses over a value: the encoder holds the pending stack and asks one step at a time.

use crate::codec::ReadMem;
use crate::layout::{Layout, MAP_HEADER, Shape, align_up, box_contents, byte_layout, entry_layout, is_boxed, layout};
use crate::lir::Mem;
use bench_check::DeclRef;
use bench_ir::{FloatTy, IntTy, Ty, TypeId, TypeTable};
use bench_rt::binary::{Dynamic, Shape as Seq, ValueReader};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The layouts a walk of a value of one root type needs: the root's, each boxed type's contents,
/// each list's item, each map's or set's entry. Made once from the type table (a walk over the
/// types, with a visited set, so a recursive type ends), kept for every read of that type.
#[derive(Debug)]
pub struct Lays {
    root: TypeId,
    whole: Layout,
    contents: BTreeMap<TypeId, Layout>,
    items: BTreeMap<TypeId, Layout>,
    byte: Layout,
}

impl Lays {
    /// The layouts for values of `root`; `None` when a type on the way cannot be laid out.
    pub fn new(types: &TypeTable, root: TypeId) -> Option<Lays> {
        let mut l = Lays {
            root,
            whole: layout(types, root).ok()?,
            contents: BTreeMap::new(),
            items: BTreeMap::new(),
            byte: byte_layout(),
        };
        let mut seen = vec![false; types.len()];
        let mut todo = vec![root];
        while let Some(t) = todo.pop() {
            match seen.get_mut(t.0 as usize) {
                Some(s) if !*s => *s = true,
                _ => continue,
            }
            let ty = types.get(t)?;
            match ty {
                Ty::List { elem, .. } => {
                    l.items.insert(t, layout(types, *elem).ok()?);
                }
                Ty::Map { key, val, .. } => {
                    l.items.insert(t, entry_layout(types, *key, Some(*val)).ok()?);
                }
                Ty::Set { elem } => {
                    l.items.insert(t, entry_layout(types, *elem, None).ok()?);
                }
                _ => {}
            }
            if is_boxed(types, t) {
                l.contents.insert(t, box_contents(types, t).ok()?);
            }
            todo.extend(ty.children());
        }
        Some(l)
    }

    /// The root's size in memory: what a home for a value of it holds.
    pub fn size(&self) -> u32 {
        self.whole.size
    }

    /// The root type's shape.
    pub fn root_shape(&self) -> &Shape {
        &self.whole.shape
    }

    /// The root value at `at`.
    pub fn root_at<'a>(&'a self, at: u32) -> Item<'a> {
        Item {
            ty: self.root,
            shape: &self.whole.shape,
            at,
            byte: false,
        }
    }
}

/// A handle on one value: its type, the shape of the place it lies in, and the address that
/// shape's offsets count from.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
    ty: TypeId,
    shape: &'a Shape,
    at: u32,
    /// An item of `Bytes`: a `u8`, whose shape is the byte layout's.
    byte: bool,
}

/// The reader over region memory.
pub struct LayoutReader<'a> {
    pub types: &'a TypeTable,
    pub lays: &'a Lays,
    pub mem: &'a dyn ReadMem,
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

impl<'a> LayoutReader<'a> {
    fn ty(&self, v: Item<'a>) -> Option<&'a Ty> {
        self.types.get(v.ty)
    }

    /// The scalar of `v`, its bits.
    fn scalar(&self, v: Item<'a>) -> Option<u64> {
        let Shape::Scalar { offset, mem, .. } = v.shape else {
            return None;
        };
        self.mem.load(*mem, v.at.checked_add(*offset)?)
    }

    /// The block `v` points to.
    fn pointer(&self, v: Item<'a>) -> Option<u32> {
        let Shape::Pointer { offset, .. } = v.shape else {
            return None;
        };
        Some(self.mem.load(Mem::I32, v.at.checked_add(*offset)?)? as u32)
    }

    /// A record or union value: itself, or the contents of the box it points to.
    fn open(&self, v: Item<'a>) -> Option<Item<'a>> {
        if !matches!(v.shape, Shape::Pointer { .. }) {
            return Some(v);
        }
        let p = self.pointer(v)?;
        let cl = self.lays.contents.get(&v.ty)?;
        Some(Item {
            ty: v.ty,
            shape: &cl.shape,
            at: p.checked_add(align_up(4, cl.align))?,
            byte: false,
        })
    }

    fn union_parts(&self, v: Item<'a>) -> Option<(u32, &'a Shape, &'a [Shape], Item<'a>)> {
        let v = self.open(v)?;
        let Shape::Union { offset, mem, cases, .. } = v.shape else {
            return None;
        };
        let tag = self.mem.load(*mem, v.at.checked_add(*offset)?)? as u32;
        let ps = cases.get(tag as usize)?;
        Some((tag, v.shape, ps, v))
    }
}

impl<'a> ValueReader for LayoutReader<'a> {
    type Item = Item<'a>;

    fn describe(&self, v: Item<'a>) -> String {
        format!("a value of type #{} in memory at {}", v.ty.0, v.at)
    }

    fn unit(&self, v: Item<'a>) -> Option<()> {
        matches!(self.ty(v)?, Ty::Unit).then_some(())
    }

    fn optional(&self, v: Item<'a>) -> Option<Option<Item<'a>>> {
        let (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) = (self.ty(v)?, v.shape) else {
            return None;
        };
        if self.mem.load(Mem::I8U, v.at.checked_add(*offset)?)? == 0 {
            return Some(None);
        }
        Some(Some(Item {
            ty: *inner,
            shape: s,
            at: v.at,
            byte: false,
        }))
    }

    fn int(&self, v: Item<'a>) -> Option<i64> {
        if v.byte {
            return Some(self.mem.load(Mem::I8U, v.at)? as i64);
        }
        match self.ty(v)? {
            Ty::Int(t) => Some(int_of(self.scalar(v)?, *t)),
            _ => None,
        }
    }

    fn float(&self, v: Item<'a>) -> Option<f64> {
        match self.ty(v)? {
            Ty::Float(FloatTy::F64) => Some(f64::from_bits(self.scalar(v)?)),
            Ty::Float(FloatTy::F32) => Some(f64::from(f32::from_bits(self.scalar(v)? as u32))),
            _ => None,
        }
    }

    fn bool(&self, v: Item<'a>) -> Option<bool> {
        matches!(self.ty(v)?, Ty::Bool)
            .then(|| self.scalar(v))
            .flatten()
            .map(|b| b & 1 != 0)
    }

    fn char(&self, v: Item<'a>) -> Option<char> {
        match self.ty(v)? {
            Ty::Char => char::from_u32(self.scalar(v)? as u32),
            _ => None,
        }
    }

    fn string(&self, v: Item<'a>) -> Option<Cow<'_, str>> {
        if !matches!(self.ty(v)?, Ty::Str) {
            return None;
        }
        let p = self.pointer(v)?;
        let mut text = None;
        self.mem.with_block(p, 12, 1, &mut |_, b| {
            text = std::str::from_utf8(b).ok().map(str::to_string);
        })?;
        text.map(Cow::Owned)
    }

    fn bytes(&self, v: Item<'a>) -> Option<Cow<'_, [u8]>> {
        if !matches!(self.ty(v)?, Ty::Bytes) {
            return None;
        }
        let p = self.pointer(v)?;
        let mut out = None;
        self.mem.with_block(p, 12, 1, &mut |_, b| out = Some(b.to_vec()))?;
        out.map(Cow::Owned)
    }

    fn vec(&self, v: Item<'a>, n: u8) -> Option<[f64; 4]> {
        self.components(v, n, FloatTy::F64)
    }

    fn vecf(&self, v: Item<'a>, n: u8) -> Option<[f64; 4]> {
        self.components(v, n, FloatTy::F32)
    }

    fn len(&self, v: Item<'a>, shape: Seq) -> Option<usize> {
        match (shape, self.ty(v)?) {
            (Seq::Tuple, Ty::Tuple(tys)) => Some(tys.len()),
            (Seq::List, Ty::List { .. } | Ty::Bytes) | (Seq::Set, Ty::Set { .. }) | (Seq::Map, Ty::Map { .. }) => {
                let p = self.pointer(v)?;
                Some(self.mem.load(Mem::I32, p.checked_add(4)?)? as usize)
            }
            _ => None,
        }
    }

    fn item(&self, v: Item<'a>, shape: Seq, i: usize) -> Item<'a> {
        self.item_at(v, shape, i)
            .unwrap_or_else(|| unreachable!("`item` is asked of a shape `len` answered"))
    }

    fn entry(&self, v: Item<'a>, i: usize) -> (Item<'a>, Item<'a>) {
        self.entry_at(v, i)
            .unwrap_or_else(|| unreachable!("`entry` is asked of a map `len` answered"))
    }

    fn record(&self, v: Item<'a>, decl: DeclRef) -> Option<usize> {
        let v = self.open(v)?;
        match self.ty(v)? {
            Ty::Record { decl: d, fields, .. } if *d == decl => Some(fields.len()),
            _ => None,
        }
    }

    fn field(&self, v: Item<'a>, i: usize) -> Item<'a> {
        self.field_at(v, i)
            .unwrap_or_else(|| unreachable!("`field` is asked of a value `record` or `case` answered"))
    }

    fn enum_member(&self, v: Item<'a>, decl: DeclRef) -> Option<u32> {
        match self.ty(v)? {
            Ty::Enum { decl: d, .. } if *d == decl => Some(self.scalar(v)? as u32),
            _ => None,
        }
    }

    fn case(&self, v: Item<'a>, decl: DeclRef) -> Option<(u32, usize)> {
        let (tag, ..) = self.union_parts(v)?;
        match self.ty(v)? {
            Ty::Union { decl: d, cases, .. } if *d == decl => Some((tag, cases.get(tag as usize)?.fields.len())),
            _ => None,
        }
    }

    fn dynamic(&self, v: Item<'a>) -> Option<Dynamic<'_>> {
        let t = self.ty(v)?;
        if !t.is_name_value() {
            return None;
        }
        let (tag, _, ps, u) = self.union_parts(v)?;
        let Ty::Union { cases, .. } = t else { return None };
        let f = cases.get(tag as usize)?.fields.first()?;
        let item = Item {
            ty: f.ty,
            shape: ps.first()?,
            at: u.at,
            byte: false,
        };
        Some(match tag {
            0 => Dynamic::Int(self.int(item)?),
            1 => Dynamic::Float(self.float(item)?),
            2 => Dynamic::Str(self.string(item)?),
            3 => Dynamic::Bool(self.bool(item)?),
            4 => Dynamic::Char(self.char(item)?),
            _ => return None,
        })
    }
}

impl<'a> LayoutReader<'a> {
    fn components(&self, v: Item<'a>, n: u8, of: FloatTy) -> Option<[f64; 4]> {
        let (Ty::Vec(vt), Shape::Fields(parts)) = (self.ty(v)?, v.shape) else {
            return None;
        };
        if vt.n != n || vt.of != of {
            return None;
        }
        let mut a = [0.0; 4];
        for (slot, p) in a.iter_mut().zip(parts) {
            let Shape::Scalar { offset, mem, .. } = p else {
                return None;
            };
            let bits = self.mem.load(*mem, v.at.checked_add(*offset)?)?;
            *slot = if *mem == Mem::F32 {
                f64::from(f32::from_bits(bits as u32))
            } else {
                f64::from_bits(bits)
            };
        }
        Some(a)
    }

    fn item_at(&self, v: Item<'a>, shape: Seq, i: usize) -> Option<Item<'a>> {
        match (shape, self.ty(v)?) {
            (Seq::Tuple, Ty::Tuple(tys)) => {
                let Shape::Fields(parts) = v.shape else { return None };
                Some(Item {
                    ty: *tys.get(i)?,
                    shape: parts.get(i)?,
                    at: v.at,
                    byte: false,
                })
            }
            (Seq::List, Ty::Bytes) => Some(Item {
                ty: v.ty,
                shape: &self.lays.byte.shape,
                at: self.pointer(v)?.checked_add(12)?.checked_add(i as u32)?,
                byte: true,
            }),
            (Seq::List, Ty::List { elem, .. }) => {
                let l = self.lays.items.get(&v.ty)?;
                let at = self.pointer(v)?.checked_add(align_up(12, l.align))?;
                Some(Item {
                    ty: *elem,
                    shape: &l.shape,
                    at: at.checked_add((i as u32).checked_mul(l.size)?)?,
                    byte: false,
                })
            }
            (Seq::Set, Ty::Set { elem }) => {
                let l = self.lays.items.get(&v.ty)?;
                let at = self.pointer(v)?.checked_add(align_up(MAP_HEADER, l.align))?;
                Some(Item {
                    ty: *elem,
                    shape: &l.shape,
                    at: at.checked_add((i as u32).checked_mul(l.size)?)?,
                    byte: false,
                })
            }
            _ => None,
        }
    }

    fn entry_at(&self, v: Item<'a>, i: usize) -> Option<(Item<'a>, Item<'a>)> {
        let Ty::Map { key, val, .. } = self.ty(v)? else {
            return None;
        };
        let l = self.lays.items.get(&v.ty)?;
        let Shape::Fields(parts) = &l.shape else { return None };
        let base = self.pointer(v)?.checked_add(align_up(MAP_HEADER, l.align))?;
        let at = base.checked_add((i as u32).checked_mul(l.size)?)?;
        Some((
            Item {
                ty: *key,
                shape: parts.first()?,
                at,
                byte: false,
            },
            Item {
                ty: *val,
                shape: parts.get(1)?,
                at,
                byte: false,
            },
        ))
    }

    fn field_at(&self, v: Item<'a>, i: usize) -> Option<Item<'a>> {
        let v = self.open(v)?;
        match (self.ty(v)?, v.shape) {
            (Ty::Record { fields, .. }, Shape::Fields(parts)) => Some(Item {
                ty: fields.get(i)?.ty,
                shape: parts.get(i)?,
                at: v.at,
                byte: false,
            }),
            (Ty::Union { cases, .. } | Ty::Closures { cases, .. }, _) => {
                let (tag, _, ps, u) = self.union_parts(v)?;
                Some(Item {
                    ty: cases.get(tag as usize)?.fields.get(i)?.ty,
                    shape: ps.get(i)?,
                    at: u.at,
                    byte: false,
                })
            }
            _ => None,
        }
    }
}
