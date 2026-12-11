//! Constants of a heap type: immortal blocks (count 0) in the program's data image, which a
//! backend places at `region::DATA_BASE`. A pointer to one is an absolute address, so a constant is
//! an operand like any other, and `dup` and `drop` leave it alone.

use super::{Lowerer, NotCompiled, R};
use crate::layout::{Shape, align_up};
use crate::lir::{HeapId, Mem, ParamCopy, ParamSlot};
use bench_ir::{SrcSpan, Ty, TypeId, Value};

/// The bytes of one param's entry in the param table: room for any `value` form (`f64`, `i32`).
pub(crate) const PARAM_STRIDE: u32 = 8;

impl Lowerer<'_> {
    /// The constant string `s` in the image (an immortal block, made once per text): its address.
    pub fn str_data(&mut self, s: &str) -> Option<u32> {
        if let Some(a) = self.strings.get(s) {
            return Some(*a);
        }
        let at = self.data_alloc(12 + s.len() as u32);
        self.put(at + 4, Mem::I32, s.len() as u64);
        self.put(at + 8, Mem::I32, s.chars().count() as u64);
        self.out.data[at as usize + 12..at as usize + 12 + s.len()].copy_from_slice(s.as_bytes());
        let addr = self.data_base + at;
        self.strings.insert(s.to_string(), addr);
        Some(addr)
    }

    /// The program's `String` type (a lowering that makes a string has one in its table).
    pub fn str_type(&self, at: SrcSpan) -> R<TypeId> {
        (0..self.ir.types.len() as u32)
            .map(TypeId)
            .find(|t| matches!(self.ir.types.get(*t), Some(Ty::Str)))
            .ok_or_else(|| NotCompiled::new("a text in a program with no String", at))
    }

    /// The heap kind of a pointer type (a string, a list or a box), registered on first use.
    pub fn heap_id(&mut self, ty: TypeId, at: SrcSpan) -> R<HeapId> {
        if let Some(i) = self.heap_types.iter().position(|t| *t == ty) {
            return Ok(HeapId(i as u32));
        }
        let boxed = crate::layout::is_boxed(&self.ir.types, ty);
        if !boxed
            && !matches!(
                self.ir.types.get(ty),
                Some(Ty::Str | Ty::List { .. } | Ty::Bytes | Ty::Map { .. } | Ty::Set { .. })
            )
        {
            return Err(NotCompiled::new("heap kind", at));
        }
        self.heap_types.push(ty);
        Ok(HeapId(self.heap_types.len() as u32 - 1))
    }

    pub(super) fn data_alloc(&mut self, size: u32) -> u32 {
        let at = align_up(self.out.data.len() as u32, 16);
        self.out.data.resize((at + size) as usize, 0);
        at
    }

    fn put(&mut self, at: u32, mem: Mem, bits: u64) {
        let n = mem.bytes() as usize;
        let at = at as usize;
        self.out.data[at..at + n].copy_from_slice(&bits.to_le_bytes()[..n]);
    }

    /// The absolute address of an immortal block holding `v` (a string or a list) of type `ty`.
    pub fn data_block(&mut self, ty: TypeId, v: &Value) -> Option<u32> {
        let ir = self.ir;
        match (ir.types.get(ty)?, v) {
            (Ty::Str, Value::Str(s)) => self.str_data(s),
            (Ty::List { elem, .. }, Value::List(xs)) => {
                let l = crate::layout::layout(&ir.types, *elem).ok()?;
                let items_at = align_up(12, l.align);
                let n = xs.len() as u32;
                let at = self.data_alloc(items_at + n * l.size);
                self.put(at + 4, Mem::I32, u64::from(n));
                self.put(at + 8, Mem::I32, u64::from(n));
                for (i, x) in xs.iter().enumerate() {
                    self.put_value(*elem, &l.shape, x, at + items_at + i as u32 * l.size)?;
                }
                Some(self.data_base + at)
            }
            (Ty::Bytes, Value::Bytes(bs)) => {
                let n = bs.len() as u32;
                let at = self.data_alloc(12 + n);
                self.put(at + 4, Mem::I32, u64::from(n));
                self.put(at + 8, Mem::I32, u64::from(n));
                self.out.data[at as usize + 12..at as usize + 12 + bs.len()].copy_from_slice(bs);
                Some(self.data_base + at)
            }
            (Ty::Map { key, val, .. }, Value::Map(es)) => {
                let l = crate::layout::entry_layout(&ir.types, *key, Some(*val)).ok()?;
                let Shape::Fields(parts) = &l.shape else { return None };
                let items_at = align_up(crate::layout::MAP_HEADER, l.align);
                let n = es.len() as u32;
                let at = self.data_alloc(items_at + n * l.size);
                self.put(at + 4, Mem::I32, u64::from(n));
                self.put(at + 8, Mem::I32, u64::from(n));
                for (i, (k, x)) in es.iter().enumerate() {
                    let e = at + items_at + i as u32 * l.size;
                    self.put_value(*key, parts.first()?, k, e)?;
                    self.put_value(*val, parts.get(1)?, x, e)?;
                }
                Some(self.data_base + at)
            }
            (Ty::Set { elem }, Value::Set(xs)) => {
                let l = crate::layout::entry_layout(&ir.types, *elem, None).ok()?;
                let items_at = align_up(crate::layout::MAP_HEADER, l.align);
                let n = xs.len() as u32;
                let at = self.data_alloc(items_at + n * l.size);
                self.put(at + 4, Mem::I32, u64::from(n));
                self.put(at + 8, Mem::I32, u64::from(n));
                for (i, x) in xs.iter().enumerate() {
                    self.put_value(*elem, &l.shape, x, at + items_at + i as u32 * l.size)?;
                }
                Some(self.data_base + at)
            }
            (_, v) if self.is_boxed_ty(ty) => {
                let cl = crate::layout::box_contents(&ir.types, ty).ok()?;
                let boxat = align_up(4, cl.align);
                let at = self.data_alloc(boxat + cl.size);
                self.put_value(ty, &cl.shape, v, at + boxat)?;
                Some(self.data_base + at)
            }
            _ => None,
        }
    }

    /// The param table (`lir::Program::params`): [`PARAM_STRIDE`] bytes per param of the IR program,
    /// in its order, in one block of the image, each holding the param's build-time value until the
    /// host writes the live one. A value is found from a reference's slot `r` at
    /// `table + (r - 1) * PARAM_STRIDE`.
    pub fn param_table(&mut self) -> R<()> {
        let ir = self.ir;
        if ir.params.is_empty() {
            return Ok(());
        }
        let span = super::none_span();
        let at = self.data_alloc(ir.params.len() as u32 * PARAM_STRIDE);
        for (i, p) in ir.params.iter().enumerate() {
            let Some(k) = ir.consts.get(p.konst.index()) else {
                return Err(NotCompiled::new("param constant", span));
            };
            let lay = self.lay(k.ty, span)?;
            let (Shape::Fields(parts), Some(Ty::Record { fields, .. })) = (&lay.shape, ir.types.get(k.ty)) else {
                return Err(NotCompiled::new("param record", span));
            };
            let (Some(Shape::Scalar { mem, .. }), Some(f)) = (parts.first(), fields.first()) else {
                return Err(NotCompiled::new("param record", span));
            };
            let entry = at + i as u32 * PARAM_STRIDE;
            if let Some(Value::Record(xs)) = &k.value
                && let Some(x) = xs.first()
            {
                let one = Shape::Scalar {
                    slot: 0,
                    offset: 0,
                    mem: *mem,
                };
                self.put_value(f.ty, &one, x, entry)
                    .ok_or_else(|| NotCompiled::new("param value", span))?;
            }
            let n = mem.bytes() as usize;
            let mut bits = [0u8; 8];
            bits[..n].copy_from_slice(&self.out.data[entry as usize..entry as usize + n]);
            self.out.params.push(ParamSlot {
                id: p.id,
                ty: k.ty,
                at: self.data_base + entry,
                mem: *mem,
                build: u64::from_le_bytes(bits),
            });
        }
        Ok(())
    }

    /// What a reference's slot holds for the param `id`: one more than its place in the table.
    pub fn param_ref(&self, id: bench_rt::ParamId) -> Option<u32> {
        self.out.params.iter().position(|p| p.id == id).map(|i| i as u32 + 1)
    }

    /// Writes `v` of type `ty` into the image at `at` by `shape` (offsets relative to `at`).
    fn put_value(&mut self, ty: TypeId, shape: &Shape, v: &Value, at: u32) -> Option<()> {
        let ir = self.ir;
        match (ir.types.get(ty)?, shape, v) {
            (Ty::Unit, _, _) => Some(()),
            // A param reference: its copy, then its slot.
            (Ty::Record { .. }, Shape::Fields(parts), Value::Param(id, x)) => {
                self.put_value(ty, shape, x, at)?;
                let Some(Shape::Scalar { offset, mem, .. }) = parts.last() else {
                    return None;
                };
                let r = self.param_ref(*id)?;
                self.put(at + offset, *mem, u64::from(r));
                let Some(Shape::Scalar { offset: v, mem, .. }) = parts.first() else {
                    return None;
                };
                self.out.param_copies.push(ParamCopy {
                    param: r - 1,
                    at: self.data_base + at + v,
                    mem: *mem,
                });
                Some(())
            }
            (Ty::Vec(vt), Shape::Fields(parts), Value::Vec(xs)) => {
                for (p, x) in parts.iter().zip(xs) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return None;
                    };
                    let bits = match vt.of {
                        bench_ir::FloatTy::F64 => x.to_bits(),
                        bench_ir::FloatTy::F32 => u64::from((*x as f32).to_bits()),
                    };
                    self.put(at + offset, *mem, bits);
                }
                Some(())
            }
            (Ty::Tuple(tys), Shape::Fields(parts), Value::Tuple(vs)) => tys
                .iter()
                .zip(parts)
                .zip(vs)
                .try_for_each(|((t, p), x)| self.put_value(*t, p, x, at)),
            (Ty::Record { fields, .. }, Shape::Fields(parts), Value::Record(vs)) => fields
                .iter()
                .zip(parts)
                .zip(vs)
                .try_for_each(|((f, p), x)| self.put_value(f.ty, p, x, at)),
            (Ty::Opt(_), Shape::Opt { offset, .. }, Value::None) => {
                self.put(at + offset, Mem::I8U, 0);
                Some(())
            }
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }, Value::Some(x)) => {
                self.put(at + offset, Mem::I8U, 1);
                self.put_value(*inner, s, x, at)
            }
            (
                Ty::Union { cases, .. } | Ty::Closures { cases, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
                Value::Case(i, vs),
            ) => {
                self.put(at + offset, *mem, u64::from(*i));
                let case = cases.get(*i as usize)?;
                case.fields
                    .iter()
                    .zip(shapes.get(*i as usize)?)
                    .zip(vs)
                    .try_for_each(|((f, p), x)| self.put_value(f.ty, p, x, at))
            }
            (_, Shape::Pointer { offset, .. }, v) => {
                let a = self.data_block(ty, v)?;
                self.put(at + offset, Mem::I32, u64::from(a));
                Some(())
            }
            (t, Shape::Scalar { offset, mem, .. }, v) => {
                self.put(at + offset, *mem, scalar_bits(t, v)?);
                Some(())
            }
            _ => None,
        }
    }
}

/// The bits of the scalar `v` of type `t` as the image holds them (before they are cut to the
/// memory form's width).
pub(crate) fn scalar_bits(t: &Ty, v: &Value) -> Option<u64> {
    Some(match (t, v) {
        (Ty::Bool, Value::Bool(b)) => u64::from(*b),
        (Ty::Int(_), Value::Int(i)) => *i as u64,
        (Ty::Char, Value::Char(c)) => u64::from(*c as u32),
        (Ty::Enum { .. }, Value::Enum(i)) => u64::from(*i),
        (Ty::Float(bench_ir::FloatTy::F64), Value::F64(x)) => x.to_bits(),
        (Ty::Float(bench_ir::FloatTy::F32), Value::F32(x)) => u64::from(x.to_bits()),
        (Ty::Float(bench_ir::FloatTy::F32), Value::F64(x)) => u64::from((*x as f32).to_bits()),
        _ => return None,
    })
}
