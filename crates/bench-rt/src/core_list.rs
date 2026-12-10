//! List, map and set functions (`[list.fn]`, `[map.functions]`, `[set.type]`). `Bytes` is a list too, packed: its
//! functions are in `core_bytes.rs`.

use crate::core::CoreCx;
use crate::core::CoreHost;
use crate::core_bytes::BytesOps;
use crate::trap::{R, TrapKind};
use crate::value::{Key, Val, same_value_zero};
use bench_check::TyKind;
use std::rc::Rc;

type Items = Rc<Vec<Val>>;

fn slice_bounds(args: &[Val], n: usize) -> (usize, usize) {
    let a = (args.get(1).map_or(0, Val::as_int).max(0) as usize).min(n);
    let b = match args.get(2) {
        Some(v) => (v.as_int().max(0) as usize).min(n),
        None => n,
    };
    (a, b)
}

pub(crate) trait ListOps: CoreHost {
    // A `Bytes` takes the list functions through `BytesOps` (a blanket impl over `CoreHost`).
    #[inline(never)]
    fn core_list(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> Option<R> {
        match &args[0] {
            // The list is moved out of its place for a change, so it is unshared here.
            Val::List(_) if matches!(name, "push" | "swapAt" | "truncate" | "removeFirst" | "removeLast") => {
                Some(self.change_list(name, args, cx))
            }
            Val::List(xs) => {
                let xs = xs.clone();
                self.list_fn(name, args, xs, cx)
            }
            Val::Bytes(_) => self.core_bytes(name, args, cx),
            Val::Map(_) | Val::Set(_) => self.keyed_fn(name, args, cx),
            _ => None,
        }
    }

    fn pred(&mut self, f: &Val, v: &Val, cx: &CoreCx) -> R<bool> {
        Ok(self.call_value(f, vec![v.clone()], cx.site())?.as_bool())
    }

    #[inline(never)]
    fn list_fn(&mut self, name: &str, args: &mut [Val], xs: Items, cx: &CoreCx) -> Option<R> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Val::Unit);
        let site = cx.site();
        let mut unknown = false;
        let r: R = (|| {
            Ok(match name {
                "map" | "flatMap" => {
                    let f = arg(1);
                    let mut out = Vec::with_capacity(xs.len());
                    for x in xs.iter() {
                        let v = self.call_value(&f, vec![x.clone()], site)?;
                        if name == "map" {
                            out.push(v);
                        } else {
                            // Each result may be a shared list: stop before the total outgrows
                            // the budget, not after it is built.
                            self.guard(out.len() + v.as_list().len(), cx.fid, cx.span)?;
                            out.extend(v.as_list().iter().cloned());
                        }
                    }
                    self.charge(out.len(), cx.fid, cx.span)?;
                    Val::list(out)
                }
                "filter" => {
                    let f = arg(1);
                    let mut out = Vec::new();
                    for x in xs.iter() {
                        if self.pred(&f, x, cx)? {
                            out.push(x.clone());
                        }
                    }
                    self.charge(out.len(), cx.fid, cx.span)?;
                    Val::list(out)
                }
                "reduce" => {
                    let (mut acc, f) = (arg(1), arg(2));
                    for x in xs.iter() {
                        acc = self.call_value(&f, vec![acc, x.clone()], site)?;
                    }
                    acc
                }
                "any" | "all" => {
                    let f = arg(1);
                    let want = name == "any";
                    for x in xs.iter() {
                        if self.pred(&f, x, cx)? == want {
                            return Ok(Val::Bool(want));
                        }
                    }
                    Val::Bool(!want)
                }
                "find" | "findIndex" => {
                    let f = arg(1);
                    for (i, x) in xs.iter().enumerate() {
                        if self.pred(&f, x, cx)? {
                            return Ok(if name == "find" { x.clone() } else { Val::Int(i as i64) });
                        }
                    }
                    Val::None
                }
                "contains" => Val::Bool(xs.iter().any(|x| same_value_zero(x, &arg(1)))),
                "indexOf" => xs
                    .iter()
                    .position(|x| same_value_zero(x, &arg(1)))
                    .map_or(Val::None, |i| Val::Int(i as i64)),
                "lastIndexOf" => xs
                    .iter()
                    .rposition(|x| same_value_zero(x, &arg(1)))
                    .map_or(Val::None, |i| Val::Int(i as i64)),
                "slice" => {
                    let (a, b) = slice_bounds(args, xs.len());
                    self.charge(b.saturating_sub(a), cx.fid, cx.span)?;
                    Val::list(if b <= a { Vec::new() } else { xs[a..b].to_vec() })
                }
                "startsWith" => {
                    let ys = arg(1);
                    let at = arg(2).as_int().max(0) as usize;
                    let ys = ys.as_list();
                    Val::Bool(
                        at <= xs.len()
                            && xs.len() - at >= ys.len()
                            && xs[at..at + ys.len()]
                                .iter()
                                .zip(ys)
                                .all(|(p, q)| crate::value::val_eq(p, q)),
                    )
                }
                "reversed" => {
                    self.charge(xs.len(), cx.fid, cx.span)?;
                    Val::list(xs.iter().rev().cloned().collect())
                }
                "sorted" => {
                    let f = arg(1);
                    let items: Vec<Val> = xs.to_vec();
                    self.charge(items.len(), cx.fid, cx.span)?;
                    Val::list(self.merge_sort(items, &f, cx)?)
                }
                "join" => {
                    let sep = arg(1);
                    let parts: Vec<&str> = xs.iter().map(Val::as_str).collect();
                    let made = parts.iter().map(|p| p.chars().count()).sum::<usize>()
                        + sep.as_str().chars().count() * parts.len().saturating_sub(1);
                    self.guard(made, cx.fid, cx.span)?;
                    let joined = parts.join(sep.as_str());
                    self.charge(joined.chars().count(), cx.fid, cx.span)?;
                    Val::str(&joined)
                }
                "indexed" => {
                    self.charge(xs.len(), cx.fid, cx.span)?;
                    Val::list(
                        xs.iter()
                            .enumerate()
                            .map(|(i, x)| Val::Tuple(Rc::new(vec![Val::Int(i as i64), x.clone()])))
                            .collect(),
                    )
                }
                "get" => Val::opt(usize::try_from(arg(1).as_int()).ok().and_then(|i| xs.get(i)).cloned()),
                _ => {
                    unknown = true;
                    Val::Unit
                }
            })
        })();
        // An unknown name is another module's (`min`, `max`).
        if unknown { None } else { Some(r) }
    }

    /// The changing functions: `args[0]` is the list moved out of its place; it is changed in
    /// place and handed back there.
    #[inline(never)]
    fn change_list(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> R {
        let trap = |s: &Self, k| s.trap_at(cx.fid, k, cx.span);
        let max = match cx.recv_ty.map(|t| self.kind(t)) {
            Some(TyKind::List { max, .. }) => *max,
            _ => None,
        };
        let rest: Vec<Val> = args[1..].to_vec();
        let Val::List(list) = &mut args[0] else {
            return Err(self.internal(cx.fid, cx.span));
        };
        let items = Rc::make_mut(list);
        match name {
            "push" => {
                let mut made = 0;
                for v in rest {
                    if max.is_some_and(|m| items.len() as u64 >= m) {
                        return Err(trap(self, TrapKind::Capacity));
                    }
                    items.push(v);
                    made += 1;
                }
                self.charge(made, cx.fid, cx.span)?;
                Ok(Val::Unit)
            }
            "swapAt" => {
                let (i, j) = (rest[0].as_int(), rest[1].as_int());
                let n = items.len() as i64;
                if i < 0 || j < 0 || i >= n || j >= n {
                    return Err(trap(self, TrapKind::Index));
                }
                items.swap(i as usize, j as usize);
                Ok(Val::Unit)
            }
            "truncate" => {
                items.truncate(rest[0].as_int().max(0) as usize);
                Ok(Val::Unit)
            }
            "removeFirst" if !items.is_empty() => Ok(items.remove(0)),
            "removeLast" if !items.is_empty() => Ok(items.pop().unwrap_or(Val::Unit)),
            _ => Err(trap(self, TrapKind::Index)),
        }
    }

    /// `sorted`: a top-down stable merge sort, splitting at `count / 2` and taking from the
    /// right half only when `less(right, left)` (`[decide.sort]`).
    #[inline(never)]
    fn merge_sort(&mut self, mut items: Vec<Val>, less: &Val, cx: &CoreCx) -> R<Vec<Val>> {
        if items.len() <= 1 {
            return Ok(items);
        }
        let right = items.split_off(items.len() / 2);
        let (l, r) = (self.merge_sort(items, less, cx)?, self.merge_sort(right, less, cx)?);
        let mut out = Vec::with_capacity(l.len() + r.len());
        let (mut i, mut j) = (0, 0);
        while i < l.len() && j < r.len() {
            if self
                .call_value(less, vec![r[j].clone(), l[i].clone()], cx.site())?
                .as_bool()
            {
                out.push(r[j].clone());
                j += 1;
            } else {
                out.push(l[i].clone());
                i += 1;
            }
        }
        out.extend_from_slice(&l[i..]);
        out.extend_from_slice(&r[j..]);
        Ok(out)
    }

    #[inline(never)]
    fn keyed_fn(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> Option<R> {
        let key = Key(args.get(1).cloned().unwrap_or(Val::Unit));
        let item = args.get(1).cloned().unwrap_or(Val::Unit);
        let is_set = matches!(args[0], Val::Set(_));
        Some(Ok(match (name, &mut args[0]) {
            ("contains", Val::Map(m)) => Val::Bool(m.contains_key(&key)),
            ("contains", Val::Set(s)) => Val::Bool(s.contains_key(&key)),
            ("remove", Val::Map(m)) => {
                Rc::make_mut(m).remove(&key);
                Val::Unit
            }
            ("remove", Val::Set(s)) => {
                Rc::make_mut(s).remove(&key);
                Val::Unit
            }
            ("insert", Val::Set(s)) if is_set => {
                let new = Rc::make_mut(s).insert(Key(item), ()).is_none();
                if new && let Err(e) = self.charge(1, cx.fid, cx.span) {
                    return Some(Err(e));
                }
                Val::Unit
            }
            _ => return None,
        }))
    }
}

impl<T: CoreHost> ListOps for T {}
