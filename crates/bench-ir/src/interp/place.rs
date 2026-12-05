//! Places at run time: the path of a `Place` resolved once (its index, key and default locals
//! read), then followed with `Rc::make_mut` so a value held once changes in place and a shared
//! one is copied at the first shared level. Every walk is a loop.

use super::Interp;
use super::Tracer;
use crate::ir::{Place, Step};
use bench_rt::{Flow, Key, R, TrapKind, Val};
use std::rc::Rc;

pub(super) enum Seg {
    Field(usize),
    Item(usize),
    Comp(usize),
    Index(i64),
    Key(Val, Option<Val>),
    Unwrap,
}

pub(super) enum PlaceErr {
    Index,
    Bad,
}

/// The place's path with its locals read.
fn resolve(locals: &[Val], place: &Place, out: &mut Vec<Seg>) -> Result<(), PlaceErr> {
    let get = |l: crate::ir::LocalId| locals.get(l.index()).ok_or(PlaceErr::Bad);
    for step in &place.path {
        out.push(match step {
            Step::Field(i) => Seg::Field(*i as usize),
            Step::Item(i) => Seg::Item(*i as usize),
            Step::Comp(i) => Seg::Comp(*i as usize),
            Step::Index(l) => Seg::Index(get(*l)?.as_int()),
            Step::Entry { key, default } => Seg::Key(get(*key)?.clone(), default.map(|d| get(d).cloned()).transpose()?),
            Step::Unwrap => Seg::Unwrap,
        });
    }
    Ok(())
}

/// The value at `path` below `root`; a missing map key reads as its default.
pub(super) fn read(root: &Val, path: &[Seg]) -> Result<Val, PlaceErr> {
    let mut cur = root;
    for (i, seg) in path.iter().enumerate() {
        cur = match (seg, cur) {
            (Seg::Field(k), Val::Record(r)) => r.fields.get(*k).ok_or(PlaceErr::Bad)?,
            (Seg::Item(k), Val::Tuple(t)) => t.get(*k).ok_or(PlaceErr::Bad)?,
            (Seg::Index(k), Val::List(xs)) => usize::try_from(*k)
                .ok()
                .and_then(|k| xs.get(k))
                .ok_or(PlaceErr::Index)?,
            (Seg::Comp(k), Val::Vec(n, a) | Val::VecF(n, a)) if i + 1 == path.len() => {
                return match a.get(*k).filter(|_| *k < *n as usize) {
                    Some(x) => Ok(Val::F64(*x)),
                    None => Err(PlaceErr::Index),
                };
            }
            (Seg::Key(k, d), Val::Map(m)) => m.get(&Key(k.clone())).or(d.as_ref()).ok_or(PlaceErr::Bad)?,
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
            (Seg::Key(k, d), Val::Map(m)) => m.get(&Key(k.clone())).or(d.as_ref()),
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

pub(super) enum Slot<'a> {
    Val(&'a mut Val),
    Comp(&'a mut f64),
}

/// One step down a path to a value (not a vector component, which is no `Val`).
fn step<'a>(seg: &Seg, cur: &'a mut Val, added: &mut usize) -> Result<&'a mut Val, PlaceErr> {
    Ok(match (seg, cur) {
        (Seg::Field(k), Val::Record(r)) => Rc::make_mut(r).fields.get_mut(*k).ok_or(PlaceErr::Bad)?,
        (Seg::Item(k), Val::Tuple(t)) => Rc::make_mut(t).get_mut(*k).ok_or(PlaceErr::Bad)?,
        (Seg::Index(k), Val::List(xs)) => {
            let n = xs.len();
            let k = usize::try_from(*k).ok().filter(|k| *k < n).ok_or(PlaceErr::Index)?;
            Rc::make_mut(xs).get_mut(k).ok_or(PlaceErr::Bad)?
        }
        (Seg::Key(k, d), Val::Map(m)) => {
            let m = Rc::make_mut(m);
            let key = Key(k.clone());
            if !m.contains_key(&key) {
                m.insert(key.clone(), d.clone().unwrap_or(Val::Unit));
                *added += 1;
            }
            m.get_mut(&key).ok_or(PlaceErr::Bad)?
        }
        (Seg::Unwrap, v) if !matches!(v, Val::None) => v,
        _ => return Err(PlaceErr::Bad),
    })
}

/// The slot at `path`, copying each shared level; a missing map key on the way is added with its
/// default (`added` counts them, a cell each).
pub(super) fn slot<'a>(root: &'a mut Val, path: &[Seg], added: &mut usize) -> Result<Slot<'a>, PlaceErr> {
    let mut cur = root;
    let Some((last, init)) = path.split_last() else {
        return Ok(Slot::Val(cur));
    };
    for seg in init {
        cur = step(seg, cur, added)?;
    }
    if let Seg::Comp(k) = last {
        return match cur {
            Val::Vec(n, a) | Val::VecF(n, a) if *k < *n as usize => {
                Rc::make_mut(a).get_mut(*k).map(Slot::Comp).ok_or(PlaceErr::Bad)
            }
            Val::Vec(..) | Val::VecF(..) => Err(PlaceErr::Index),
            _ => Err(PlaceErr::Bad),
        };
    }
    Ok(Slot::Val(step(last, cur, added)?))
}

impl<T: Tracer> Interp<'_, T> {
    fn place_err(&self, e: PlaceErr) -> Flow {
        match e {
            PlaceErr::Index => self.trap(TrapKind::Index),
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
        resolve(&fr.locals, place, &mut segs).map_err(|e| self.place_err(e))?;
        Ok(segs)
    }

    /// Reads the place (a missing key gives its default).
    pub(super) fn place_read(&mut self, place: &Place) -> R {
        let segs = self.segs(place)?;
        let r = match self.frames.last().and_then(|f| f.locals.get(place.local.index())) {
            Some(root) => read(root, &segs),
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
        })
    }

    pub(super) fn place_put(&mut self, place: &Place, v: Val) -> R<()> {
        self.place_with(place, |slot| match slot {
            Slot::Val(s) => *s = v,
            Slot::Comp(c) => *c = v.as_f64(),
        })
    }

    fn place_with<X>(&mut self, place: &Place, f: impl FnOnce(Slot<'_>) -> X) -> R<X> {
        let segs = self.segs(place)?;
        let mut added = 0usize;
        let r = match self
            .frames
            .last_mut()
            .and_then(|f| f.locals.get_mut(place.local.index()))
        {
            Some(root) => slot(root, &segs, &mut added).map(f),
            None => Err(PlaceErr::Bad),
        };
        self.scratch = segs;
        let out = r.map_err(|e| self.place_err(e))?;
        // A new map key is a cell; storing over an old one is not.
        // One at a time, as bench-eval adds them: a budget that runs out between two keys stops
        // with the first one's cell counted, not both.
        for _ in 0..added {
            self.charge_here(1)?;
        }
        Ok(out)
    }
}
