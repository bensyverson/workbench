//! Values to and from JSON, by type: how a host passes arguments in and reads a result out.
//!
//! | Bench | JSON |
//! |---|---|
//! | integers, floats | numbers (an `f32` as its shortest decimal; `nan` and `inf` as `NaN` and `Infinity`, which `wb-base`'s reader and writer share) |
//! | `bool`, `String`, `Char` | `true`/`false`, a string, a one-character string |
//! | `[T]`, `Bytes`, `Set<T>`, tuples, `vecN` | arrays |
//! | `[String: V]` | an object; a map with other keys is an array of `[key, value]` pairs |
//! | `T?` | `null` or the value |
//! | record | an object by field name (a field with a default or an optional type may be left out) |
//! | enum | the member's name |
//! | union case | `{"case": "<name>", "<field>": ...}` |
//!
//! A function type has no JSON form.

use crate::num;
use crate::value::{Key, Rec, Val};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig, FloatTy, IntTy, TyId, TyKind};
use std::rc::Rc;
use wb_base::{OrderedMap, Value};

/// A value as JSON, read by its static type `ty`, or why it has no JSON form: JSON holds arrays
/// and objects nested `wb_base::json::MAX_DEPTH` deep and no further (its reader refuses more),
/// so a deeper value is an error. That also bounds this function's own recursion.
pub fn val_to_json(ck: &Checked, ty: TyId, v: &Val) -> Result<Value, String> {
    to_json(ck, ty, v, 0)
}

/// `depth` counts the arrays and objects around `v`.
fn to_json(ck: &Checked, ty: TyId, v: &Val, depth: usize) -> Result<Value, String> {
    let kind = ck.types.kind(ty);
    let kind = match kind {
        TyKind::Optional(inner) => {
            if matches!(v, Val::None) {
                return Ok(Value::Null);
            }
            ck.types.kind(*inner)
        }
        k => k,
    };
    let nested = matches!(
        v,
        Val::List(_) | Val::Tuple(_) | Val::Set(_) | Val::Map(_) | Val::Vec(..) | Val::Record(_) | Val::Case(_)
    );
    if nested && depth >= wb_base::json::MAX_DEPTH {
        return Err(too_deep());
    }
    let d = depth + 1;
    let each = |ty: TyId| -> Result<Vec<Value>, String> { v.as_list().iter().map(|x| to_json(ck, ty, x, d)).collect() };
    match (kind, v) {
        (_, Val::None | Val::Unit) => Ok(Value::Null),
        (TyKind::Float(FloatTy::F32), Val::F64(x)) => {
            let text = crate::fmt::js_f32(*x);
            Ok(Value::Number(text.parse::<f64>().unwrap_or(match text.as_str() {
                "inf" => f64::INFINITY,
                "-inf" => f64::NEG_INFINITY,
                _ => *x,
            })))
        }
        (_, Val::Int(i)) => Ok(Value::Number(*i as f64)),
        (_, Val::F64(x)) => Ok(Value::Number(*x)),
        (_, Val::Bool(b)) => Ok(Value::Bool(*b)),
        (_, Val::Char(c)) => Ok(Value::String(c.to_string())),
        (_, Val::Str(s)) => Ok(Value::String(s.to_string())),
        (TyKind::List { elem, .. }, Val::List(_)) => each(*elem).map(Value::Array),
        (TyKind::Bytes, Val::List(_)) => each(ck_u8()).map(Value::Array),
        (TyKind::Tuple(items), Val::Tuple(xs)) => xs
            .iter()
            .zip(items)
            .map(|(x, t)| to_json(ck, *t, x, d))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        (TyKind::Set(elem), Val::Set(s)) => s
            .keys()
            .map(|k| to_json(ck, *elem, &k.0, d))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        (TyKind::Map(k, vt), Val::Map(m)) => {
            if matches!(ck.types.kind(*k), TyKind::String) {
                let mut o = OrderedMap::new();
                for (key, val) in m.iter() {
                    o.insert(key.0.as_str().to_string(), to_json(ck, *vt, val, d)?);
                }
                Ok(Value::Object(o))
            } else {
                let mut out = Vec::new();
                for (key, val) in m.iter() {
                    if d >= wb_base::json::MAX_DEPTH {
                        return Err(too_deep());
                    }
                    out.push(Value::Array(vec![
                        to_json(ck, *k, &key.0, d + 1)?,
                        to_json(ck, *vt, val, d + 1)?,
                    ]));
                }
                Ok(Value::Array(out))
            }
        }
        (_, Val::Vec(n, a)) => Ok(Value::Array(
            a[..*n as usize].iter().map(|x| Value::Number(*x)).collect(),
        )),
        (_, Val::Record(r)) => match ck.decl(r.decl) {
            Some(DeclInfo::Record { fields }) => Ok(Value::Object(object(ck, fields, r, d)?)),
            _ => Ok(Value::Null),
        },
        (_, Val::Case(r)) => match ck.decl(r.decl) {
            Some(DeclInfo::Union { cases }) => match cases.get(r.index as usize) {
                Some(c) => {
                    let mut o = OrderedMap::new();
                    o.insert("case".to_string(), Value::String(c.name.clone()));
                    for (k, val) in object(ck, &c.fields, r, d)?.iter() {
                        o.insert(k.clone(), val.clone());
                    }
                    Ok(Value::Object(o))
                }
                None => Ok(Value::Null),
            },
            _ => Ok(Value::Null),
        },
        (_, Val::Enum(d, i)) => match ck.decl(*d) {
            Some(DeclInfo::Enum { members }) => {
                Ok(Value::String(members.get(*i as usize).cloned().unwrap_or_default()))
            }
            _ => Ok(Value::Null),
        },
        _ => Ok(Value::Null),
    }
}

fn too_deep() -> String {
    format!(
        "the value is nested deeper than JSON holds ({} levels)",
        wb_base::json::MAX_DEPTH
    )
}

fn ck_u8() -> TyId {
    bench_check::ty::U8
}

fn object(ck: &Checked, fields: &[FieldSig], r: &Rec, depth: usize) -> Result<OrderedMap<String, Value>, String> {
    let mut o = OrderedMap::new();
    for (f, v) in fields.iter().zip(&r.fields) {
        o.insert(f.name.clone(), to_json(ck, f.ty, v, depth)?);
    }
    Ok(o)
}

/// A value of type `ty` from JSON, or what is wrong with it.
pub fn json_to_val(ck: &Checked, ty: TyId, j: &Value) -> Result<Val, String> {
    let shown = || ck.types.show(ty);
    let wrong = |what: &str| format!("expected {} but found {what}", shown());
    let kind = ck.types.kind(ty);
    if let TyKind::Optional(inner) = kind {
        return if matches!(j, Value::Null) {
            Ok(Val::None)
        } else {
            json_to_val(ck, *inner, j)
        };
    }
    match (kind, j) {
        (TyKind::Int(t), Value::Number(x)) => int_from(*t, *x).ok_or_else(|| wrong(&format!("the number {x}"))),
        (TyKind::Float(f), Value::Number(x)) => Ok(Val::F64(if *f == FloatTy::F32 { num::f32r(*x) } else { *x })),
        (TyKind::Bool, Value::Bool(b)) => Ok(Val::Bool(*b)),
        (TyKind::String, Value::String(s)) => Ok(Val::str(s)),
        (TyKind::Char, Value::String(s)) => {
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => Ok(Val::Char(c)),
                _ => Err(wrong("a string that is not one character")),
            }
        }
        (TyKind::List { elem, .. }, Value::Array(xs)) => items(ck, *elem, xs).map(Val::list),
        (TyKind::Bytes, Value::Array(xs)) => items(ck, ck_u8(), xs).map(Val::list),
        (TyKind::Set(elem), Value::Array(xs)) => {
            let mut s: OrderedMap<Key, ()> = OrderedMap::new();
            for v in items(ck, *elem, xs)? {
                s.insert(Key(v), ());
            }
            Ok(Val::Set(Rc::new(s)))
        }
        (TyKind::Tuple(ts), Value::Array(xs)) if ts.len() == xs.len() => {
            let mut out = Vec::new();
            for (t, x) in ts.iter().zip(xs) {
                out.push(json_to_val(ck, *t, x)?);
            }
            Ok(Val::Tuple(Rc::new(out)))
        }
        (TyKind::Vec(n), Value::Array(xs)) if xs.len() == *n as usize => {
            let mut a = [0.0; 4];
            for (slot, x) in a.iter_mut().zip(xs) {
                *slot = x.as_f64().ok_or_else(|| wrong("a non-number component"))?;
            }
            Ok(Val::Vec(*n, Rc::new(a)))
        }
        (TyKind::Map(k, v), Value::Object(o)) if matches!(ck.types.kind(*k), TyKind::String) => {
            let mut m: OrderedMap<Key, Val> = OrderedMap::new();
            for (key, val) in o.iter() {
                m.insert(Key(Val::str(key)), json_to_val(ck, *v, val)?);
            }
            Ok(Val::Map(Rc::new(m)))
        }
        (TyKind::Map(k, v), Value::Array(pairs)) => {
            let mut m: OrderedMap<Key, Val> = OrderedMap::new();
            for p in pairs {
                match p.as_array() {
                    Some([key, val]) => {
                        m.insert(Key(json_to_val(ck, *k, key)?), json_to_val(ck, *v, val)?);
                    }
                    _ => return Err(wrong("a map entry that is not a [key, value] pair")),
                }
            }
            Ok(Val::Map(Rc::new(m)))
        }
        (TyKind::Record(d), Value::Object(o)) => match ck.decl(*d) {
            Some(DeclInfo::Record { fields }) => record(ck, *d, 0, fields, o, false).map(|r| Val::Record(Rc::new(r))),
            _ => Err(wrong("an unknown record")),
        },
        (TyKind::Enum(d), Value::String(s)) => match ck.decl(*d) {
            Some(DeclInfo::Enum { members }) => match members.iter().position(|m| m == s) {
                Some(i) => Ok(Val::Enum(*d, i as u32)),
                None => Err(format!("`{s}` is not a member of {} ({})", shown(), members.join(", "))),
            },
            _ => Err(wrong("an unknown enum")),
        },
        (TyKind::Union(d), Value::Object(o)) => match ck.decl(*d) {
            Some(DeclInfo::Union { cases }) => {
                let name = o
                    .get("case")
                    .and_then(Value::as_str)
                    .ok_or_else(|| wrong("an object with no \"case\""))?;
                let i = cases
                    .iter()
                    .position(|c| c.name == name)
                    .ok_or_else(|| format!("`{name}` is not a case of {}", shown()))?;
                record(ck, *d, i as u32, &cases[i].fields, o, true).map(|r| Val::Case(Rc::new(r)))
            }
            _ => Err(wrong("an unknown union")),
        },
        (_, Value::Null) => Err(wrong("null")),
        (_, Value::Bool(_)) => Err(wrong("a boolean")),
        (_, Value::Number(x)) => Err(wrong(&format!("the number {x}"))),
        (_, Value::String(_)) => Err(wrong("a string")),
        (_, Value::Array(_)) => Err(wrong("an array")),
        (_, Value::Object(_)) => Err(wrong("an object")),
    }
}

fn items(ck: &Checked, ty: TyId, xs: &[Value]) -> Result<Vec<Val>, String> {
    xs.iter().map(|x| json_to_val(ck, ty, x)).collect()
}

fn int_from(t: IntTy, x: f64) -> Option<Val> {
    num::float_to_int(t, x).ok().map(Val::Int)
}

fn record(
    ck: &Checked,
    decl: DeclRef,
    index: u32,
    fields: &[FieldSig],
    o: &OrderedMap<String, Value>,
    skip_case: bool,
) -> Result<Rec, String> {
    for (k, _) in o.iter() {
        if !(skip_case && k == "case") && !fields.iter().any(|f| &f.name == k) {
            return Err(format!(
                "`{k}` is not a field here ({})",
                fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    let mut out = Vec::new();
    for f in fields {
        match o.get(&f.name) {
            Some(v) => out.push(json_to_val(ck, f.ty, v).map_err(|e| format!("field `{}`: {e}", f.name))?),
            None if f.default.is_some() => out.push(default_of(ck, decl, f)?),
            None if matches!(ck.types.kind(f.ty), TyKind::Optional(_)) => out.push(Val::None),
            None => return Err(format!("the field `{}` is missing", f.name)),
        }
    }
    Ok(Rec {
        decl,
        index,
        fields: out,
    })
}

/// A field left out takes its default, run as the language runs it.
fn default_of(ck: &Checked, decl: DeclRef, f: &FieldSig) -> Result<Val, String> {
    let Some(e) = f.default else {
        return Ok(Val::None);
    };
    crate::run_default(ck, decl, e).map_err(|e| format!("the default of `{}` stopped: {e:?}", f.name))
}
