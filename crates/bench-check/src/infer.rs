//! Matching a generic signature against argument types (`[gen.inference]`, `[decide.inference]`).

use crate::cx::Cx;
use crate::ty::*;

/// What each type parameter of one call has been inferred as so far.
#[derive(Default, Clone)]
pub(crate) struct Subst {
    binds: Vec<(TyId, Option<TyId>)>,
    /// An argument did not match: what is still unbound is that mistake's doing, not a second one.
    pub mismatched: bool,
    /// A parameter that met a per-entry type: another argument may fix it, else it stays that type.
    entry_met: Vec<(TyId, TyId)>,
}

impl Subst {
    pub fn new(params: &[TyId]) -> Subst {
        Subst {
            binds: params.iter().map(|p| (*p, None)).collect(),
            mismatched: false,
            entry_met: Vec::new(),
        }
    }
    /// Binds each parameter only a per-entry type met to that type, when nothing else fixed it.
    pub fn settle_entries(&mut self) {
        for (p, e) in std::mem::take(&mut self.entry_met) {
            if self.get(p).is_none() {
                self.set(p, e);
            }
        }
    }
    pub fn get(&self, p: TyId) -> Option<TyId> {
        self.binds.iter().find(|(q, _)| *q == p).and_then(|(_, t)| *t)
    }
    pub fn set(&mut self, p: TyId, t: TyId) {
        if let Some(b) = self.binds.iter_mut().find(|(q, _)| *q == p) {
            b.1 = Some(t);
        }
    }
    pub fn owns(&self, p: TyId) -> bool {
        self.binds.iter().any(|(q, _)| *q == p)
    }
    pub fn first_unbound(&self) -> Option<TyId> {
        self.binds.iter().find(|(_, t)| t.is_none()).map(|(p, _)| *p)
    }
    pub fn args(&self) -> Vec<TyId> {
        self.binds.iter().map(|(_, t)| t.unwrap_or(ERROR)).collect()
    }
}

impl Cx<'_> {
    /// `p` with every bound parameter replaced. `nested` is set when that would make an
    /// optional of an optional.
    pub fn apply(&mut self, s: &Subst, p: TyId, nested: &mut bool) -> TyId {
        if !self.sema.types.has_param(p) {
            return p;
        }
        let k = self.sema.types.kind(p).clone();
        match k {
            TyKind::Param(_) => s.get(p).unwrap_or(p),
            TyKind::TypedName(d, x) => {
                let x = self.apply(s, x, nested);
                self.sema.types.intern(TyKind::TypedName(d, x))
            }
            TyKind::Handle(Handle::Field(Some(x))) => {
                let x = self.apply(s, x, nested);
                self.sema.types.intern(TyKind::Handle(Handle::Field(Some(x))))
            }
            TyKind::Path(x) => {
                let x = self.apply(s, x, nested);
                self.sema.types.intern(TyKind::Path(x))
            }
            TyKind::Control(x) => {
                let x = self.apply(s, x, nested);
                self.sema.types.intern(TyKind::Control(x))
            }
            TyKind::RecordOf(d, x) => {
                let x = self.apply(s, x, nested);
                self.sema.types.intern(TyKind::RecordOf(d, x))
            }
            TyKind::Optional(i) => {
                let i = self.apply(s, i, nested);
                match self.sema.types.optional(i) {
                    Some(o) => o,
                    None => {
                        *nested = true;
                        ERROR
                    }
                }
            }
            TyKind::List { elem, max } => {
                let e = self.apply(s, elem, nested);
                self.sema.types.intern(TyKind::List { elem: e, max })
            }
            TyKind::Set(e) => {
                let e = self.apply(s, e, nested);
                self.sema.types.set(e)
            }
            TyKind::Map(a, b, max) => {
                let a = self.apply(s, a, nested);
                let b = self.apply(s, b, nested);
                self.sema.types.map_max(a, b, max)
            }
            TyKind::Tuple(items) => {
                let v: Vec<TyId> = items.iter().map(|i| self.apply(s, *i, nested)).collect();
                self.sema.types.tuple(v)
            }
            TyKind::Func {
                params,
                ret,
                fails,
                gpu,
            } => {
                let ps: Vec<TyId> = params.iter().map(|i| self.apply(s, *i, nested)).collect();
                let r = self.apply(s, ret, nested);
                let f = match fails {
                    Fails::Of(e) => Fails::Of(self.apply(s, e, nested)),
                    f => f,
                };
                self.sema.types.func_gpu(ps, r, f, gpu)
            }
            _ => p,
        }
    }

    /// `p` with the substitution applied, or `None` while a parameter is still unbound.
    pub fn ground(&mut self, s: &Subst, p: TyId) -> Option<TyId> {
        let mut nested = false;
        let t = self.apply(s, p, &mut nested);
        if nested || self.has_free_param(t) {
            None
        } else {
            Some(t)
        }
    }

    /// Matches a parameter type `p` (which may mention the call's type parameters) with an
    /// argument's type `a`, binding the parameters. `false` when they cannot match. Only the
    /// argument itself may widen (a `T` for a bound `T?`); inside a list, map, set, tuple or a
    /// function type the types must be the same, as `assignable` holds them.
    pub fn unify(&mut self, p: TyId, a: TyId, s: &mut Subst) -> bool {
        self.unify_in(p, a, s, false)
    }

    fn unify_in(&mut self, p: TyId, a: TyId, s: &mut Subst, strict: bool) -> bool {
        if p == a || a == ERROR || a == NEVER || p == ERROR {
            return true;
        }
        if !self.sema.types.has_param(p) {
            return if strict { false } else { self.assignable(a, p) };
        }
        let pk = self.sema.types.kind(p).clone();
        let ak = self.sema.types.kind(a).clone();
        match (pk, ak) {
            // A function's `<T>` meets an alias's per-entry `<T>` at the read, not here
            // (`[typed.generic-alias]`): another argument fixes it.
            (TyKind::Param(_), TyKind::Entry(_)) => {
                if s.owns(p) {
                    s.entry_met.push((p, a));
                    true
                } else {
                    false
                }
            }
            (TyKind::TypedName(d, x), TyKind::TypedName(e, y)) => d == e && self.unify_in(x, y, s, true),
            (TyKind::Handle(Handle::Field(Some(x))), TyKind::Handle(Handle::Field(Some(y)))) => {
                self.unify_in(x, y, s, true)
            }
            (TyKind::Param(_), _) => {
                if !s.owns(p) {
                    return false;
                }
                match s.get(p) {
                    Some(b) if strict => a == b,
                    Some(b) => self.assignable(a, b),
                    // `()` is no value, so no type parameter stands for it.
                    None if a == UNIT => false,
                    None => {
                        s.set(p, a);
                        true
                    }
                }
            }
            (TyKind::Path(x), TyKind::Path(y)) | (TyKind::Control(x), TyKind::Control(y)) => {
                self.unify_in(x, y, s, true)
            }
            (TyKind::RecordOf(d, x), TyKind::RecordOf(e, y)) => d == e && self.unify_in(x, y, s, true),
            (TyKind::Optional(q), TyKind::Optional(r)) => self.unify_in(q, r, s, strict),
            (TyKind::Optional(q), _) => !strict && self.unify_in(q, a, s, strict),
            (TyKind::List { elem: pe, max: pm }, TyKind::List { elem: ae, max: am }) => {
                let fits = match (pm, am) {
                    (None, _) => true,
                    (Some(k), Some(m)) => m <= k,
                    (Some(_), None) => false,
                };
                fits && self.unify_in(pe, ae, s, true)
            }
            (TyKind::List { elem: pe, max: None }, TyKind::Bytes) => self.unify_in(pe, U8, s, true),
            (TyKind::Set(pe), TyKind::Set(ae)) => self.unify_in(pe, ae, s, true),
            (TyKind::Map(pk, pv, _), TyKind::Map(ak, av, _)) => {
                self.unify_in(pk, ak, s, true) && self.unify_in(pv, av, s, true)
            }
            (TyKind::Tuple(ps), TyKind::Tuple(as_)) => {
                ps.len() == as_.len() && ps.iter().zip(as_.iter()).all(|(x, y)| self.unify_in(*x, *y, s, true))
            }
            (
                TyKind::Func {
                    params: pp,
                    ret: pr,
                    fails: pf,
                    ..
                },
                TyKind::Func {
                    params: ap,
                    ret: ar,
                    fails: af,
                    ..
                },
            ) => {
                // A function takes what its type says: its parameters match exactly, its result
                // may be narrower.
                pp.len() == ap.len()
                    && pp.iter().zip(ap.iter()).all(|(x, y)| self.unify_in(*x, *y, s, true))
                    && self.unify_in(pr, ar, s, false)
                    && (af == Fails::No || af == pf)
            }
            _ => false,
        }
    }
}
