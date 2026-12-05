//! Derived fields: `out <port> = <a>.<b>` (`[port.out-path]`) is a read-only field of the state
//! record whose value is the path's. bench-eval keeps its stored slot equal to the path's value
//! (`Rec::refresh`: at making, after every write through a place, after `with`), so a record that
//! is shown, compared, hashed or returned carries it. The IR has no hidden rule for that:
//! lowering writes the slot out in plain nodes, and a read of the field is an ordinary `Field`.
//!
//! - **Making** (`make`, `with`): the slot's expression is the path read from the made fields.
//!   Each field is bound to a local first, in evaluation order, so the path reads what the record
//!   holds and nothing runs twice.
//! - **Writing**: after a `Set`, a `Change` or a call that takes the place `inout`, a `Set` for
//!   each derived field of each record the place passes through (and of the place's own record),
//!   deepest first, as bench-eval's `refresh_along` does. Those stores charge nothing: the keys
//!   they walk exist, and steps and depth are charged by calls only.

use super::R;
use super::fx::Fx;
use crate::ir::*;
use crate::types::{Ty, TypeId};
use wb_base::Span;

/// A record type's derived fields: the field's index and the path of field indexes it reads.
pub(crate) type Derived = Vec<(u32, Vec<u32>)>;

impl Fx<'_, '_> {
    /// The derived fields of a record type (none for most).
    pub fn derived_of(&self, t: TypeId) -> Option<Derived> {
        if self.lw.derived.is_empty() {
            return None;
        }
        self.lw.derived.get(&t).cloned()
    }

    /// `base.<path>`: a chain of field reads, each typed by the record it reads from.
    pub fn field_chain(&mut self, base: ExprId, path: &[u32]) -> R<ExprId> {
        let mut cur = base;
        for &p in path {
            let ft = match self.kind(self.ety(cur)) {
                Ty::Record { fields, .. } => fields.get(p as usize).map(|f| f.ty),
                _ => None,
            };
            let Some(ft) = ft else {
                return Err(self.internal(Span::new(0, 0), "a derived path through a type that is not a record"));
            };
            cur = self.e(ft, ExprKind::Field(cur, p));
        }
        Ok(cur)
    }

    /// The fields of a record being made, each derived one given the path's value. `fields` holds
    /// every stored field (`None` at a derived index), all locals or simple: the caller bound them,
    /// in evaluation order.
    pub fn fill_derived(&mut self, derived: &Derived, mut fields: Vec<Option<ExprId>>) -> R<Vec<ExprId>> {
        for (i, path) in derived {
            let Some(&first) = path.first() else { continue };
            let Some(held) = fields.get(first as usize).copied().flatten() else {
                return Err(self.internal(Span::new(0, 0), "a derived path that starts at no stored field"));
            };
            let ty = self.ety(held);
            let (l, keep) = match self.fb.get_expr(held).kind {
                ExprKind::Local(l) => (l, held),
                _ => {
                    let l = self.spill_local("f", held);
                    (l, self.e(ty, ExprKind::Local(l)))
                }
            };
            fields[first as usize] = Some(keep);
            let base = self.e(ty, ExprKind::Local(l));
            fields[*i as usize] = Some(self.field_chain(base, &path[1..])?);
        }
        let mut out = Vec::new();
        for f in fields {
            let Some(e) = f else {
                return Err(self.internal(Span::new(0, 0), "a record field with no value"));
            };
            out.push(e);
        }
        Ok(out)
    }

    /// The `Set`s that refresh every derived field of the records `place` passes through,
    /// deepest first. A place that crosses none gives nothing.
    pub fn refresh(&mut self, place: &Place, sp: Span) -> R<()> {
        if self.lw.derived.is_empty() {
            return Ok(());
        }
        for k in (0..=place.path.len()).rev() {
            let mut prefix = place.clone();
            prefix.path.truncate(k);
            let t = self.place_type(&prefix, sp)?;
            let Some(derived) = self.derived_of(t) else { continue };
            for (i, path) in derived {
                let mut from = prefix.clone();
                from.path.extend(path.iter().map(|p| Step::Field(*p)));
                let ft = self.place_type(&from, sp)?;
                self.at(sp);
                let v = self.e(ft, ExprKind::Read(from));
                let to = prefix.clone().with(Step::Field(i));
                self.emit(StmtKind::Set(to, v));
            }
        }
        Ok(())
    }

    /// `refresh` for each of `places`, in order.
    pub fn refresh_all(&mut self, places: &[Place], sp: Span) -> R<()> {
        for p in places {
            self.refresh(p, sp)?;
        }
        Ok(())
    }

    /// The places of the `inout` arguments a call takes, when any of them needs a refresh.
    pub fn refresh_places(&self, args: &[Arg]) -> Vec<Place> {
        if self.lw.derived.is_empty() {
            return Vec::new();
        }
        args.iter()
            .filter_map(|a| match a {
                Arg::Place(p) => Some(p.clone()),
                Arg::Value(_) => None,
            })
            .collect()
    }

    /// The statements `refresh` would emit for `places`, built apart (a `TryCall` holds a copy in
    /// each of its arms).
    pub fn refresh_stmts(&mut self, places: &[Place], sp: Span) -> R<Vec<StmtId>> {
        let ((), stmts) = self.capture(|fx| fx.refresh_all(places, sp))?;
        Ok(stmts)
    }
}
