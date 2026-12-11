//! Primitives: a `Prim` node is a core function by name. The string, list, map, set and math
//! functions are bench-rt's (`core_call_named`), the same code bench-eval runs; what is here is
//! what the lowering turns into a primitive that bench-eval does inline (`+` on strings and lists,
//! interpolation, constructors, a map read).
//!
//! [`call_prim`] is the one dispatch for every primitive that needs nothing of an engine but a
//! [`CoreHost`] and the type table. The budget primitives (`charge`, `reserve`, `hold`,
//! `settle`) stay here: they are the interpreter's own meter. Compiled code has each of these
//! primitives as its own lowering (bench-lir), held to this one.

use super::{Interp, Tracer};
use crate::types::{FloatTy, Ty, TypeId, TypeTable};
use bench_check::{FileId, Format, Prop, TyId, TyKind};
use bench_rt::fmt;
use bench_rt::num;
use bench_rt::{CoreCx, CoreHost, Key, R, TrapKind, Val};
use std::rc::Rc;
use wb_base::{OrderedMap, Span};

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
    pub(super) fn prim(&mut self, name: &str, result: TypeId, first: Option<TypeId>, args: Vec<Val>) -> R {
        match (name, args.as_slice()) {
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
            ("reserve", [n]) => {
                self.meter.guard(n.as_int().max(0) as usize).map_err(|k| self.trap(k))?;
                return Ok(Val::Unit);
            }
            _ => {}
        }
        let here = self.spot();
        let prog = self.prog;
        let mut args = args;
        call_prim(
            self,
            &prog.types,
            name,
            result,
            first,
            &mut args,
            (here.file, here.range),
        )
    }
}

/// Runs primitive `name` on `args` (the values of a `Prim` node whose type is `result` and whose
/// first argument's type is `first`), charging and trapping through `h` at `site`: every primitive
/// but the budget ones, which are an engine's own meter.
pub fn call_prim<H: CoreHost>(
    h: &mut H,
    types: &TypeTable,
    name: &str,
    result: TypeId,
    first: Option<TypeId>,
    args: &mut Vec<Val>,
    site: (FileId, Span),
) -> R {
    let (fid, span) = site;
    let trap = |h: &H, k| h.trap_at(fid, k, span);
    if let (Some(p), [o]) = (property_of(name), args.as_slice()) {
        return h.property(fid, span, p, o);
    }
    match (name, args.as_slice()) {
        ("get", [Val::Map(m), k]) => return Ok(Val::opt(m.get(&Key(k.clone())).cloned())),
        ("add", [_, _]) => return add(h, result, args.drain(..), site),
        ("show", [v]) => return Ok(Val::str(&print(h, types, v, first, None, site)?)),
        ("format", [v, Val::Str(spec)]) => return Ok(Val::str(&print(h, types, v, first, Some(spec), site)?)),
        ("concat", _) => {
            let mut out = String::new();
            for a in args.iter() {
                out.push_str(a.as_str());
            }
            h.charge(out.chars().count(), fid, span)?;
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
            h.charge(s.len(), fid, span)?;
            return Ok(Val::Set(Rc::new(s)));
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
                return Err(trap(h, TrapKind::NameType));
            }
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
        ("rawBytes", [v]) => return Ok(pack(v)),
        ("Bytes", [v]) => {
            let packed = pack(v);
            h.charge(bench_rt::bytes_cells(packed.as_bytes().len()), fid, span)?;
            return Ok(packed);
        }
        ("Bytes.count", [n]) => return bench_rt::core_bytes::zeroed(h, n.as_int(), fid, span),
        // The bit casts of the `Bytes` float accessors' bodies (`core_bodies.bench`): uncharged, scalar.
        ("f32FromBits", [v]) => return Ok(Val::F64(bench_rt::core_bytes::f32_from_bits(v.as_int() as u32))),
        ("f64FromBits", [lo, hi]) => {
            return Ok(Val::F64(bench_rt::core_bytes::f64_from_bits(
                lo.as_int() as u32,
                hi.as_int() as u32,
            )));
        }
        ("f32Bits", [v]) => return Ok(Val::Int(i64::from(bench_rt::core_bytes::f32_bits(v.as_f64())))),
        ("f64Half", [v, high]) => {
            return Ok(Val::Int(i64::from(bench_rt::core_bytes::f64_half(
                v.as_f64(),
                high.as_int() != 0,
            ))));
        }
        ("String.chars" | "String.utf8" | "String.units", [v]) => return string_from(h, name, v, site),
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
    h.core_call_named(name, first.map(|t| TyId(t.0)), args, &cx)
}

/// A list of `u8` (or a `Bytes`) as a `Bytes`.
fn pack(v: &Val) -> Val {
    match v {
        Val::Bytes(_) => v.clone(),
        other => Val::bytes(other.as_list().iter().map(|x| x.as_int() as u8).collect()),
    }
}

/// `+` on two strings or two lists: only what is added is a cell.
fn add<H: CoreHost>(h: &mut H, result: TypeId, mut it: std::vec::Drain<'_, Val>, (fid, span): (FileId, Span)) -> R {
    let (Some(mut a), Some(b)) = (it.next(), it.next()) else {
        return Err(h.internal(fid, span));
    };
    match (&mut a, &b) {
        (Val::Str(x), Val::Str(y)) => {
            h.charge(y.chars().count(), fid, span)?;
            Rc::make_mut(x).push_str(y);
        }
        (Val::Bytes(x), Val::Bytes(y)) => {
            Rc::make_mut(x).extend_from_slice(y);
            h.charge(bench_rt::bytes_cells(y.len()), fid, span)?;
        }
        (Val::List(x), Val::List(y)) => {
            Rc::make_mut(x).extend(y.iter().cloned());
            let max = match h.kind(TyId(result.0)) {
                TyKind::List { max, .. } => *max,
                _ => None,
            };
            if max.is_some_and(|m| x.len() as u64 > m) {
                return Err(h.trap_at(fid, TrapKind::Capacity, span));
            }
            h.charge(y.len(), fid, span)?;
        }
        _ => return Err(h.internal(fid, span)),
    }
    Ok(a)
}

fn string_from<H: CoreHost>(h: &mut H, name: &str, v: &Val, (fid, span): (FileId, Span)) -> R {
    if let ("String.utf8", Val::Bytes(b)) = (name, v) {
        h.charge(b.len(), fid, span)?;
        return Ok(String::from_utf8(b.to_vec()).map_or(Val::None, |s| Val::Str(Rc::new(s))));
    }
    let items = v.as_list();
    h.charge(items.len(), fid, span)?;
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
fn print<H: CoreHost>(
    h: &H,
    types: &TypeTable,
    v: &Val,
    ty: Option<TypeId>,
    spec: Option<&str>,
    (fid, span): (FileId, Span),
) -> R<String> {
    let f = spec.map(Format::parse).unwrap_or_default();
    // The decimals are cells the text will cost: stop before expanding them, not after.
    if let Some(n) = f.decimals {
        h.guard(n, fid, span)?;
    }
    let t = ty.and_then(|t| types.get(t));
    let f32_ty = matches!(t, Some(Ty::Float(FloatTy::F32)));
    let text = match v {
        Val::Int(i) => match (t, f.hex, f.decimals) {
            // `[str.hex]`: two's complement at the type's width; a type it cannot read is `i64`'s.
            (Some(Ty::Int(it)), Some(h), _) => fmt::to_hex(it.read(*i), it.bits(), h.upper, h.pad),
            (_, Some(h), _) => fmt::to_hex(i128::from(*i), 64, h.upper, h.pad),
            (Some(Ty::Int(it)), None, Some(n)) => fmt::int_to_fixed(it.read(*i), n),
            (_, None, Some(n)) => fmt::to_fixed(*i as f64, n),
            (Some(Ty::Int(it)), None, None) => it.read(*i).to_string(),
            (_, None, None) => i.to_string(),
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
            // An optional never nests and a present one is its plain value: an optional's type
            // still prints the member, as bench-eval does.
            let ety = match t {
                Some(Ty::Opt(inner)) => types.get(*inner),
                _ => t,
            };
            return Ok(match ety {
                Some(Ty::Enum { members, .. }) => members.get(*i as usize).cloned().unwrap_or_default(),
                _ => String::new(),
            });
        }
        other => return Ok(other.show()),
    };
    Ok(if f.commas { fmt::group_commas(&text) } else { text })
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
