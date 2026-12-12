//! What crosses a wire as typed C: the producer's record (or `out` value) copied member by member into
//! the arguments of the consumer's give or set, each renamed field, each constant a `.set` gives and each
//! scaled leaf along its frame path as wb-run's `carry` computes it, over `f64` and not JSON. The check
//! (`[wb.wire-fit]`, S201 to S209) proved the two sides fit exactly, so nothing is dropped, filled or
//! widened here; what has no typed copy (text, a list, an optional, a union, a name, a tuple) is refused by
//! name at export.

use super::ComposeError;
use crate::header::Scope;
use bench_check::{Checked, DeclInfo, TyId, TyKind};
use std::fmt::Write;
use wb_base::Value;
use wb_run::composed::{ConvRec, SetRec, WireRec};

type Res<T> = Result<T, ComposeError>;

fn err<T>(wire: &str, why: impl std::fmt::Display) -> Res<T> {
    Err(ComposeError(format!("the wire `{wire}` {why}")))
}

/// The record's fields in declaration order: Bench name and type.
pub fn fields_of(ck: &Checked, ty: TyId) -> Option<Vec<(String, TyId)>> {
    match ck.types.kind(strip(ck, ty)) {
        TyKind::Record(d) => match ck.decl(*d)? {
            DeclInfo::Record { fields } => Some(fields.iter().map(|f| (f.name.clone(), f.ty)).collect()),
            _ => None,
        },
        _ => None,
    }
}

/// The fields of the case `case` of a union.
pub fn case_fields(ck: &Checked, ty: TyId, case: &str) -> Option<Vec<(String, TyId)>> {
    match ck.types.kind(ty) {
        TyKind::Union(d) => match ck.decl(*d)? {
            DeclInfo::Union { cases } => cases
                .iter()
                .find(|c| c.name == case)
                .map(|c| c.fields.iter().map(|f| (f.name.clone(), f.ty)).collect()),
            _ => None,
        },
        _ => None,
    }
}

fn strip(ck: &Checked, mut ty: TyId) -> TyId {
    while let TyKind::Range { base, .. } = ck.types.kind(ty) {
        ty = *base;
    }
    ty
}

/// The C names of a record's members, as the header's one naming rule gives them.
pub fn members(names: &[String]) -> Vec<String> {
    let mut scope = Scope::new();
    names
        .iter()
        .map(|n| scope.member(n).unwrap_or_else(|_| n.clone()))
        .collect()
}

fn enum_members(ck: &Checked, ty: TyId) -> Option<Vec<String>> {
    match ck.types.kind(ty) {
        TyKind::Enum(d) => match ck.decl(*d)? {
            DeclInfo::Enum { members } => Some(members.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// A leaf's C literal for a constant `.set` gives, as bench-rt's JSON form holds it.
fn constant(ck: &Checked, wire: &str, field: &str, ty: TyId, v: &Value) -> Res<String> {
    let ty = strip(ck, ty);
    match (ck.types.kind(ty), v) {
        (TyKind::Float(_), Value::Number(x)) => Ok(format!("{x:?}")),
        (TyKind::Float(_), Value::String(s)) if s.as_str() == "inf" => Ok("(1.0 / 0.0)".into()),
        (TyKind::Float(_), Value::String(s)) if s.as_str() == "-inf" => Ok("(-1.0 / 0.0)".into()),
        (TyKind::Float(_), Value::String(s)) if s.as_str() == "nan" => Ok("(0.0 / 0.0)".into()),
        (TyKind::Int(_), Value::Number(x)) if x.fract() == 0.0 && x.abs() < 9.0e15 => Ok(format!("{}", *x as i64)),
        (TyKind::Bool, Value::Bool(b)) => Ok(b.to_string()),
        (TyKind::Enum(_), Value::String(name)) => {
            let ms = enum_members(ck, ty).unwrap_or_default();
            match ms.iter().position(|m| m == name.as_str()) {
                Some(i) => Ok(format!("{i}")),
                None => err(wire, format!("sets `{field}` to a member `{name}` its enum lacks")),
            }
        }
        _ => err(
            wire,
            format!(
                "sets `{field}`, whose type `{}` has no typed constant",
                ck.types.show(ty)
            ),
        ),
    }
}

/// A scaled leaf's expression: a point by scale and offset on its axis, a vector by scale, a quantity by the
/// scale's one magnitude (`carry`'s `convert_leaf`).
fn scaled(c: &ConvRec, axis_i: usize, x: &str) -> String {
    let axis = |v: &[f64], i: usize, missing: f64| v.get(i).or_else(|| v.first()).copied().unwrap_or(missing);
    match c.kind.as_str() {
        "quantity" => format!("{x} * {:?}", axis(&c.scale, 0, 1.0).abs()),
        "vector" => format!("{x} * {:?}", axis(&c.scale, axis_i, 1.0)),
        _ => format!(
            "{x} * {:?} + {:?}",
            axis(&c.scale, axis_i, 1.0),
            axis(&c.offset, axis_i, 0.0)
        ),
    }
}

pub struct Copier<'a> {
    pub ck: &'a Checked,
    pub wire: &'a WireRec,
    pub text: String,
}

impl Copier<'_> {
    fn conv(&self, path: &str) -> Option<&ConvRec> {
        self.wire.conversions.iter().find(|c| c.field == path)
    }

    /// Statements that assign `dst` (a C lvalue of the consumer's type `dty`) from `src` (the producer's, of
    /// `sty`); `path` is the consumer's field path, which a conversion names.
    pub fn copy(&self, out: &mut String, dst: &str, dty: TyId, src: &str, sty: TyId, path: &str) -> Res<()> {
        let ck = self.ck;
        let (d, s) = (strip(ck, dty), strip(ck, sty));
        let text = &self.text;
        let here = if path.is_empty() {
            "the value".to_string()
        } else {
            format!("`{path}`")
        };
        match (ck.types.kind(d), ck.types.kind(s)) {
            (TyKind::Float(_), TyKind::Float(_)) => {
                let value = match self.conv(path) {
                    Some(c) => scaled(c, 0, src),
                    None => src.to_string(),
                };
                let _ = writeln!(out, "  {dst} = {value};");
            }
            (TyKind::Int(_), TyKind::Int(_)) | (TyKind::Bool, TyKind::Bool) | (TyKind::Char, TyKind::Char) => {
                if self.conv(path).is_some() {
                    return err(
                        text,
                        format!("converts {here}, which is no float: a typed copy scales floats"),
                    );
                }
                let _ = writeln!(out, "  {dst} = {src};");
            }
            (TyKind::Enum(_), TyKind::Enum(_)) => {
                if enum_members(ck, d) != enum_members(ck, s) {
                    return err(
                        text,
                        format!("carries {here} between enums whose members differ in order or in name"),
                    );
                }
                let _ = writeln!(out, "  {dst} = (__typeof__({dst}))(int){src};");
            }
            (TyKind::Vec(n), TyKind::Vec(m)) | (TyKind::VecF(n), TyKind::VecF(m)) if n == m => {
                for (i, comp) in ["x", "y", "z", "w"].iter().take(usize::from(*n)).enumerate() {
                    let from = format!("{src}.{comp}");
                    let value = match self.conv(path) {
                        Some(c) => scaled(c, i, &from),
                        None => from,
                    };
                    let _ = writeln!(out, "  {dst}.{comp} = {value};");
                }
            }
            (TyKind::Record(_), TyKind::Record(_)) => {
                let (Some(df), Some(sf)) = (fields_of(ck, d), fields_of(ck, s)) else {
                    return err(text, format!("carries {here}, a record that has no fields"));
                };
                let dm = members(&df.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
                let sm = members(&sf.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
                for ((name, dt), dmem) in df.iter().zip(&dm) {
                    let Some(k) = sf.iter().position(|f| f.0 == *name) else {
                        return err(
                            text,
                            format!("carries {here} into a record with a field `{name}` the other lacks"),
                        );
                    };
                    let next = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}.{name}")
                    };
                    self.copy(
                        out,
                        &format!("{dst}.{dmem}"),
                        *dt,
                        &format!("{src}.{}", sm[k]),
                        sf[k].1,
                        &next,
                    )?;
                }
            }
            _ => {
                return err(
                    text,
                    format!(
                        "carries {here} of type `{}`, which has no typed copy (numbers, booleans, enums, vectors and records of them have)",
                        ck.types.show(d)
                    ),
                );
            }
        }
        Ok(())
    }

    /// The constant `.set` gives a top-level field of the consumer.
    pub fn assign_set(&self, out: &mut String, dst: &str, ty: TyId, set: &SetRec) -> Res<()> {
        let v = constant(self.ck, &self.wire.from, &set.field, ty, &set.value)?;
        let _ = writeln!(out, "  {dst} = (__typeof__({dst})){v};");
        Ok(())
    }

    /// A C expression: whether the item `a` and the item `b` are the same value, as the JSON values
    /// bench-rt writes compare (a NaN is `"nan"` and equals another; `-0` equals `0`).
    pub fn same(&self, a: &str, b: &str, ty: TyId, terms: &mut Vec<String>) {
        let ck = self.ck;
        let t = strip(ck, ty);
        match ck.types.kind(t) {
            TyKind::Float(_) => terms.push(format!("({a} == {b} || ({a} != {a} && {b} != {b}))")),
            TyKind::Vec(n) | TyKind::VecF(n) => {
                for comp in ["x", "y", "z", "w"].iter().take(usize::from(*n)) {
                    terms.push(format!(
                        "({a}.{comp} == {b}.{comp} || ({a}.{comp} != {a}.{comp} && {b}.{comp} != {b}.{comp}))"
                    ));
                }
            }
            TyKind::Record(_) => {
                if let Some(fs) = fields_of(ck, t) {
                    let ms = members(&fs.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
                    for ((_, ft), m) in fs.iter().zip(&ms) {
                        self.same(&format!("{a}.{m}"), &format!("{b}.{m}"), *ft, terms);
                    }
                }
            }
            _ => terms.push(format!("{a} == {b}")),
        }
    }
}
