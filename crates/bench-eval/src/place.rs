//! Places: what an assignment, a compound assignment or an `inout` argument names. A place is a
//! local and a path into it; the index and key expressions in the path are evaluated once, when
//! the place is resolved (`[decide.assign-order]`). An `inout` argument moves the value out of
//! its place for the call and back after it, so the callee's changes are made at once and stay
//! even if the callee fails (`[inout.in-place]`, `[fail.undoes-nothing]`), without copying a
//! list for every call.

use crate::interp::{Frame, Machine};
use crate::trap::{Flow, R, TrapKind};
use crate::value::{Key, Val};
use bench_check::{FileId, IndexKind, LocalId, Res};
use bench_syntax::ast::{ExprId, ExprKind};
use std::rc::Rc;
use wb_base::Span;

#[derive(Clone, Debug)]
pub(crate) enum Proj {
    Field(usize),
    Tuple(usize),
    /// A list or bytes element, or a vector component.
    Index(i64),
    Key(Val, Option<Val>),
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
                let d = match default {
                    Some(d) => Some(self.eval(fr, *d)?),
                    None => None,
                };
                match fr.info(id).map(|i| &i.res) {
                    Some(Res::Index(IndexKind::Map)) => p.path.push(Proj::Key(k, d)),
                    Some(Res::Index(_)) => p.path.push(Proj::Index(k.as_int())),
                    _ => return unsupported(self),
                }
                p.span = span;
                Ok(p)
            }
            _ => unsupported(self),
        }
    }

    /// Reads, stores or takes the value at `place`.
    #[inline(never)]
    pub(crate) fn place_op(&mut self, fr: &mut Frame<'a>, place: &Place, op: Op) -> R {
        let fid = fr.fid;
        let Some(root) = fr.locals.get_mut(place.root.0 as usize) else {
            return Err(self.internal(fid, place.span));
        };
        let Some((last, parents)) = place.path.split_last() else {
            return Ok(apply(root, op));
        };
        let mut added = 0usize;
        let parent = nav(root, parents, fid, place.span, &mut added)?;
        let bad = || {
            Flow::Trap(Box::new(crate::trap::Trap {
                kind: TrapKind::Index,
                file: fid,
                span: place.span,
            }))
        };
        let r = match (last, parent) {
            (Proj::Field(i), Val::Record(r)) => Ok(apply(&mut Rc::make_mut(r).fields[*i], op)),
            (Proj::Tuple(i), Val::Tuple(t)) => Ok(apply(&mut Rc::make_mut(t)[*i], op)),
            (Proj::Index(i), Val::List(xs)) => match usize::try_from(*i).ok().filter(|k| *k < xs.len()) {
                Some(k) => Ok(apply(&mut Rc::make_mut(xs)[k], op)),
                None => Err(bad()),
            },
            (Proj::Index(i), Val::Vec(n, a)) => match usize::try_from(*i).ok().filter(|k| *k < *n as usize) {
                Some(k) => {
                    let old = Val::F64(a[k]);
                    if let Op::Put(v) = op {
                        Rc::make_mut(a)[k] = v.as_f64();
                    }
                    Ok(old)
                }
                None => Err(bad()),
            },
            (Proj::Key(k, d), Val::Map(m)) => {
                let m = Rc::make_mut(m);
                let key = Key(k.clone());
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

fn apply(slot: &mut Val, op: Op) -> Val {
    match op {
        Op::Get => slot.clone(),
        Op::Put(v) => std::mem::replace(slot, v),
        Op::Take => std::mem::replace(slot, Val::Unit),
    }
}

/// Walks `path` from `v`, copying each shared level (`Rc::make_mut`) so the change is private.
fn nav<'v>(v: &'v mut Val, path: &[Proj], fid: FileId, span: Span, added: &mut usize) -> R<&'v mut Val> {
    let Some((p, rest)) = path.split_first() else {
        return Ok(v);
    };
    let bad = |kind| Flow::Trap(Box::new(crate::trap::Trap { kind, file: fid, span }));
    let next: &mut Val = match (p, v) {
        (Proj::Field(i), Val::Record(r)) => &mut Rc::make_mut(r).fields[*i],
        (Proj::Tuple(i), Val::Tuple(t)) => &mut Rc::make_mut(t)[*i],
        (Proj::Index(i), Val::List(xs)) => match usize::try_from(*i).ok().filter(|k| *k < xs.len()) {
            Some(k) => &mut Rc::make_mut(xs)[k],
            None => return Err(bad(TrapKind::Index)),
        },
        (Proj::Key(k, d), Val::Map(m)) => {
            let m = Rc::make_mut(m);
            let key = Key(k.clone());
            if !m.contains_key(&key) {
                m.insert(key.clone(), d.clone().unwrap_or(Val::None));
                *added += 1;
            }
            match m.get_mut(&key) {
                Some(slot) => slot,
                None => return Err(Flow::Internal(crate::trap::Internal { file: fid, span })),
            }
        }
        _ => return Err(Flow::Internal(crate::trap::Internal { file: fid, span })),
    };
    nav(next, rest, fid, span, added)
}
