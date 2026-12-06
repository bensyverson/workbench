//! Boxed values: a nominal type that holds itself is one pointer to a counted box (`layout.rs`),
//! and these are the forms that go through the box. Making one allocates the box and stores the
//! flat contents; reading a field or a tag loads from it; a place walk makes each box on the path
//! unique (`place.rs`). The box's block is `[count]`, then the contents at `align_up(4, align)`.

use super::fx::{Fx, Vals};
use super::own::Ev;
use super::shape::load;
use super::{Lowerer, NotCompiled, R};
use crate::layout::{Layout, Shape, align_up, box_contents, is_boxed};
use crate::lir::{ScalarTy, Stmt};
use bench_ir::{SrcSpan, TypeId};
use std::rc::Rc;

use super::shape::store;
use crate::lir::{Const, Op, Operand};

const I32: ScalarTy = ScalarTy::I32;

impl Lowerer<'_> {
    /// Whether `ty` is a boxed (self-containing nominal) type, memoized.
    pub fn is_boxed_ty(&mut self, ty: TypeId) -> bool {
        if let Some(b) = self.boxed.get(&ty) {
            return *b;
        }
        let b = is_boxed(&self.ir.types, ty);
        self.boxed.insert(ty, b);
        b
    }

    /// The layout of a boxed type's contents (its own fields, unboxed one level), memoized.
    pub fn box_layout(&mut self, ty: TypeId, at: SrcSpan) -> R<Rc<Layout>> {
        if let Some(l) = self.box_layouts.get(&ty) {
            return Ok(l.clone());
        }
        let l = box_contents(&self.ir.types, ty).map_err(|e| NotCompiled::new(format!("type ({e:?})"), at))?;
        let l = Rc::new(l);
        self.box_layouts.insert(ty, l.clone());
        Ok(l)
    }
}

/// Where a box's contents start in its block.
pub(super) fn contents_at(l: &Layout) -> u32 {
    align_up(4, l.align)
}

impl Fx<'_, '_> {
    pub fn is_boxed_ty(&mut self, ty: TypeId) -> bool {
        self.lw.is_boxed_ty(ty)
    }

    /// The contents of the box `ptr` points at, loaded into fresh locals (the box keeps owning the
    /// pointers in them), with their layout.
    pub fn open_box(&mut self, ptr: Operand, ty: TypeId, at: SrcSpan) -> R<(Rc<Layout>, Vals)> {
        let cl = self.lw.box_layout(ty, at)?;
        let dst = self.em.locals_of(&cl.flat);
        load(&mut self.em, &cl.shape, &dst, ptr, contents_at(&cl));
        Ok((cl, dst.into_iter().map(Operand::Local).collect()))
    }

    /// A boxed union's tag, read from the box without loading the rest.
    pub fn box_tag(&mut self, ptr: Operand, ty: TypeId, at: SrcSpan) -> R<Operand> {
        let cl = self.lw.box_layout(ty, at)?;
        let Shape::Union { offset, mem, .. } = &cl.shape else {
            return self.err("case of a non-union", at);
        };
        Ok(self.em.tmp(
            I32,
            Op::Load {
                mem: *mem,
                addr: ptr,
                offset: contents_at(&cl) + offset,
            },
        ))
    }

    /// A new box (count 1) holding the owned flat `contents`: its pointer, owned.
    pub fn make_box(&mut self, ty: TypeId, contents: &[Operand], at: SrcSpan) -> R<Ev> {
        if self.lw.ir.types.is_param_record(ty) {
            return self.err("recursive Param record", at);
        }
        let cl = self.lw.box_layout(ty, at)?;
        let boxat = contents_at(&cl);
        // The kind is registered so the box can be dropped and made unique.
        self.heap_of(ty, at)?;
        let p = self.em.local(I32);
        self.em.emit(Stmt::Alloc {
            dst: p,
            size: Operand::Const(Const::I32((boxat + cl.size) as i32)),
        });
        store(&mut self.em, &cl.shape, contents, Operand::Local(p), boxat);
        Ok(Ev::owned(vec![Operand::Local(p)]))
    }
}
