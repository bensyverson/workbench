//! Places: what an assignment, a compound assignment, a changing call or an `inout` argument
//! names. Each index and key goes into a local first, in the order written, so
//! `[decide.assign-order]` (place, then value, then check and store) shows in the IR. A map
//! entry's `default:` is evaluated only when the key is missing (`[decide.map-default-lazy]`):
//! the local the place names holds the entry's present value, or else the default.

use super::R;
use super::fx::Fx;
use crate::ir::*;
use crate::types::{Ty, TypeId};
use bench_check::{IndexKind, Res};
use bench_syntax::ast::{ExprId as AExpr, ExprKind as K};
use wb_base::Span;

impl Fx<'_, '_> {
    /// The place an expression names, with its indexes and keys already in locals. A place flow
    /// proved present (`narrow_uses`) steps into its optional's payload first.
    pub fn place_of(&mut self, id: AExpr) -> R<Place> {
        let sp = self.espan(id);
        let p = self.place_of_node(id)?;
        if self.lw.narrow[self.file.0 as usize].contains(&id) {
            let t = self.place_type(&p, sp)?;
            if matches!(self.kind(t), Ty::Opt(_)) {
                return Ok(p.with(Step::Unwrap));
            }
        }
        Ok(p)
    }

    fn place_of_node(&mut self, id: AExpr) -> R<Place> {
        let sp = self.espan(id);
        let info = self.info(id)?;
        let node = &self.cfile().parsed.ast[id].kind;
        match node {
            K::Paren(i) => self.place_of(*i),
            K::Ident(_) => match &info.res {
                Res::Local(l) => Ok(Place::local(self.local_ref(*l, sp)?)),
                _ => Err(self.unsupported(sp, "a place that is not a local")),
            },
            K::Member { object, .. } => {
                let p = self.place_of(*object)?;
                match &info.res {
                    Res::Field(i) => Ok(p.with(Step::Field(*i))),
                    Res::TupleItem(i) => Ok(p.with(Step::Item(*i))),
                    Res::VecComponent(i) => Ok(p.with(Step::Comp(*i as u32))),
                    _ => Err(self.unsupported(sp, "a member that is not a field, item or component")),
                }
            }
            K::Index { object, index, default } => {
                let p = self.place_of(*object)?;
                let Res::Index(kind) = info.res else {
                    return Err(self.internal(sp, "an index the checker did not resolve"));
                };
                let (index, default) = (*index, *default);
                self.index_step(p, kind, index, default, sp)
            }
            _ => Err(self.unsupported(sp, "this expression as a place")),
        }
    }

    fn index_step(&mut self, p: Place, kind: IndexKind, index: AExpr, default: Option<AExpr>, sp: Span) -> R<Place> {
        let k = self.expr(index)?;
        self.at(sp);
        let key = self.spill_local("k", k);
        if kind != IndexKind::Map {
            return Ok(p.with(Step::Index(key)));
        }
        let mt = self.place_type(&p, sp)?;
        let Ty::Map { val, .. } = self.kind(mt) else {
            return Err(self.internal(sp, "a map index into a non-map"));
        };
        let dl = match default {
            None => {
                // A plain store: the default is never read, it only has to be a `V`.
                let ph = self.placeholder(val, sp)?;
                self.spill_local("d", ph)
            }
            Some(d) => {
                // The default is a key expression: bench-eval runs it, when the key is missing,
                // before the path to the map is bounds-checked, so the test cannot read the
                // path (`KeyMissing` never traps). A missing parent counts as a missing key.
                let bool_ = self.tys().bool_();
                let missing = self.e(bool_, ExprKind::KeyMissing { place: p.clone(), key });
                let opt_val = self.tys().opt(val);
                let key_ty = self.fb.local_ty(key);
                let v = self.cond_value(
                    missing,
                    val,
                    sp,
                    |fx| fx.arm_value(d, val),
                    |fx| {
                        // Present, so the path is in range and the read cannot trap.
                        let m = fx.e(mt, ExprKind::Read(p.clone()));
                        let kr = fx.e(key_ty, ExprKind::Local(key));
                        let got = fx.e(
                            opt_val,
                            ExprKind::Prim {
                                op: PrimOp::new("get"),
                                args: vec![m, kr],
                            },
                        );
                        Ok(Some(fx.e(val, ExprKind::Unwrap(got))))
                    },
                )?;
                self.spill_local("d", v)
            }
        };
        Ok(p.with(Step::Entry { key, default: dl }))
    }

    /// The type of the value a place names, walked from its local's type.
    pub fn place_type(&mut self, p: &Place, sp: Span) -> R<TypeId> {
        let mut t = self.fb.local_ty(p.local);
        for step in &p.path {
            t = match (step, self.kind(t)) {
                (Step::Field(i), Ty::Record { fields, .. }) => fields.get(*i as usize).map(|f| f.ty),
                (Step::Item(i), Ty::Tuple(items)) => items.get(*i as usize).copied(),
                (Step::Comp(_), Ty::Vec(v)) => Some(self.tys().float(v.of)),
                (Step::Index(_), Ty::List { elem, .. }) => Some(elem),
                (Step::Index(_), Ty::Bytes) => Some(self.tys().int(crate::types::IntTy::U8)),
                (Step::Entry { .. }, Ty::Map { val, .. }) => Some(val),
                (Step::Unwrap, Ty::Opt(inner)) => Some(inner),
                _ => None,
            }
            .ok_or_else(|| self.unsupported(sp, "a place through an optional or a type it does not step into"))?;
        }
        Ok(t)
    }
}
