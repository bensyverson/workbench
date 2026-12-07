//! A change through a `default:` place looks its key up once (leaf `3QzFpt`). bench-ir lowers
//! `m[k, default: d].f += v` as `let miss = missing m key k`, the default, the value, `if miss
//! { set m[k] = d }`, then `set m[k].f = read m[k].f + v`: a find, a slot when missing, a find and
//! a slot. Here the position `KeyMissing` found (or -1) is kept in a local, and each walk through
//! that entry in the statements after it uses the position: a read takes it as found, and a change
//! looks the key up (adding it, a cell charged as before) only while the position is -1, then
//! keeps the new one. So a key that is there costs one find, and a missing one a find and a slot.
//!
//! The order, the charges and the traps are bench-ir's statements' own: nothing moves, only how a
//! walk finds the entry changes. The position stays true because an entry's position changes only
//! by a removal, and the window holds only statements that cannot remove one or rebind the
//! place's locals: a `let`, a `set` or a change whose place is not rooted at the map's local or
//! goes through the entry, an `eval`, and an `if` of such statements, none with an `inout`
//! argument (the checker refuses a value that may change the place's map, A051; this does not
//! rely on it). Growing the map or copying it for uniqueness keeps every position.

use super::fx::Fx;
use crate::lir;
use bench_ir::{ExprKind, LocalId, Place, Step, StmtId, StmtKind};

/// A map entry whose position is held in `pos`: the place `local` then `path` (ending in the
/// entry's `Entry` step).
pub(super) struct Known {
    local: LocalId,
    path: Vec<Step>,
    pub pos: lir::LocalId,
}

impl Known {
    fn names(&self, l: LocalId) -> bool {
        l == self.local
            || self
                .path
                .iter()
                .any(|s| matches!(s, Step::Index(x) | Step::Entry(x) if *x == l))
    }

    /// Whether `p` goes through the entry (or is it).
    fn through(&self, p: &Place) -> bool {
        p.local == self.local && p.path.len() >= self.path.len() && p.path[..self.path.len()] == self.path[..]
    }
}

impl Fx<'_, '_> {
    /// The entry `stmts[i]` tests and the index the window of statements that keep its position
    /// ends at (exclusive), when `stmts[i]` is `let _ = missing <place> key <k>` and at least the
    /// next statement keeps it.
    pub(super) fn known_window(&mut self, stmts: &[StmtId], i: usize) -> Option<(Known, usize)> {
        let f = self.f;
        let StmtKind::Let(_, e) = &f.stmt(stmts[i])?.kind else {
            return None;
        };
        let ExprKind::KeyMissing { place, key } = &f.expr(*e)?.kind else {
            return None;
        };
        let mut path = place.path.clone();
        path.push(Step::Entry(*key));
        let mut kn = Known {
            local: place.local,
            path,
            pos: lir::LocalId(0),
        };
        let mut end = i + 1;
        while end < stmts.len() && self.keeps(stmts[end], &kn) {
            end += 1;
        }
        if end == i + 1 {
            return None;
        }
        kn.pos = self.em.local(lir::ScalarTy::I32);
        Some((kn, end))
    }

    /// Whether statement `s` keeps the entry's position and the place's locals.
    fn keeps(&mut self, s: StmtId, kn: &Known) -> bool {
        let f = self.f;
        let Some(st) = f.stmt(s) else { return false };
        let place_ok = |p: &Place| {
            if p.local == kn.local {
                kn.through(p)
            } else {
                !kn.names(p.local)
            }
        };
        match &st.kind {
            // Another entry's key test ends the window, so that the next default: change's own
            // window starts there (one through this entry, a nested map's, stays in).
            StmtKind::Let(l, e) => {
                let foreign = matches!(&f.expr(*e).map(|x| &x.kind), Some(ExprKind::KeyMissing { place, .. }) if !kn.through(place));
                !foreign && !kn.names(*l) && !self.mutates(*e)
            }
            StmtKind::Declare(l) => !kn.names(*l),
            StmtKind::Set(p, e) => place_ok(p) && !self.mutates(*e),
            StmtKind::Change { place, args, dst, .. } => {
                place_ok(place) && !dst.is_some_and(|d| kn.names(d)) && !args.iter().any(|a| self.mutates(*a))
            }
            StmtKind::Eval(e) => !self.mutates(*e),
            StmtKind::If { cond, then, els } => {
                if self.mutates(*cond) {
                    return false;
                }
                let (Some(t), Some(e)) = (f.block(*then), f.block(*els)) else {
                    return false;
                };
                t.iter().chain(e.iter()).all(|s| self.keeps(*s, kn))
            }
            _ => false,
        }
    }

    /// The local holding the position of the entry `p.path[..=at]` names, if it is known.
    pub(super) fn known_pos(&self, p: &Place, at: usize) -> Option<lir::LocalId> {
        let kn = self.known.as_ref()?;
        (p.local == kn.local && kn.path.len() == at + 1 && p.path[..=at] == kn.path[..]).then_some(kn.pos)
    }

    /// The position local `KeyMissing` on `place` and `key` should set, if it is the known entry's.
    pub(super) fn known_test(&self, place: &Place, key: LocalId) -> Option<lir::LocalId> {
        let kn = self.known.as_ref()?;
        let n = kn.path.len();
        (place.local == kn.local
            && place.path.len() + 1 == n
            && place.path[..] == kn.path[..n - 1]
            && kn.path[n - 1] == Step::Entry(key))
        .then_some(kn.pos)
    }
}
