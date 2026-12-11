//! IR values and types in bench-rt's terms: a literal or constant becomes a `Val`, and the IR's
//! type table becomes the `TyKind` table the shared primitives read (a `TyId` is a `TypeId`).

use crate::ir::Value;
use crate::types::{FloatTy, IntTy, Ty, TypeId, TypeTable};
use bench_check::{IntTy as CheckInt, TyId, TyKind};
use bench_rt::{Key, Rec, Val};
use std::rc::Rc;
use wb_base::OrderedMap;

/// How deep a literal or constant may nest before it is refused (the conversion recurses on the
/// host stack; a source literal is far shallower, a constant is built by running the program).
const MAX_VALUE_DEPTH: u32 = 512;

pub(super) fn check_int(t: IntTy) -> CheckInt {
    match t {
        IntTy::I32 => CheckInt::Int,
        IntTy::U8 => CheckInt::U8,
        IntTy::U16 => CheckInt::U16,
        IntTy::I16 => CheckInt::I16,
        IntTy::U32 => CheckInt::U32,
        IntTy::I64 => CheckInt::I64,
        IntTy::U64 => CheckInt::U64,
    }
}

fn check_float(t: FloatTy) -> bench_check::FloatTy {
    match t {
        FloatTy::F64 => bench_check::FloatTy::F64,
        FloatTy::F32 => bench_check::FloatTy::F32,
    }
}

/// The checker's kind of each IR type, indexed by `TypeId`.
pub fn kinds(types: &TypeTable) -> Vec<TyKind> {
    let id = |t: &TypeId| TyId(t.0);
    types
        .iter()
        .map(|(_, ty)| match ty {
            Ty::Int(i) => TyKind::Int(check_int(*i)),
            Ty::Float(f) => TyKind::Float(check_float(*f)),
            Ty::Bool => TyKind::Bool,
            Ty::Char => TyKind::Char,
            Ty::Str => TyKind::String,
            Ty::Bytes => TyKind::Bytes,
            Ty::Vec(v) => match v.of {
                FloatTy::F64 => TyKind::Vec(v.n),
                FloatTy::F32 => TyKind::VecF(v.n),
            },
            Ty::List { elem, max } => TyKind::List {
                elem: id(elem),
                max: max.map(u64::from),
            },
            Ty::Map { key, val, max } => TyKind::Map(id(key), id(val), max.map(u64::from)),
            Ty::Set { elem } => TyKind::Set(id(elem)),
            Ty::Tuple(items) => TyKind::Tuple(items.iter().map(id).collect()),
            Ty::Opt(t) => TyKind::Optional(id(t)),
            Ty::Record { decl, .. } => TyKind::Record(*decl),
            Ty::Enum { decl, .. } => TyKind::Enum(*decl),
            Ty::Union { decl, .. } if ty.is_name_value() => TyKind::NameValue(*decl),
            Ty::Union { decl, .. } => TyKind::Union(*decl),
            Ty::Closures { .. } => TyKind::Error,
            Ty::Unit => TyKind::Unit,
        })
        .collect()
}

fn four(xs: &[f64]) -> [f64; 4] {
    let mut a = [0.0; 4];
    for (slot, x) in a.iter_mut().zip(xs) {
        *slot = *x;
    }
    a
}

/// The run-time value of `v`, which has type `ty`; `None` when they do not match (a bad program).
pub(super) fn to_val(types: &TypeTable, ty: TypeId, v: &Value) -> Option<Val> {
    value(types, ty, v, 0)
}

fn value(types: &TypeTable, ty: TypeId, v: &Value, depth: u32) -> Option<Val> {
    if depth > MAX_VALUE_DEPTH {
        return None;
    }
    let t = types.get(ty)?;
    let sub = |ty: TypeId, v: &Value| value(types, ty, v, depth + 1);
    Some(match (t, v) {
        (Ty::Opt(_), Value::None) => Val::None,
        (Ty::Opt(inner), Value::Some(x)) => sub(*inner, x)?,
        (Ty::Opt(inner), other) => sub(*inner, other)?,
        (_, Value::Bool(b)) => Val::Bool(*b),
        (_, Value::Int(i)) => Val::Int(*i),
        (_, Value::F64(x)) => Val::F64(*x),
        (_, Value::F32(x)) => Val::F64(f64::from(*x)),
        (_, Value::Char(c)) => Val::Char(*c),
        (_, Value::Str(s)) => Val::Str(Rc::new(s.clone())),
        (_, Value::Bytes(b)) => Val::bytes(b.clone()),
        (Ty::Vec(vt), Value::Vec(xs)) => {
            let a = Rc::new(four(xs));
            match vt.of {
                FloatTy::F64 => Val::Vec(vt.n, a),
                FloatTy::F32 => Val::VecF(vt.n, a),
            }
        }
        (Ty::List { elem, .. }, Value::List(xs)) => {
            Val::list(xs.iter().map(|x| sub(*elem, x)).collect::<Option<Vec<_>>>()?)
        }
        (Ty::Tuple(items), Value::Tuple(xs)) if items.len() == xs.len() => Val::Tuple(Rc::new(
            items
                .iter()
                .zip(xs)
                .map(|(t, x)| sub(*t, x))
                .collect::<Option<Vec<_>>>()?,
        )),
        (Ty::Map { key, val, .. }, Value::Map(es)) => {
            let mut m = OrderedMap::new();
            for (k, x) in es {
                m.insert(Key(sub(*key, k)?), sub(*val, x)?);
            }
            Val::Map(Rc::new(m))
        }
        (Ty::Set { elem }, Value::Set(xs)) => {
            let mut s = OrderedMap::new();
            for x in xs {
                s.insert(Key(sub(*elem, x)?), ());
            }
            Val::Set(Rc::new(s))
        }
        (Ty::Record { decl, fields, .. }, Value::Record(xs)) if fields.len() == xs.len() => {
            let fs = fields
                .iter()
                .zip(xs)
                .map(|(f, x)| sub(f.ty, x))
                .collect::<Option<Vec<_>>>()?;
            Val::Record(Rc::new(Rec {
                decl: *decl,
                index: 0,
                fields: fs,
            }))
        }
        // A param reference: the copy is a record of the same Param type.
        (Ty::Record { .. }, Value::Param(id, x)) => match &sub(ty, x)? {
            Val::Record(r) => Val::Param(*id, r.clone()),
            _ => return None,
        },
        (Ty::Enum { decl, .. }, Value::Enum(i)) => Val::Enum(*decl, *i),
        // A typed name's value is held as its payload (transparent: the case is its form).
        (Ty::Union { cases, .. }, Value::Case(i, xs)) if t.is_name_value() && xs.len() == 1 => {
            sub(cases.get(*i as usize)?.fields[0].ty, &xs[0])?
        }
        (Ty::Union { decl, cases, .. }, Value::Case(i, xs)) => {
            let case = cases.get(*i as usize)?;
            if case.fields.len() != xs.len() {
                return None;
            }
            let fs = case
                .fields
                .iter()
                .zip(xs)
                .map(|(f, x)| sub(f.ty, x))
                .collect::<Option<Vec<_>>>()?;
            Val::Case(Rc::new(Rec {
                decl: *decl,
                index: *i,
                fields: fs,
            }))
        }
        // A closure union has no declaration: its cases are told apart by index alone
        // (`MakeCase` makes them so).
        (Ty::Closures { cases, .. }, Value::Case(i, xs)) => {
            let case = cases.get(*i as usize)?;
            if case.fields.len() != xs.len() {
                return None;
            }
            let fs = case
                .fields
                .iter()
                .zip(xs)
                .map(|(f, x)| sub(f.ty, x))
                .collect::<Option<Vec<_>>>()?;
            Val::Case(Rc::new(Rec {
                decl: CLOSURE_DECL,
                index: *i,
                fields: fs,
            }))
        }
        _ => return None,
    })
}

/// The case of a typed name's value that holds `v`: its form, as bench-rt's form byte numbers them.
pub(super) fn name_value_case(v: &Val) -> Option<u32> {
    match v {
        Val::Int(_) => Some(0),
        Val::F64(_) => Some(1),
        Val::Str(_) => Some(2),
        Val::Bool(_) => Some(3),
        Val::Char(_) => Some(4),
        _ => None,
    }
}

/// The declaration a closure union's cases carry: it has none.
pub(super) const CLOSURE_DECL: bench_check::DeclRef = bench_check::DeclRef {
    file: bench_check::FileId(u32::MAX),
    index: u32::MAX,
};
