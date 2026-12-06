//! Live params (`[param.id]`): a `Param` record's slots are its `value` and a reference slot (0
//! for a plain record, else one more than its param's place in the param table, `layout.rs`). A
//! read of a param's constant loads the live value from the table and makes a reference; `value`
//! on a record with a nonzero reference loads the table entry it names. The host writes the table
//! before each call (`codec::write_params`).

use super::data::PARAM_STRIDE;
use super::fx::{Fx, Vals};
use super::{NotCompiled, R};
use crate::layout::Shape;
use crate::lir::{BinKind, Const, Mem, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ConstId, SrcSpan, TypeId};

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

/// Whether a value of `ty` holds a `Param` record in its slots (not behind a pointer).
pub(super) fn holds_param(types: &bench_ir::TypeTable, ty: TypeId) -> bool {
    use bench_ir::Ty;
    let mut todo = vec![ty];
    let mut seen = std::collections::HashSet::new();
    while let Some(t) = todo.pop() {
        if !seen.insert(t) {
            continue;
        }
        if types.is_param_record(t) {
            return true;
        }
        match types.get(t) {
            Some(Ty::Record { fields, .. }) => todo.extend(fields.iter().map(|f| f.ty)),
            Some(Ty::Tuple(items)) => todo.extend(items.iter().copied()),
            Some(Ty::Opt(inner)) => todo.push(*inner),
            Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => {
                todo.extend(cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)));
            }
            _ => {}
        }
    }
    false
}

impl Fx<'_, '_> {
    /// The slots of a read of the constant `c` when it is a top-level param: the param's live value
    /// from the table, and a reference to it. `None` for any other constant.
    pub fn param_const(&mut self, c: ConstId, ty: TypeId, span: SrcSpan) -> R<Option<Vals>> {
        let ir = self.lw.ir;
        let Some(i) = ir.params.iter().position(|p| p.konst == c) else {
            return Ok(None);
        };
        let Some(slot) = self.lw.out.params.get(i).copied() else {
            return Err(NotCompiled::new("param table", span));
        };
        let lay = self.lay_of(ty, span)?;
        let Shape::Fields(parts) = &lay.shape else {
            return Err(NotCompiled::new("param record", span));
        };
        let (Some(Shape::Scalar { slot: vs, .. }), Some(Shape::Scalar { slot: rs, .. })) =
            (parts.first(), parts.last())
        else {
            return Err(NotCompiled::new("param record", span));
        };
        let mut out = super::shape::zeros(&lay.flat);
        out[*vs as usize] = self.em.tmp(
            slot.mem.ty(),
            Op::Load {
                mem: slot.mem,
                addr: c32(slot.at as i32),
                offset: 0,
            },
        );
        out[*rs as usize] = c32(i as i32 + 1);
        Ok(Some(out))
    }

    /// `value` of a `Param` record whose value slot holds `value` and reference slot `r`: the
    /// table entry `r` names when it is nonzero, else `value` (a plain record).
    pub fn param_value(&mut self, value: Operand, r: Operand, mem: Mem) -> Operand {
        let Some(base) = self.lw.out.params.first().map(|p| p.at) else {
            return value;
        };
        let ty: ScalarTy = mem.ty();
        let dst = self.em.local(ty);
        self.em.set(dst, Op::Move(value));
        self.em.open();
        let off = self.em.tmp(
            ScalarTy::I32,
            Op::Bin(BinKind::Mul, ScalarTy::I32, r, c32(PARAM_STRIDE as i32)),
        );
        let addr = self.em.tmp(
            ScalarTy::I32,
            Op::Bin(
                BinKind::Add,
                ScalarTy::I32,
                off,
                c32(base.wrapping_sub(PARAM_STRIDE) as i32),
            ),
        );
        self.em.set(dst, Op::Load { mem, addr, offset: 0 });
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: r,
            then,
            els: None,
        });
        Operand::Local(dst)
    }

    /// The slots of field `i` of a record of type `ty` held in `vals` (its whole flat slots), with
    /// `value` of a `Param` record read through its reference. `None` when `ty` is no `Param` record.
    pub fn param_field(&mut self, ty: TypeId, vals: &[Operand], i: u32, span: SrcSpan) -> R<Option<Vals>> {
        if !self.lw.ir.types.is_param_record(ty) {
            return Ok(None);
        }
        let lay = self.lay_of(ty, span)?;
        let Shape::Fields(parts) = &lay.shape else {
            return Err(NotCompiled::new("param record", span));
        };
        let (Some(Shape::Scalar { slot: vs, mem, .. }), Some(Shape::Scalar { slot: rs, .. }), 0) =
            (parts.first(), parts.last(), i)
        else {
            return Err(NotCompiled::new("param field", span));
        };
        let (Some(v), Some(r)) = (vals.get(*vs as usize), vals.get(*rs as usize)) else {
            return Err(NotCompiled::new("param field", span));
        };
        Ok(Some(vec![self.param_value(*v, *r, *mem)]))
    }
}
