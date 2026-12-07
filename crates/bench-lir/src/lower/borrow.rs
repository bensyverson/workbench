//! Which values may stay borrowed (own.rs's rules, design section 2). A local that is never
//! written after it is bound (a non-`inout` parameter, a `let` no statement sets, changes or
//! passes `inout`, an arm's payload, a `for` item) is an owner whose value holds still for its whole
//! scope. A value read only from such owners is valid for as long as any local bound after it can
//! be used (scopes nest), so binding it to another unwritten local needs no count of its own.

use super::fx::Fx;
use bench_ir::{Arg, ExprId, ExprKind, Function, LocalId, ParamMode, Place, Step, StmtKind};
use std::collections::HashSet;

/// The locals of `f` that something writes after they are bound: the root of every place a `set`,
/// a change or an `inout` argument names, a change's `dst`, a declared local (it is set later),
/// and every `inout` parameter (its value is moved out when the function returns).
pub(super) fn written(f: &Function) -> HashSet<LocalId> {
    let mut w: HashSet<LocalId> = f
        .params
        .iter()
        .filter(|p| p.mode == ParamMode::Inout)
        .map(|p| p.local)
        .collect();
    for s in &f.stmts {
        match &s.kind {
            StmtKind::Set(p, _) => {
                w.insert(p.local);
            }
            StmtKind::Declare(l) => {
                w.insert(*l);
            }
            StmtKind::Change { place, dst, .. } => {
                w.insert(place.local);
                w.extend(*dst);
            }
            _ => {}
        }
    }
    for e in &f.exprs {
        if let ExprKind::Call { args, .. } = &e.kind {
            for a in args {
                if let Arg::Place(p) = a {
                    w.insert(p.local);
                }
            }
        }
    }
    w
}

impl Fx<'_, '_> {
    /// Whether `l` holds still once bound.
    pub fn unwritten(&self, l: LocalId) -> bool {
        !self.written.contains(&l)
    }

    /// Whether a borrowed value of `e` stays valid while any local bound after it is in scope:
    /// `e` changes nothing and reads only unwritten locals.
    pub fn stable(&mut self, e: ExprId) -> bool {
        !self.mutates(e) && self.reads_unwritten(e)
    }

    fn reads_unwritten(&self, e: ExprId) -> bool {
        let Some(x) = self.f.expr(e) else { return false };
        let place_ok = |p: &Place| {
            self.unwritten(p.local)
                && p.path.iter().all(|s| match s {
                    Step::Index(l) | Step::Entry(l) => self.unwritten(*l),
                    _ => true,
                })
        };
        let here = match &x.kind {
            ExprKind::Local(l) => self.unwritten(*l),
            ExprKind::Read(p) => place_ok(p),
            ExprKind::KeyMissing { place, key } => place_ok(place) && self.unwritten(*key),
            _ => true,
        };
        here && x.kind.children().into_iter().all(|c| self.reads_unwritten(c))
    }
}
