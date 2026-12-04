//! Matching a generic signature against argument types (`[gen.inference]`, `[decide.inference]`).

use crate::cx::Cx;
use crate::ty::*;

/// What each type parameter of one call has been inferred as so far.
#[derive(Default, Clone)]
pub(crate) struct Subst {
    binds: Vec<(TyId, Option<TyId>)>,
}

impl Subst {
    pub fn new(params: &[TyId]) -> Subst {
        Subst {
            binds: params.iter().map(|p| (*p, None)).collect(),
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
            TyKind::Map(a, b) => {
                let a = self.apply(s, a, nested);
                let b = self.apply(s, b, nested);
                self.sema.types.map(a, b)
            }
            TyKind::Tuple(items) => {
                let v: Vec<TyId> = items.iter().map(|i| self.apply(s, *i, nested)).collect();
                self.sema.types.tuple(v)
            }
            TyKind::Func { params, ret, fails } => {
                let ps: Vec<TyId> = params.iter().map(|i| self.apply(s, *i, nested)).collect();
                let r = self.apply(s, ret, nested);
                let f = match fails {
                    Fails::Of(e) => Fails::Of(self.apply(s, e, nested)),
                    f => f,
                };
                self.sema.types.func(ps, r, f)
            }
            _ => p,
        }
    }

    /// `p` with the substitution applied, or `None` while a parameter is still unbound.
    pub fn ground(&mut self, s: &Subst, p: TyId) -> Option<TyId> {
        let mut nested = false;
        let t = self.apply(s, p, &mut nested);
        if nested || self.sema.types.has_param(t) {
            None
        } else {
            Some(t)
        }
    }

    /// Matches a parameter type `p` (which may mention the call's type parameters) with an
    /// argument's type `a`, binding the parameters. `false` when they cannot match.
    pub fn unify(&mut self, p: TyId, a: TyId, s: &mut Subst) -> bool {
        if p == a || a == ERROR || a == NEVER || p == ERROR {
            return true;
        }
        if !self.sema.types.has_param(p) {
            return self.assignable(a, p);
        }
        let pk = self.sema.types.kind(p).clone();
        let ak = self.sema.types.kind(a).clone();
        match (pk, ak) {
            (TyKind::Param(_), _) => {
                if !s.owns(p) {
                    return false;
                }
                match s.get(p) {
                    Some(b) => self.assignable(a, b),
                    None => {
                        s.set(p, a);
                        true
                    }
                }
            }
            (TyKind::Optional(q), TyKind::Optional(r)) => self.unify(q, r, s),
            (TyKind::Optional(q), _) => self.unify(q, a, s),
            (TyKind::List { elem: pe, max: _ }, TyKind::List { elem: ae, .. }) => self.unify(pe, ae, s),
            (TyKind::List { elem: pe, .. }, TyKind::Bytes) => self.unify(pe, U8, s),
            (TyKind::Set(pe), TyKind::Set(ae)) => self.unify(pe, ae, s),
            (TyKind::Map(pk, pv), TyKind::Map(ak, av)) => self.unify(pk, ak, s) && self.unify(pv, av, s),
            (TyKind::Tuple(ps), TyKind::Tuple(as_)) => {
                ps.len() == as_.len() && ps.iter().zip(as_.iter()).all(|(x, y)| self.unify(*x, *y, s))
            }
            (
                TyKind::Func {
                    params: pp,
                    ret: pr,
                    fails: pf,
                },
                TyKind::Func {
                    params: ap,
                    ret: ar,
                    fails: af,
                },
            ) => {
                pp.len() == ap.len()
                    && pp.iter().zip(ap.iter()).all(|(x, y)| self.unify(*x, *y, s))
                    && self.unify(pr, ar, s)
                    && (af == Fails::No || af == pf)
            }
            _ => false,
        }
    }
}
