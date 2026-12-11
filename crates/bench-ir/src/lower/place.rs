//! Places: what an assignment, a compound assignment, a changing call or an `inout` argument
//! names. Each index and key goes into a local first, in the order written, so
//! `[decide.assign-order]` (place, then value, then check and store) shows in the IR. A map
//! entry's `default:` is evaluated only when the key is missing (`[decide.map-default-lazy]`), and
//! stored then, so no place carries a default.

use super::R;
use super::fx::Fx;
use super::src_span;
use crate::ir::*;
use crate::types::{Ty, TypeId};
use bench_check::{IndexKind, Res};
use bench_syntax::ast::{ExprId as AExpr, ExprKind as K};
use wb_base::Span;

/// A map entry's `default:` that a place names: the key was `missing` when the place was
/// evaluated, and `default` holds `some(<the default>)` then (else `none`), to store at `place`.
pub(crate) struct Insert {
    place: Place,
    missing: LocalId,
    default: LocalId,
    val: TypeId,
}

impl Fx<'_, '_> {
    /// The place an expression names, with its indexes and keys already in locals. A place flow
    /// proved present (`narrow_uses`) steps into its optional's payload first.
    ///
    /// The place, and every default it stores, reports a trap of its walk at the span of the
    /// place as written (a parenthesis left out), where bench-eval reports it.
    pub fn place_of(&mut self, id: AExpr) -> R<Place> {
        let first = self.inserts.len();
        let p = self.place_at(id)?;
        if let Some(span) = p.span {
            for i in &mut self.inserts[first..] {
                i.place.span = Some(span);
            }
        }
        Ok(p)
    }

    fn place_at(&mut self, id: AExpr) -> R<Place> {
        let sp = self.espan(id);
        let p = self.place_of_node(id)?;
        if self.narrowed(id) {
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
        let at = src_span(self.file, sp);
        match node {
            K::Paren(i) => self.place_at(*i),
            K::Ident(_) => match &info.res {
                Res::Local(l) => Ok(Place::local(self.local_ref(*l, sp)?).at(at)),
                _ => Err(self.unsupported(sp, "a place that is not a local")),
            },
            K::Member { object, .. } => {
                let p = self.place_at(*object)?.at(at);
                match &info.res {
                    Res::Field(i) => Ok(p.with(Step::Field(*i))),
                    Res::TupleItem(i) => Ok(p.with(Step::Item(*i))),
                    Res::VecComponent(i) => Ok(p.with(Step::Comp(*i as u32))),
                    _ => Err(self.unsupported(sp, "a member that is not a field, item or component")),
                }
            }
            K::Index { object, index, default } => {
                let p = self.place_at(*object)?.at(at);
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
        if kind != IndexKind::Map {
            let key = self.spill_local("k", k);
            return Ok(p.with(Step::Index(key)));
        }
        let mt = self.place_type(&p, sp)?;
        let Ty::Map { key: key_ty, val, .. } = self.kind(mt) else {
            return Err(self.internal(sp, "a map index into a non-map"));
        };
        // The checker wraps a `T` given to a `T?` key; the local holds the key as the map has it.
        let k = self.coerce(k, key_ty);
        self.at(sp);
        let key = self.spill_local("k", k);
        let entry = p.clone().with(Step::Entry(key));
        let Some(d) = default else {
            // A plain store: the entry is overwritten, never read.
            return Ok(entry);
        };
        // The default is a key expression: bench-eval runs it, when the key is missing, before
        // the path to the map is bounds-checked, so the test cannot read the path (`KeyMissing`
        // never traps; a missing parent counts as a missing key). The place that follows names a
        // plain entry; the default is stored where the operation runs (`flush_inserts`), after
        // the arguments and the value, as bench-eval adds the key.
        let bool_ = self.tys().bool_();
        let test = self.e(bool_, ExprKind::KeyMissing { place: p.clone(), key });
        let missing = self.spill_local("miss", test);
        let opt_val = self.tys().opt(val);
        let cond = self.e(bool_, ExprKind::Local(missing));
        let held = self.cond_value(
            cond,
            opt_val,
            sp,
            |fx| Ok(fx.arm_value(d, val)?.map(|v| fx.e(opt_val, ExprKind::Wrap(v)))),
            |fx| Ok(Some(fx.e(opt_val, ExprKind::None))),
        )?;
        let default = match self.fb.get_expr(held).kind {
            ExprKind::Local(l) => l,
            _ => self.spill_local("d", held),
        };
        self.inserts.push(Insert {
            place: entry.clone(),
            missing,
            default,
            val,
        });
        Ok(entry)
    }

    /// Lowers the places `f` names, with the defaults they would store: `f` runs the place, then
    /// whatever is evaluated before the operation; the caller calls `flush_inserts` last.
    pub fn with_inserts<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<(T, Vec<Insert>)> {
        let outer = std::mem::take(&mut self.inserts);
        let r = f(self);
        let mine = std::mem::replace(&mut self.inserts, outer);
        r.map(|t| (t, mine))
    }

    /// For a compound store: the default of the place's own last entry, split off the rest. Its
    /// key is not added before the operation: the old value reads the default when the key was
    /// missing, and the store adds the key after the arithmetic, so an arithmetic trap adds and
    /// charges no key, as bench-eval's read-then-store does (`[decide.assign-order]`: the store is
    /// last). The parents' defaults are stored before the read, as bench-eval's read adds them.
    pub fn split_own_entry<'i>(
        &self,
        inserts: &'i [Insert],
        place: &Place,
    ) -> (&'i [Insert], Option<(LocalId, LocalId)>) {
        match inserts.split_last() {
            Some((last, rest)) if last.place.local == place.local && last.place.path == place.path => {
                (rest, Some((last.missing, last.default)))
            }
            _ => (inserts, None),
        }
    }

    /// The `missing` flag of an insert that has outer inserts, tested again once they are stored:
    /// an outer default that holds the key makes the inner one present, so its own default is not
    /// stored and its old value is read, as bench-eval's walk finds it.
    pub fn retest(&mut self, i: &Insert, sp: Span) -> LocalId {
        let mut parent = i.place.clone();
        let Some(Step::Entry(key)) = parent.path.pop() else {
            return i.missing;
        };
        let bool_ = self.tys().bool_();
        self.at(sp);
        let test = self.e(bool_, ExprKind::KeyMissing { place: parent, key });
        self.spill_local("miss", test)
    }

    /// Stores each default whose key was missing, outermost map first, so a push or a compound
    /// store through the place changes the entry in place.
    pub fn flush_inserts(&mut self, inserts: &[Insert], sp: Span) {
        let together = inserts.len() > 1;
        if together {
            // bench-eval charges the keys one place walk adds together, once it is walked: a
            // budget that runs out counts all of them. The stores below add them, so `hold` keeps
            // their count and `settle` charges it, at the place's span as the stores' are.
            self.bare_prim("hold", sp, inserts[0].place.span);
        }
        for (n, i) in inserts.iter().enumerate() {
            let bool_ = self.tys().bool_();
            let missing = if n == 0 { i.missing } else { self.retest(i, sp) };
            let cond = self.e(bool_, ExprKind::Local(missing));
            let opt_val = self.tys().opt(i.val);
            self.at(sp);
            let held = self.e(opt_val, ExprKind::Local(i.default));
            let v = self.e(i.val, ExprKind::Unwrap(held));
            let set = self.fb.stmt(StmtKind::Set(i.place.clone(), v));
            let then = self.fb.block(vec![set]);
            let els = self.fb.block(vec![]);
            self.emit(StmtKind::If { cond, then, els });
        }
        if together {
            self.bare_prim("settle", sp, inserts[0].place.span);
        }
    }

    fn bare_prim(&mut self, name: &str, sp: Span, at: Option<crate::span::SrcSpan>) {
        let unit = self.tys().unit();
        self.at(sp);
        // The trap is reported at the place, as the stores' are.
        if let Some(s) = at {
            self.fb.span = s;
        }
        let call = self.e(
            unit,
            ExprKind::Prim {
                op: PrimOp::new(name),
                args: Vec::new(),
            },
        );
        self.emit(StmtKind::Eval(call));
        // What follows (a changing call) is reported at its own span, not the place's.
        self.at(sp);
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
                (Step::Entry(_), Ty::Map { val, .. }) => Some(val),
                (Step::Unwrap, Ty::Opt(inner)) => Some(inner),
                _ => None,
            }
            .ok_or_else(|| self.unsupported(sp, "a place through an optional or a type it does not step into"))?;
        }
        Ok(t)
    }
}
