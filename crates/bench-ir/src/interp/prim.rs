//! Primitives: a `Prim` node is a core function by name. The string, list, map, set and math
//! functions are bench-rt's (`core_call_named`), the same code bench-eval runs; what is here is
//! what the lowering turns into a primitive that bench-eval does inline (`+` on strings and lists,
//! interpolation, constructors, a map read).

use super::{Interp, Tracer};
use crate::types::{FloatTy, Ty, TypeId};
use bench_check::{Format, Prop, TyId, TyKind};
use bench_rt::fmt;
use bench_rt::num;
use bench_rt::{CoreCx, CoreHost, Key, R, TrapKind, Val};
use std::rc::Rc;
use wb_base::OrderedMap;

fn property_of(name: &str) -> Option<Prop> {
    Some(match name {
        "count" => Prop::Count,
        "first" => Prop::First,
        "last" => Prop::Last,
        "keys" => Prop::Keys,
        "values" => Prop::Values,
        "items" => Prop::Items,
        "chars" => Prop::Chars,
        "units" => Prop::Units,
        "utf8" => Prop::Utf8,
        "code" => Prop::Code,
        "isSpace" => Prop::IsSpace,
        "isDigit" => Prop::IsDigit,
        "isNan" => Prop::IsNan,
        "isFinite" => Prop::IsFinite,
        _ => return None,
    })
}

impl<T: Tracer> Interp<'_, T> {
    pub(super) fn prim(&mut self, name: &str, result: TypeId, first: Option<TypeId>, mut args: Vec<Val>) -> R {
        let here = self.spot();
        let (fid, span) = (here.file, here.range);
        if let (Some(p), [o]) = (property_of(name), args.as_slice()) {
            return self.property(fid, span, p, o);
        }
        match (name, args.as_slice()) {
            ("get", [Val::Map(m), k]) => return Ok(Val::opt(m.get(&Key(k.clone())).cloned())),
            ("add", [_, _]) => return self.add(result, args),
            ("show", [v]) => return Ok(Val::str(&self.print(v, first, None)?)),
            ("format", [v, Val::Str(spec)]) => return Ok(Val::str(&self.print(v, first, Some(spec))?)),
            ("concat", _) => {
                let mut out = String::new();
                for a in &args {
                    out.push_str(a.as_str());
                }
                self.meter.charge(out.chars().count()).map_err(|k| self.trap(k))?;
                return Ok(Val::Str(Rc::new(out)));
            }
            ("Char", [v]) => {
                return Ok(u32::try_from(v.as_int())
                    .ok()
                    .and_then(char::from_u32)
                    .map_or(Val::None, Val::Char));
            }
            ("Set", [v]) => {
                let mut s: OrderedMap<Key, ()> = OrderedMap::new();
                for x in v.as_list() {
                    s.insert(Key(x.clone()), ());
                }
                self.meter.charge(s.len()).map_err(|k| self.trap(k))?;
                return Ok(Val::Set(Rc::new(s)));
            }
            // The cells a core body stands for, charged where bench-rt charges them (a core
            // body's own pushes charge none), and the check bench-rt makes before building a batch.
            ("charge", [n]) => {
                self.meter
                    .charge(n.as_int().max(0) as usize)
                    .map_err(|k| self.trap(k))?;
                return Ok(Val::Unit);
            }
            // The keys one place walk adds, charged together once the stores that add them have run
            // (`flush_inserts`): `hold` counts them without charging, `settle` charges the count.
            ("hold", []) => {
                self.held = Some(0);
                return Ok(Val::Unit);
            }
            ("settle", []) => {
                let n = self.held.take().unwrap_or(0);
                self.meter.charge(n).map_err(|k| self.trap(k))?;
                return Ok(Val::Unit);
            }
            // `[decide.value-write]`: a `<Name>.Value` written under an untyped name must be of a type
            // the name carries (a name the table does not list passes, as a `none` does).
            ("nameType", [Val::Map(table), Val::Str(name), v]) => {
                let allowed = table.get(&Key(Val::Str(name.clone())));
                let fits = match (allowed, super::convert::name_value_case(v)) {
                    (Some(forms), Some(case)) => forms.as_list().iter().any(|f| f.as_int() == i64::from(case)),
                    (Some(_), None) => matches!(v, Val::None),
                    (None, _) => true,
                };
                if !fits {
                    return Err(self.trap(TrapKind::NameType));
                }
                return Ok(Val::Unit);
            }
            ("reserve", [n]) => {
                self.meter.guard(n.as_int().max(0) as usize).map_err(|k| self.trap(k))?;
                return Ok(Val::Unit);
            }
            // `splitBefore`'s and the `Bytes` bodies' uncharged helpers (`core_bodies.bench`).
            ("charsOf", [s]) => {
                return Ok(Val::list(s.as_str().chars().map(Val::Char).collect()));
            }
            ("joinChars", [cs, from, to]) => {
                let (a, b) = (from.as_int().max(0) as usize, to.as_int().max(0) as usize);
                let text: String = cs
                    .as_list()
                    .iter()
                    .take(b)
                    .skip(a)
                    .filter_map(|c| if let Val::Char(c) = c { Some(*c) } else { None })
                    .collect();
                return Ok(Val::str(&text));
            }
            ("rawBytes", [v]) => return Ok(v.clone()),
            ("Bytes", [v]) => {
                self.meter.charge(v.as_list().len()).map_err(|k| self.trap(k))?;
                return Ok(v.clone());
            }
            ("String.chars" | "String.utf8" | "String.units", [v]) => return self.string_from(name, v),
            (n, [v]) if n.starts_with("vec") => {
                if let Some(r) = vec_convert(n, v) {
                    return Ok(r);
                }
            }
            _ => {}
        }
        let cx = CoreCx {
            fid,
            span,
            recv_ty: first.map(|t| TyId(t.0)),
        };
        self.core_call_named(name, first.map(|t| TyId(t.0)), &mut args, &cx)
    }

    /// `+` on two strings or two lists: only what is added is a cell.
    fn add(&mut self, result: TypeId, args: Vec<Val>) -> R {
        let mut it = args.into_iter();
        let (Some(mut a), Some(b)) = (it.next(), it.next()) else {
            return Err(self.internal_here());
        };
        match (&mut a, &b) {
            (Val::Str(x), Val::Str(y)) => {
                self.meter.charge(y.chars().count()).map_err(|k| self.trap(k))?;
                Rc::make_mut(x).push_str(y);
            }
            (Val::List(x), Val::List(y)) => {
                Rc::make_mut(x).extend(y.iter().cloned());
                let max = match self.kind(TyId(result.0)) {
                    TyKind::List { max, .. } => *max,
                    _ => None,
                };
                if max.is_some_and(|m| x.len() as u64 > m) {
                    return Err(self.trap(TrapKind::Capacity));
                }
                self.meter.charge(y.len()).map_err(|k| self.trap(k))?;
            }
            _ => return Err(self.internal_here()),
        }
        Ok(a)
    }

    fn string_from(&mut self, name: &str, v: &Val) -> R {
        let items = v.as_list();
        self.meter.charge(items.len()).map_err(|k| self.trap(k))?;
        Ok(match name {
            "String.chars" => Val::str(
                &items
                    .iter()
                    .filter_map(|x| if let Val::Char(c) = x { Some(*c) } else { None })
                    .collect::<String>(),
            ),
            "String.utf8" => {
                let bytes: Vec<u8> = items.iter().map(|x| x.as_int() as u8).collect();
                String::from_utf8(bytes).map_or(Val::None, |s| Val::Str(Rc::new(s)))
            }
            _ => {
                let units: Vec<u16> = items.iter().map(|x| x.as_int() as u16).collect();
                num::decode_units(&units).map_or(Val::None, |s| Val::Str(Rc::new(s)))
            }
        })
    }

    /// `[settle.print-word]`: a value as text in an interpolation, with its format `spec`.
    fn print(&self, v: &Val, ty: Option<TypeId>, spec: Option<&str>) -> R<String> {
        let f = spec.map(Format::parse).unwrap_or_default();
        // The decimals are cells the text will cost: stop before expanding them, not after.
        if let Some(n) = f.decimals {
            self.meter.guard(n).map_err(|k| self.trap(k))?;
        }
        let t = ty.and_then(|t| self.prog.types.get(t));
        let f32_ty = matches!(t, Some(Ty::Float(FloatTy::F32)));
        let text = match v {
            Val::Int(i) => match f.decimals {
                Some(n) => fmt::to_fixed(*i as f64, n),
                None => i.to_string(),
            },
            Val::F64(x) => match f.decimals {
                Some(n) => fmt::to_fixed(*x, n),
                None if f32_ty => fmt::js_f32(*x),
                None => fmt::js_f64(*x),
            },
            Val::Str(s) => return Ok(s.to_string()),
            Val::Char(c) => return Ok(c.to_string()),
            Val::Bool(b) => return Ok(b.to_string()),
            Val::Enum(_, i) => {
                return Ok(match t {
                    Some(Ty::Enum { members, .. }) => members.get(*i as usize).cloned().unwrap_or_default(),
                    _ => String::new(),
                });
            }
            other => return Ok(other.show()),
        };
        Ok(if f.commas { fmt::group_commas(&text) } else { text })
    }
}

/// `vec3f(v)` (to `f32` components) and `vec3(v)` (back to `f64`).
fn vec_convert(name: &str, v: &Val) -> Option<Val> {
    let digits = name.strip_prefix("vec")?;
    let n: u8 = digits.trim_end_matches('f').parse().ok()?;
    match v {
        Val::Vec(_, a) if digits.ends_with('f') => Some(Val::VecF(n, Rc::new(a.map(num::f32r)))),
        Val::VecF(_, a) if !digits.ends_with('f') => Some(Val::Vec(n, a.clone())),
        _ => None,
    }
}
