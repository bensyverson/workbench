//! A builder with one place changed (VIEWS.md `[control.to]`, "a target entry"): what a host with no text to
//! edit does where the page writes a literal. The place is named by its path address without the Program's
//! name; the value is the place's own type, read from JSON.

use crate::Program;
use crate::site::Proj;
use crate::writeback::{Seg, parse_address};
use bench_check::{DeclInfo, DeclRef, StepForm, TyId, TyKind};
use bench_rt::{Key, Rec, Val};
use std::rc::Rc;
use wb_base::Value;

/// Why a builder cannot take a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetError {
    /// The address names no place of the builder.
    NoPlace,
    /// The place is a `Param`, or inside one: a `param` entry sets it.
    Param,
    /// The place does not hold the value, and why.
    Value(String),
}

/// A place of a builder: how to walk to it, its type, and, for a list step taken whole, its counts.
struct Found {
    projs: Vec<Proj>,
    ty: TyId,
    list: Option<(Option<u64>, Option<u64>)>,
}

/// The most values an extremes sample takes of an enum or a list.
const SAMPLES: usize = 64;

impl<'a> Program<'a> {
    /// The builder `p` of the Program `program` with the place at `address` holding `value`.
    pub fn with_target(&mut self, program: &str, p: &Val, address: &str, value: &Value) -> Result<Val, TargetError> {
        let found = self.find_target(p, address)?;
        if matches!(walk(p, &found.projs), Some(Val::Param(..))) {
            return Err(TargetError::Param);
        }
        let new = match found.list {
            Some((min, max)) => {
                let Value::Array(xs) = value else {
                    return Err(TargetError::Value("it takes a list".into()));
                };
                let n = xs.len() as u64;
                if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
                    return Err(TargetError::Value(format!("{n} items: the list takes another number")));
                }
                let items = xs
                    .iter()
                    .map(|x| self.target_value(program, found.ty, x))
                    .collect::<Result<_, _>>()?;
                Val::list(items)
            }
            None => self.target_value(program, found.ty, value)?,
        };
        self.put(p, &found.projs, new)
    }

    /// Values at the extremes of the place's type, and around the value `p` holds there: what a caller tries to
    /// learn whether something (the clock) reads the place.
    pub fn target_extremes(&mut self, p: &Val, address: &str) -> Result<Vec<Value>, TargetError> {
        let found = self.find_target(p, address)?;
        let at = walk(p, &found.projs).ok_or(TargetError::NoPlace)?;
        if matches!(at, Val::Param(..)) {
            return Err(TargetError::Param);
        }
        let ck = self.m.ck;
        let now = bench_rt::json::val_to_json(ck, found.ty, &at).ok();
        if found.list.is_some() {
            return Ok(std::iter::once(Value::Array(Vec::new())).collect());
        }
        let mut out = Vec::new();
        let mut ty = found.ty;
        if let TyKind::Optional(inner) = ck.types.kind(ty) {
            out.push(Value::Null);
            ty = *inner;
        }
        match ck.types.kind(ty) {
            TyKind::Range { lo, hi, .. } => {
                out.extend([Value::Number(f64::from_bits(*lo)), Value::Number(f64::from_bits(*hi))]);
            }
            // an unranged number has no ends: its neighbors and a multiple stand in
            TyKind::Int(_) | TyKind::Float(_) => {
                let x = match &at {
                    Val::Int(i) => *i as f64,
                    Val::F64(x) => *x,
                    _ => 0.0,
                };
                out.extend([x - 1.0, x + 1.0, x * 2.0 + 1.0].map(Value::Number));
            }
            TyKind::Bool => out.extend([Value::Bool(false), Value::Bool(true)]),
            TyKind::Enum(d) => {
                if let Some(DeclInfo::Enum { members }) = ck.decl(*d) {
                    out.extend(members.iter().take(SAMPLES).map(|m| Value::string(m.clone())));
                }
            }
            TyKind::String => out.extend([Value::string(""), Value::string("x")]),
            TyKind::List { .. } => out.push(Value::Array(Vec::new())),
            _ => {}
        }
        out.extend(now);
        Ok(out)
    }

    fn target_value(&self, program: &str, ty: TyId, value: &Value) -> Result<Val, TargetError> {
        let v = self.json_to_val(program, ty, value).map_err(TargetError::Value)?;
        if !finite(&v) {
            return Err(TargetError::Value("it is not a finite number".into()));
        }
        Ok(v)
    }

    fn find_target(&self, p: &Val, address: &str) -> Result<Found, TargetError> {
        if address.is_empty() || address.starts_with(['.', '[']) {
            return Err(TargetError::NoPlace);
        }
        // `p` stands for whatever name the address leaves off
        let full = format!("p.{address}");
        let (_, segs) = parse_address(&full).ok_or(TargetError::NoPlace)?;
        let (projs, _, ty, _) = self.projections(p, &segs).ok_or(TargetError::NoPlace)?;
        let ty = ty.ok_or(TargetError::NoPlace)?;
        let ck = self.m.ck;
        let list = match (segs.as_slice(), projs.as_slice(), p) {
            ([Seg::Field(_)], [Proj::Field(i)], Val::Record(r)) => {
                match ck.builders.get(&r.decl).and_then(|steps| steps.get(*i)) {
                    Some(s) if s.form == StepForm::List => Some((s.min, s.max)),
                    Some(s) if s.form == StepForm::Map => return Err(TargetError::NoPlace),
                    _ => None,
                }
            }
            _ => None,
        };
        Ok(Found { projs, ty, list })
    }

    /// `v` with the place `projs` reaches holding `new`.
    fn put(&self, v: &Val, projs: &[Proj], new: Val) -> Result<Val, TargetError> {
        if matches!(v, Val::Param(..)) {
            return Err(TargetError::Param);
        }
        let Some((first, rest)) = projs.split_first() else {
            return Ok(new);
        };
        let ck = self.m.ck;
        match (first, v) {
            (Proj::Field(i), Val::Record(r)) => {
                if is_param(ck.core_file, r.decl, ck) {
                    return Err(TargetError::Param);
                }
                let old = r.fields.get(*i).ok_or(TargetError::NoPlace)?;
                let mut rec = Rec {
                    decl: r.decl,
                    index: r.index,
                    fields: r.fields.clone(),
                };
                rec.fields[*i] = self.put(old, rest, new)?;
                rec.refresh(ck);
                Ok(Val::Record(Rc::new(rec)))
            }
            (Proj::Key(Val::Int(k)), Val::List(xs)) => {
                let k = usize::try_from(*k).map_err(|_| TargetError::NoPlace)?;
                let old = xs.get(k).ok_or(TargetError::NoPlace)?;
                let mut items = xs.as_ref().clone();
                items[k] = self.put(old, rest, new)?;
                Ok(Val::list(items))
            }
            (Proj::Key(k), Val::Map(m)) => {
                let key = Key(k.clone());
                let old = m.get(&key).ok_or(TargetError::NoPlace)?;
                let mut map = m.as_ref().clone();
                map.insert(key, self.put(old, rest, new)?);
                Ok(Val::Map(Rc::new(map)))
            }
            _ => Err(TargetError::NoPlace),
        }
    }
}

fn is_param(core: bench_check::FileId, d: DeclRef, ck: &bench_check::Checked) -> bool {
    d.file == core
        && matches!(
            ck.file(d.file).parsed.file.decls[d.index as usize].head().name.as_str(),
            "ParamF64" | "ParamInt"
        )
}

/// What `projs` reaches in `v`.
fn walk(v: &Val, projs: &[Proj]) -> Option<Val> {
    let Some((first, rest)) = projs.split_first() else {
        return Some(v.clone());
    };
    let next = match (first, v) {
        (Proj::Field(i), Val::Record(r)) => r.fields.get(*i)?,
        (Proj::Key(Val::Int(k)), Val::List(xs)) => xs.get(usize::try_from(*k).ok()?)?,
        (Proj::Key(k), Val::Map(m)) => m.get(&Key(k.clone()))?,
        _ => return None,
    };
    walk(next, rest)
}

/// Whether every number in `v` is finite.
fn finite(v: &Val) -> bool {
    match v {
        Val::F64(x) => x.is_finite(),
        Val::Vec(_, c) | Val::VecF(_, c) => c.iter().all(|x| x.is_finite()),
        Val::List(xs) | Val::Tuple(xs) => xs.iter().all(finite),
        Val::Record(r) | Val::Case(r) => r.fields.iter().all(finite),
        _ => true,
    }
}
