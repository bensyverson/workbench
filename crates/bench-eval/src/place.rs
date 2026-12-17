//! Places: what an assignment, a compound assignment or an `inout` argument names. A place is a
//! local and a path into it; the index and key expressions in the path are evaluated once, when
//! the place is resolved (`[decide.assign-order]`). An `inout` argument moves the value out of
//! its place for the call and back after it, so the callee's changes are made at once and stay
//! even if the callee fails (`[inout.in-place]`, `[fail.undoes-nothing]`), without copying a
//! list for every call.

use crate::interp::{Frame, Machine};
use bench_check::{FileId, IndexKind, LocalId, Res, TyKind};
use bench_rt::CoreHost;
use bench_rt::value::{Key, Val};
use bench_rt::{Flow, R, TrapKind};
use bench_syntax::ast::{ExprId, ExprKind};
use std::rc::Rc;
use wb_base::{OrderedMap, Span};

#[derive(Clone, Debug)]
pub(crate) enum Proj {
    Field(usize),
    Tuple(usize),
    /// A list or bytes element, or a vector component.
    Index(i64),
    /// A map's key, the `default:` for a missing one, and the map's `max`.
    Key(Val, Option<Val>, Option<u64>),
}

#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub root: LocalId,
    pub path: Vec<Proj>,
    pub span: Span,
}

pub(crate) enum Op {
    Get,
    Put(Val),
    /// Moves the value out, leaving a placeholder until it is put back.
    Take,
}

impl<'a> Machine<'a> {
    #[inline(never)]
    pub(crate) fn resolve_place(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R<Place> {
        let file = fr.file;
        let span = fr.span(id);
        let fid = fr.fid;
        let unsupported = |s: &Self| Err(s.internal(fid, span));
        match &file.parsed.ast[id].kind {
            ExprKind::Paren(inner) => self.resolve_place(fr, *inner),
            ExprKind::Ident(_) => match fr.info(id).map(|i| &i.res) {
                Some(Res::Local(l)) => Ok(Place {
                    root: *l,
                    path: Vec::new(),
                    span,
                }),
                _ => unsupported(self),
            },
            ExprKind::Member { object, .. } => {
                let mut p = self.resolve_place(fr, *object)?;
                match fr.info(id).map(|i| &i.res) {
                    Some(Res::Field(i)) => p.path.push(Proj::Field(*i as usize)),
                    Some(Res::TupleItem(i)) => p.path.push(Proj::Tuple(*i as usize)),
                    Some(Res::VecComponent(i)) => p.path.push(Proj::Index(*i as i64)),
                    _ => return unsupported(self),
                }
                p.span = span;
                Ok(p)
            }
            ExprKind::Index { object, index, default } => {
                let mut p = self.resolve_place(fr, *object)?;
                let k = self.eval(fr, *index)?;
                // `[decide.map-default-lazy]`: the default runs only when the key is missing.
                let d = match default {
                    Some(d) if !self.key_present(fr, &p, &k) => Some(self.eval(fr, *d)?),
                    _ => None,
                };
                match fr.info(id).map(|i| &i.res) {
                    Some(Res::Index(IndexKind::Map)) => {
                        let max = match fr.info(*object).map(|i| self.kind(i.ty)) {
                            Some(TyKind::Map(_, _, max)) => *max,
                            _ => None,
                        };
                        p.path.push(Proj::Key(k, d, max));
                    }
                    Some(Res::Index(_)) => p.path.push(Proj::Index(k.as_int())),
                    _ => return unsupported(self),
                }
                p.span = span;
                Ok(p)
            }
            _ => unsupported(self),
        }
    }

    /// Whether `key` is in the map the path `p` names, as it stands now. A parent key that is
    /// missing yields its own (already evaluated) default, which `nav` would insert; a parent
    /// that is not there at all counts as missing.
    fn key_present(&self, fr: &Frame<'a>, p: &Place, key: &Val) -> bool {
        let Some(mut cur) = fr.locals.get(p.root.0 as usize) else {
            return false;
        };
        for step in &p.path {
            let next = match (step, cur) {
                (Proj::Field(i), Val::Record(r)) => r.fields.get(*i),
                (Proj::Tuple(i), Val::Tuple(t)) => t.get(*i),
                (Proj::Index(i), Val::List(xs)) => usize::try_from(*i).ok().and_then(|k| xs.get(k)),
                (Proj::Key(k, d, _), Val::Map(m)) => m.get(&Key(k.clone())).or(d.as_ref()),
                _ => None,
            };
            match next {
                Some(n) => cur = n,
                None => return false,
            }
        }
        matches!(cur, Val::Map(m) if m.contains_key(&Key(key.clone())))
    }

    /// Reads, stores or takes the value at `place`.
    #[inline(never)]
    pub(crate) fn place_op(&mut self, fr: &mut Frame<'a>, place: &Place, op: Op) -> R {
        let refresh = self.has_derived && !matches!(op, Op::Get);
        let r = self.place_op_inner(fr, place, op);
        // A record with an `out <port> = <path>` field keeps it filled: refresh every record on the path.
        if refresh && let Some(root) = fr.locals.get_mut(place.root.0 as usize) {
            refresh_along(root, &place.path, self.ck);
        }
        r
    }

    fn place_op_inner(&mut self, fr: &mut Frame<'a>, place: &Place, op: Op) -> R {
        let fid = fr.fid;
        let Some(root) = fr.locals.get_mut(place.root.0 as usize) else {
            return Err(self.internal(fid, place.span));
        };
        let Some((last, parents)) = place.path.split_last() else {
            return Ok(apply(root, op));
        };
        let mut added = 0usize;
        let parent = nav(root, parents, fid, place.span, &mut added)?;
        // Through a param reference, a read reads the param as it is now; a write
        // (`c.speed.value = 5`) changes this value, not the host's param: the place becomes a
        // plain record of the param as it is now, then changes.
        if let Val::Param(id, copy) = parent {
            let id = *id;
            self.note_param_read(id);
            let live = self.resolve_param(id).cloned();
            let live = live.unwrap_or_else(|| Val::Record(copy.clone()));
            if matches!(op, Op::Get) {
                return Ok(match (last, &live) {
                    (Proj::Field(i), Val::Record(r)) => r.fields.get(*i).cloned().unwrap_or(Val::None),
                    _ => return Err(self.internal(fid, place.span)),
                });
            }
            *parent = live;
        }
        let bad = || Flow::Trap(Box::new(bench_rt::Trap::new(TrapKind::Index, fid, place.span)));
        let r = match (last, parent) {
            (Proj::Field(i), Val::Record(r)) => Ok(apply(&mut Rc::make_mut(r).fields[*i], op)),
            (Proj::Tuple(i), Val::Tuple(t)) => Ok(apply(&mut Rc::make_mut(t)[*i], op)),
            (Proj::Index(i), Val::List(xs)) => match usize::try_from(*i).ok().filter(|k| *k < xs.len()) {
                Some(k) => Ok(apply(&mut Rc::make_mut(xs)[k], op)),
                None => Err(bad()),
            },
            (Proj::Index(i), Val::Bytes(b)) => match usize::try_from(*i).ok().filter(|k| *k < b.len()) {
                Some(k) => {
                    let old = Val::Int(i64::from(b[k]));
                    if let Op::Put(v) = op {
                        Rc::make_mut(b)[k] = v.as_int() as u8;
                    }
                    Ok(old)
                }
                None => Err(bad()),
            },
            (Proj::Index(i), Val::Vec(n, a) | Val::VecF(n, a)) => {
                match usize::try_from(*i).ok().filter(|k| *k < *n as usize) {
                    Some(k) => {
                        let old = Val::F64(a[k]);
                        if let Op::Put(v) = op {
                            Rc::make_mut(a)[k] = v.as_f64();
                        }
                        Ok(old)
                    }
                    None => Err(bad()),
                }
            }
            (Proj::Key(k, d, max), Val::Map(m)) => {
                let m = Rc::make_mut(m);
                let key = Key(k.clone());
                // A store or a take adds a missing key: not past the map's `max` (`[decide.capacity]`).
                if !matches!(op, Op::Get) && is_full(m, &key, *max) {
                    let t = bench_rt::Trap::new(TrapKind::Capacity, fid, place.span);
                    return Err(Flow::Trap(Box::new(t)));
                }
                match op {
                    Op::Get => Ok(m.get(&key).cloned().or_else(|| d.clone()).unwrap_or(Val::None)),
                    Op::Put(v) => {
                        added += usize::from(m.insert(key, v).is_none());
                        Ok(Val::Unit)
                    }
                    Op::Take => {
                        if !m.contains_key(&key) {
                            m.insert(key.clone(), d.clone().unwrap_or(Val::None));
                            added += 1;
                        }
                        Ok(m.get_mut(&key)
                            .map_or(Val::Unit, |slot| std::mem::replace(slot, Val::Unit)))
                    }
                }
            }
            _ => Err(self.internal(fid, place.span)),
        };
        // A new map key is a cell; storing over an old one is not.
        self.charge(added, fid, place.span)?;
        r
    }
}

/// Refreshes the derived fields of the records `path` passes through, deepest first.
fn refresh_along(v: &mut Val, path: &[Proj], ck: &bench_check::Checked) {
    if let Some((p, rest)) = path.split_first() {
        let next = match (p, &mut *v) {
            (Proj::Field(i), Val::Record(r)) => Rc::make_mut(r).fields.get_mut(*i),
            (Proj::Tuple(i), Val::Tuple(t)) => Rc::make_mut(t).get_mut(*i),
            (Proj::Index(i), Val::List(xs)) => usize::try_from(*i).ok().and_then(|k| Rc::make_mut(xs).get_mut(k)),
            (Proj::Key(k, ..), Val::Map(m)) => Rc::make_mut(m).get_mut(&Key(k.clone())),
            _ => None,
        };
        if let Some(n) = next {
            refresh_along(n, rest, ck);
        }
    }
    if let Val::Record(r) = v
        && r.has_derived(ck)
    {
        Rc::make_mut(r).refresh(ck);
    }
}

fn apply(slot: &mut Val, op: Op) -> Val {
    match op {
        Op::Get => slot.clone(),
        Op::Put(v) => std::mem::replace(slot, v),
        Op::Take => std::mem::replace(slot, Val::Unit),
    }
}

/// Whether adding `key` would take `m` past its `max`.
fn is_full(m: &OrderedMap<Key, Val>, key: &Key, max: Option<u64>) -> bool {
    max.is_some_and(|n| m.len() as u64 >= n) && !m.contains_key(key)
}

/// Walks `path` from `v`, copying each shared level (`Rc::make_mut`) so the change is private.
fn nav<'v>(v: &'v mut Val, path: &[Proj], fid: FileId, span: Span, added: &mut usize) -> R<&'v mut Val> {
    let Some((p, rest)) = path.split_first() else {
        return Ok(v);
    };
    let bad = |kind| Flow::Trap(Box::new(bench_rt::Trap::new(kind, fid, span)));
    let next: &mut Val = match (p, v) {
        (Proj::Field(i), Val::Record(r)) => &mut Rc::make_mut(r).fields[*i],
        (Proj::Tuple(i), Val::Tuple(t)) => &mut Rc::make_mut(t)[*i],
        (Proj::Index(i), Val::List(xs)) => match usize::try_from(*i).ok().filter(|k| *k < xs.len()) {
            Some(k) => &mut Rc::make_mut(xs)[k],
            None => return Err(bad(TrapKind::Index)),
        },
        (Proj::Key(k, d, max), Val::Map(m)) => {
            let m = Rc::make_mut(m);
            let key = Key(k.clone());
            if is_full(m, &key, *max) {
                return Err(bad(TrapKind::Capacity));
            }
            if !m.contains_key(&key) {
                m.insert(key.clone(), d.clone().unwrap_or(Val::None));
                *added += 1;
            }
            match m.get_mut(&key) {
                Some(slot) => slot,
                None => return Err(Flow::Internal(bench_rt::Internal { file: fid, span })),
            }
        }
        _ => return Err(Flow::Internal(bench_rt::Internal { file: fid, span })),
    };
    nav(next, rest, fid, span, added)
}
