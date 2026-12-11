//! Places at run time: the path of a `Place` resolved once (its index and key locals
//! read), then followed with `Rc::make_mut` so a value held once changes in place and a shared
//! one is copied at the first shared level. Every walk is a loop.

use super::Interp;
use super::Tracer;
use crate::ir::{Place, Step};
use crate::types::{Ty, TypeId, TypeTable};
use bench_rt::{Flow, Key, ParamId, R, TrapKind, Val};
use std::rc::Rc;

pub(super) enum Seg {
    Field(usize),
    Item(usize),
    Comp(usize),
    Index(i64),
    /// A map's key, and the map's `max`.
    Key(Val, Option<u32>),
    Unwrap,
}

pub(super) enum PlaceErr {
    Index,
    /// A new key past the map's `max`.
    Capacity,
    Bad,
}

/// The place's path with its locals read, `ty` the root local's type (a map step takes its `max`).
fn resolve(
    types: &TypeTable,
    mut ty: Option<TypeId>,
    locals: &[Val],
    place: &Place,
    out: &mut Vec<Seg>,
) -> Result<(), PlaceErr> {
    let get = |l: crate::ir::LocalId| locals.get(l.index()).ok_or(PlaceErr::Bad);
    for step in &place.path {
        let at = ty.and_then(|t| types.get(t));
        ty = match (step, at) {
            (Step::Field(i), Some(Ty::Record { fields, .. })) => fields.get(*i as usize).map(|f| f.ty),
            (Step::Item(i), Some(Ty::Tuple(items))) => items.get(*i as usize).copied(),
            (Step::Index(_), Some(Ty::List { elem, .. })) => Some(*elem),
            (Step::Entry(_), Some(Ty::Map { val, .. })) => Some(*val),
            (Step::Unwrap, Some(Ty::Opt(inner))) => Some(*inner),
            _ => None,
        };
        out.push(match step {
            Step::Field(i) => Seg::Field(*i as usize),
            Step::Item(i) => Seg::Item(*i as usize),
            Step::Comp(i) => Seg::Comp(*i as usize),
            Step::Index(l) => Seg::Index(get(*l)?.as_int()),
            Step::Entry(key) => {
                let max = match at {
                    Some(Ty::Map { max, .. }) => *max,
                    _ => None,
                };
                Seg::Key(get(*key)?.clone(), max)
            }
            Step::Unwrap => Seg::Unwrap,
        });
    }
    Ok(())
}

/// How a walk reads a param reference's live value (a plain `Param` record).
pub(super) type Live<'a> = &'a dyn Fn(ParamId) -> Option<Val>;

/// The value at `path` below `root`; through a param reference, the param as it is now.
pub(super) fn read(root: &Val, path: &[Seg], live: Live) -> Result<Val, PlaceErr> {
    let mut cur = root;
    for (i, seg) in path.iter().enumerate() {
        cur = match (seg, cur) {
            (Seg::Field(k), Val::Record(r)) => r.fields.get(*k).ok_or(PlaceErr::Bad)?,
            (Seg::Field(k), Val::Param(id, _)) => {
                let Some(Val::Record(r)) = &live(*id) else {
                    return Err(PlaceErr::Bad);
                };
                let v = r.fields.get(*k).ok_or(PlaceErr::Bad)?.clone();
                return read(&v, &path[i + 1..], live);
            }
            (Seg::Item(k), Val::Tuple(t)) => t.get(*k).ok_or(PlaceErr::Bad)?,
            (Seg::Index(k), Val::List(xs)) => usize::try_from(*k)
                .ok()
                .and_then(|k| xs.get(k))
                .ok_or(PlaceErr::Index)?,
            (Seg::Index(k), Val::Bytes(b)) if i + 1 == path.len() => {
                return match usize::try_from(*k).ok().and_then(|k| b.get(k)) {
                    Some(x) => Ok(Val::Int(i64::from(*x))),
                    None => Err(PlaceErr::Index),
                };
            }
            (Seg::Comp(k), Val::Vec(n, a) | Val::VecF(n, a)) if i + 1 == path.len() => {
                return match a.get(*k).filter(|_| *k < *n as usize) {
                    Some(x) => Ok(Val::F64(*x)),
                    None => Err(PlaceErr::Index),
                };
            }
            (Seg::Key(k, _), Val::Map(m)) => m.get(&Key(k.clone())).ok_or(PlaceErr::Bad)?,
            (Seg::Unwrap, v) if !matches!(v, Val::None) => v,
            _ => return Err(PlaceErr::Bad),
        };
    }
    Ok(cur.clone())
}

/// Whether the map at `path` lacks `key`, or the path cannot be followed (never traps).
pub(super) fn key_missing(root: &Val, path: &[Seg], key: &Val) -> bool {
    let mut cur = root;
    for seg in path {
        let next = match (seg, cur) {
            (Seg::Field(k), Val::Record(r)) => r.fields.get(*k),
            (Seg::Item(k), Val::Tuple(t)) => t.get(*k),
            (Seg::Index(k), Val::List(xs)) => usize::try_from(*k).ok().and_then(|k| xs.get(k)),
            (Seg::Key(k, _), Val::Map(m)) => m.get(&Key(k.clone())),
            (Seg::Unwrap, v) if !matches!(v, Val::None) => Some(v),
            _ => None,
        };
        match next {
            Some(n) => cur = n,
            None => return true,
        }
    }
    !matches!(cur, Val::Map(m) if m.contains_key(&Key(key.clone())))
}

/// What walking a path cost: map keys added (a cell each) and shared values copied.
#[derive(Default)]
pub(super) struct Cost {
    added: usize,
    copies: u64,
}

/// The value behind `rc` for changing, copied first when another holder shares it (counted: a
/// copy per push is how a loop of pushes turns quadratic).
fn own<'a, X: Clone>(rc: &'a mut Rc<X>, cost: &mut Cost) -> &'a mut X {
    if Rc::strong_count(rc) > 1 {
        cost.copies += 1;
    }
    Rc::make_mut(rc)
}

pub(super) enum Slot<'a> {
    Val(&'a mut Val),
    Comp(&'a mut f64),
    /// A byte of a `Bytes`.
    Byte(&'a mut u8),
}

/// One step down a path to a value (not a vector component, which is no `Val`). Through a param
/// reference, the place becomes a plain record of the param as it is now, then changes: a write
/// changes this value, never the host's param.
fn step<'a>(seg: &Seg, cur: &'a mut Val, cost: &mut Cost, live: Live) -> Result<&'a mut Val, PlaceErr> {
    if let (Seg::Field(_), Val::Param(id, _)) = (seg, &*cur) {
        *cur = live(*id).ok_or(PlaceErr::Bad)?;
    }
    Ok(match (seg, cur) {
        (Seg::Field(k), Val::Record(r)) => own(r, cost).fields.get_mut(*k).ok_or(PlaceErr::Bad)?,
        (Seg::Item(k), Val::Tuple(t)) => own(t, cost).get_mut(*k).ok_or(PlaceErr::Bad)?,
        (Seg::Index(k), Val::List(xs)) => {
            let n = xs.len();
            let k = usize::try_from(*k).ok().filter(|k| *k < n).ok_or(PlaceErr::Index)?;
            own(xs, cost).get_mut(k).ok_or(PlaceErr::Bad)?
        }
        (Seg::Key(k, max), Val::Map(m)) => {
            let m = own(m, cost);
            let key = Key(k.clone());
            if !m.contains_key(&key) {
                if max.is_some_and(|n| m.len() >= n as usize) {
                    return Err(PlaceErr::Capacity);
                }
                m.insert(key.clone(), Val::Unit);
                cost.added += 1;
            }
            m.get_mut(&key).ok_or(PlaceErr::Bad)?
        }
        (Seg::Unwrap, v) if !matches!(v, Val::None) => v,
        _ => return Err(PlaceErr::Bad),
    })
}

/// The slot at `path`, copying each shared level; a missing map key is added, as a placeholder
/// the store then fills (a plain store; `cost` counts them, a cell each, and the copies).
pub(super) fn slot<'a>(root: &'a mut Val, path: &[Seg], cost: &mut Cost, live: Live) -> Result<Slot<'a>, PlaceErr> {
    let mut cur = root;
    let Some((last, init)) = path.split_last() else {
        return Ok(Slot::Val(cur));
    };
    for seg in init {
        cur = step(seg, cur, cost, live)?;
    }
    if let Seg::Index(k) = last
        && let Val::Bytes(b) = cur
    {
        let k = usize::try_from(*k)
            .ok()
            .filter(|k| *k < b.len())
            .ok_or(PlaceErr::Index)?;
        return own(b, cost).get_mut(k).map(Slot::Byte).ok_or(PlaceErr::Bad);
    }
    if let Seg::Comp(k) = last {
        return match cur {
            Val::Vec(n, a) | Val::VecF(n, a) if *k < *n as usize => {
                own(a, cost).get_mut(*k).map(Slot::Comp).ok_or(PlaceErr::Bad)
            }
            Val::Vec(..) | Val::VecF(..) => Err(PlaceErr::Index),
            _ => Err(PlaceErr::Bad),
        };
    }
    Ok(Slot::Val(step(last, cur, cost, live)?))
}

impl<T: Tracer> Interp<'_, T> {
    fn place_err(&self, e: PlaceErr) -> Flow {
        match e {
            PlaceErr::Index => self.trap(TrapKind::Index),
            PlaceErr::Capacity => self.trap(TrapKind::Capacity),
            PlaceErr::Bad => self.internal_here(),
        }
    }

    /// The path of `place`, read from the running frame's locals, in the reusable scratch vector.
    fn segs(&mut self, place: &Place) -> R<Vec<Seg>> {
        let mut segs = std::mem::take(&mut self.scratch);
        segs.clear();
        let Some(fr) = self.frames.last() else {
            return Err(self.internal_here());
        };
        let root = self
            .prog
            .funcs
            .get(fr.func.index())
            .and_then(|f| f.locals.get(place.local.index()))
            .map(|l| l.ty);
        resolve(&self.prog.types, root, &fr.locals, place, &mut segs).map_err(|e| self.place_err(e))?;
        Ok(segs)
    }

    /// Runs `f` with the place's own span as where a trap is reported (an index out of range, a
    /// map key's cell), as bench-eval reports a place's walk; inside a core body the call that
    /// entered it still wins (`spot`).
    fn at_place<X>(&mut self, place: &Place, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        let saved = self.here;
        if let Some(span) = place.span {
            self.here = span;
        }
        let r = f(self);
        self.here = saved;
        r
    }

    /// Reads the place.
    pub(super) fn place_read(&mut self, place: &Place) -> R {
        self.at_place(place, |it| it.place_read_here(place))
    }

    fn place_read_here(&mut self, place: &Place) -> R {
        let segs = self.segs(place)?;
        let params = &self.params;
        let live = |id: ParamId| params.value(id).cloned();
        let r = match self.frames.last().and_then(|f| f.locals.get(place.local.index())) {
            Some(root) => read(root, &segs, &live),
            None => Err(PlaceErr::Bad),
        };
        self.scratch = segs;
        r.map_err(|e| self.place_err(e))
    }

    pub(super) fn place_key_missing(&mut self, place: &Place, key: crate::ir::LocalId) -> R<bool> {
        let segs = self.segs(place)?;
        let k = self.local(key)?.clone();
        let r = match self.frames.last().and_then(|f| f.locals.get(place.local.index())) {
            Some(root) => key_missing(root, &segs, &k),
            None => true,
        };
        self.scratch = segs;
        Ok(r)
    }

    /// Moves the value out of the place (for a call, or a change) leaving a placeholder that is
    /// put back after.
    pub(super) fn place_take(&mut self, place: &Place) -> R {
        self.place_with(place, |slot| match slot {
            Slot::Val(v) => std::mem::replace(v, Val::Unit),
            Slot::Comp(c) => Val::F64(*c),
            Slot::Byte(b) => Val::Int(i64::from(*b)),
        })
    }

    pub(super) fn place_put(&mut self, place: &Place, v: Val) -> R<()> {
        self.place_with(place, |slot| match slot {
            Slot::Val(s) => *s = v,
            Slot::Comp(c) => *c = v.as_f64(),
            Slot::Byte(b) => *b = v.as_int() as u8,
        })
    }

    fn place_with<X>(&mut self, place: &Place, f: impl FnOnce(Slot<'_>) -> X) -> R<X> {
        self.at_place(place, |it| it.place_with_here(place, f))
    }

    fn place_with_here<X>(&mut self, place: &Place, f: impl FnOnce(Slot<'_>) -> X) -> R<X> {
        let segs = self.segs(place)?;
        let mut cost = Cost::default();
        let params = &self.params;
        let live = |id: ParamId| params.value(id).cloned();
        let r = match self
            .frames
            .last_mut()
            .and_then(|f| f.locals.get_mut(place.local.index()))
        {
            Some(root) => slot(root, &segs, &mut cost, &live).map(f),
            None => Err(PlaceErr::Bad),
        };
        self.scratch = segs;
        let out = r.map_err(|e| self.place_err(e))?;
        // A new map key is a cell; storing over an old one is not.
        // One at a time, as bench-eval adds them: a budget that runs out between two keys stops
        // with the first one's cell counted, not both.
        self.copies += cost.copies;
        for _ in 0..cost.added {
            match &mut self.held {
                Some(n) => *n += 1,
                None => self.charge_here(1)?,
            }
        }
        Ok(out)
    }
}
