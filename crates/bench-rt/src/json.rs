//! The JSON form of a value, type-directed both ways: how a host passes arguments in and reads a
//! result out, and how goldens, scripted inputs and an agent's snippets are written. One
//! definition for every engine.
//!
//! | Bench | JSON |
//! |---|---|
//! | integers | JSON integers |
//! | floats | numbers (an `f32` as the shortest decimal that reads back as that `f32`; `-0` as `-0`); `nan`, `inf`, `-inf` as the strings `"nan"`, `"inf"`, `"-inf"` |
//! | `bool`, `String`, `Char` | `true`/`false`, a string, a one-character string |
//! | `[T]`, `Bytes`, `Set<T>`, tuples, `vecN` | arrays |
//! | any map | an array of `[key, value]` pairs, in insertion order (even with `String` keys: a JSON object does not keep order) |
//! | `T?` | `null` or the value (optionals never nest, so this is unambiguous) |
//! | record | an object by field name, in field order (a field with a default or an optional type may be left out when reading) |
//! | enum | the member's name |
//! | union case | `{"<case>": {<fields>}}`, or `"<case>"` for a case with no fields |
//!
//! A function type has no JSON form. Reading is strict: a wrong shape, an unknown field, a
//! duplicate map key or set member, a list longer than its `max`, an integer that is not whole
//! or does not fit, and an `f32` outside the `f32` range are all errors, each naming where
//! (`$.rays[3].dir: expected f64, got "x"`).
//!
//! A record read for a builder type carries the three hidden parts every builder value has
//! (bench/MODULES.md `[value.name]`): JSON makes no Program and runs no chain, so they read as a
//! run-time chain without a Program does (bench-eval's `chain.rs`): the empty name, the site that
//! names none, and no item site.

use crate::num;
use crate::value::{Key, Rec, Val};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig, FloatTy, StepForm, TyId, TyKind};
use bench_syntax::ast::ExprId;
use std::rc::Rc;
use wb_base::{OrderedMap, Value};

/// Runs a field's default expression, as the language runs it, when JSON leaves the field out.
pub type DefaultFn<'a> = dyn FnMut(DeclRef, ExprId) -> Result<Val, String> + 'a;

/// Whether `text` is a name a Program declared of the kind `kind` (`[name.kind]`): the host's
/// check, since those names are made at build time, not in the checked tree.
pub type NameFn<'a> = dyn FnMut(DeclRef, &str) -> bool + 'a;

/// A value as JSON, read by its static type `ty`, or why it has no JSON form: JSON holds arrays
/// and objects nested `wb_base::json::MAX_DEPTH` deep and no further (its reader refuses more),
/// so a deeper value is an error. That also bounds this function's own recursion.
pub fn val_to_json(ck: &Checked, ty: TyId, v: &Val) -> Result<Value, String> {
    to_json(ck, ty, v, 0)
}

fn too_deep() -> String {
    format!(
        "the value is nested deeper than JSON holds ({} levels)",
        wb_base::json::MAX_DEPTH
    )
}

/// The JSON of a float: a number, or `"nan"`, `"inf"`, `"-inf"`.
fn float_json(x: f64, f32_ty: bool) -> Value {
    if x.is_nan() {
        return Value::string("nan");
    }
    if x.is_infinite() {
        return Value::string(if x > 0.0 { "inf" } else { "-inf" });
    }
    // `-0` keeps its sign (the shortest-decimal text of an `f32` zero would lose it).
    if f32_ty && x != 0.0 {
        // The shortest decimal that reads back as this `f32`.
        let text = crate::fmt::js_f32(x);
        return Value::Number(text.parse::<f64>().unwrap_or(x));
    }
    Value::Number(x)
}

/// `depth` counts the arrays and objects around `v`; a container needs `levels` more.
fn to_json(ck: &Checked, ty: TyId, v: &Val, depth: usize) -> Result<Value, String> {
    let kind = match ck.types.kind(ty) {
        TyKind::Optional(inner) => {
            if matches!(v, Val::None) {
                return Ok(Value::Null);
            }
            ck.types.kind(*inner)
        }
        k => k,
    };
    let room = |levels: usize| {
        if depth + levels > wb_base::json::MAX_DEPTH {
            Err(too_deep())
        } else {
            Ok(depth + levels)
        }
    };
    let each = |ty: TyId, xs: &[Val]| -> Result<Vec<Value>, String> {
        let d = room(1)?;
        xs.iter().map(|x| to_json(ck, ty, x, d)).collect()
    };
    match (kind, v) {
        (_, Val::None | Val::Unit) => Ok(Value::Null),
        (TyKind::Float(f), Val::F64(x)) => Ok(float_json(*x, *f == FloatTy::F32)),
        // A 64-bit integer is a string of digits: the kit's JSON holds numbers as `f64`, which keeps 53 bits.
        (TyKind::Int(t), Val::Int(i)) if t.bits() == 64 => Ok(Value::String(num::read(*t, *i).to_string())),
        (_, Val::Int(i)) => Ok(Value::Number(*i as f64)),
        (_, Val::F64(x)) => Ok(float_json(*x, false)),
        (_, Val::Bool(b)) => Ok(Value::Bool(*b)),
        (_, Val::Char(c)) => Ok(Value::String(c.to_string())),
        (_, Val::Str(s)) => Ok(Value::String(s.to_string())),
        (TyKind::List { elem, .. }, Val::List(xs)) => each(*elem, xs).map(Value::Array),
        (TyKind::Bytes, Val::Bytes(b)) => Ok(Value::Array(b.iter().map(|x| Value::Number(f64::from(*x))).collect())),
        (TyKind::Tuple(items), Val::Tuple(xs)) => {
            let d = room(1)?;
            xs.iter()
                .zip(items)
                .map(|(x, t)| to_json(ck, *t, x, d))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array)
        }
        (TyKind::Set(elem), Val::Set(s)) => {
            let d = room(1)?;
            s.keys()
                .map(|k| to_json(ck, *elem, &k.0, d))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array)
        }
        (TyKind::Map(k, vt, _), Val::Map(m)) => {
            let d = room(2)?;
            let mut out = Vec::new();
            for (key, val) in m.iter() {
                out.push(Value::Array(vec![
                    to_json(ck, *k, &key.0, d)?,
                    to_json(ck, *vt, val, d)?,
                ]));
            }
            Ok(Value::Array(out))
        }
        (_, Val::Vec(n, a)) => {
            room(1)?;
            Ok(Value::Array(
                a[..*n as usize].iter().map(|x| float_json(*x, false)).collect(),
            ))
        }
        (_, Val::VecF(n, a)) => {
            room(1)?;
            Ok(Value::Array(
                a[..*n as usize].iter().map(|x| float_json(*x, true)).collect(),
            ))
        }
        // A param reference is shown as the record it copied: JSON holds values, not ids.
        (_, Val::Record(r) | Val::Param(_, r)) => match ck.decl(r.decl) {
            Some(DeclInfo::Record { fields }) => Ok(Value::Object(object(ck, fields, r, room(1)?)?)),
            _ => Ok(Value::Null),
        },
        (_, Val::Case(r)) => match ck.decl(r.decl) {
            Some(DeclInfo::Union { cases }) => match cases.get(r.index as usize) {
                Some(c) if c.fields.is_empty() => Ok(Value::String(c.name.clone())),
                Some(c) => {
                    let mut o = OrderedMap::new();
                    o.insert(c.name.clone(), Value::Object(object(ck, &c.fields, r, room(2)?)?));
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

fn object(ck: &Checked, fields: &[FieldSig], r: &Rec, depth: usize) -> Result<OrderedMap<String, Value>, String> {
    let mut o = OrderedMap::new();
    for (i, f) in fields.iter().enumerate() {
        o.insert(f.name.clone(), to_json(ck, f.ty, &r.field(ck, i), depth)?);
    }
    Ok(o)
}

/// A value of type `ty` from JSON, or what is wrong with it and where. `defaults` runs the
/// default of a record field the JSON leaves out.
pub fn json_to_val(ck: &Checked, ty: TyId, j: &Value, defaults: &mut DefaultFn) -> Result<Val, String> {
    let mut r = Reader {
        ck,
        defaults,
        names: None,
        path: String::from("$"),
        file: false,
    };
    r.read(ty, j)
}

/// `json_to_val` for a host that holds the built program: a name of a kind a Program declares
/// (`name <Name>` with no `from`) reads from its text when `names` says the Program declared it.
/// A name of a data kind (`name <Name> from <file>...`) is checked against the file's names, as in
/// `json_to_val`, which refuses a Program-declared kind's name: it cannot know the names.
pub fn json_to_val_names(
    ck: &Checked,
    ty: TyId,
    j: &Value,
    defaults: &mut DefaultFn,
    names: &mut NameFn,
) -> Result<Val, String> {
    let mut r = Reader {
        ck,
        defaults,
        names: Some(names),
        path: String::from("$"),
        file: false,
    };
    r.read(ty, j)
}

/// A value of type `ty` from a package's data file (`[file.json]`, `[settle.file-types]`): the
/// form people write by hand, not the value encoding above. A `[String: T]` map is a JSON object
/// (its entries in file order), a key the record does not have is refused, as the checker refuses
/// it (`[settle.file-types]`), and a ranged number
/// must be in its range. The rest reads as `json_to_val` does.
pub fn file_json_to_val(ck: &Checked, ty: TyId, j: &Value, defaults: &mut DefaultFn) -> Result<Val, String> {
    let mut r = Reader {
        ck,
        defaults,
        names: None,
        path: String::from("$"),
        file: true,
    };
    r.read(ty, j)
}

struct Reader<'a, 'd> {
    ck: &'a Checked,
    defaults: &'a mut DefaultFn<'d>,
    names: Option<&'a mut NameFn<'d>>,
    path: String,
    /// Reading a data file (`file_json_to_val`) rather than the value encoding.
    file: bool,
}

/// What a JSON value is, for an error: scalars as written, containers by kind.
fn found(j: &Value) -> String {
    match j {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(x) => wb_base::json::number_text(*x),
        Value::String(s) if s.chars().count() <= 40 => wb_base::json::canonical(j),
        Value::String(_) => "a long string".into(),
        Value::Array(_) => "an array".into(),
        Value::Object(_) => "an object".into(),
    }
}

impl Reader<'_, '_> {
    fn fail(&self, msg: impl std::fmt::Display) -> String {
        format!("{}: {msg}", self.path)
    }

    fn wrong(&self, ty: TyId, j: &Value) -> String {
        self.fail(format!("expected {}, got {}", self.ck.types.show(ty), found(j)))
    }

    /// Reads inside a path segment.
    fn at<T>(&mut self, seg: &str, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> {
        let n = self.path.len();
        self.path.push_str(seg);
        let r = f(self);
        self.path.truncate(n);
        r
    }

    fn items(&mut self, ty: TyId, xs: &[Value]) -> Result<Vec<Val>, String> {
        let mut out = Vec::with_capacity(xs.len());
        for (i, x) in xs.iter().enumerate() {
            out.push(self.at(&format!("[{i}]"), |r| r.read(ty, x))?);
        }
        Ok(out)
    }

    fn float(&self, ty: TyId, f32_ty: bool, j: &Value) -> Result<f64, String> {
        let x = match j {
            Value::Number(x) if x.is_finite() => *x,
            Value::Number(_) => {
                return Err(self.fail("a non-finite number: write \"nan\", \"inf\" or \"-inf\" as a string"));
            }
            Value::String(s) => match s.as_str() {
                "nan" => f64::NAN,
                "inf" => f64::INFINITY,
                "-inf" => f64::NEG_INFINITY,
                _ => return Err(self.wrong(ty, j)),
            },
            _ => return Err(self.wrong(ty, j)),
        };
        if !f32_ty {
            return Ok(x);
        }
        let r = num::f32r(x);
        if x.is_finite() && r.is_infinite() {
            return Err(self.fail(format!("{} does not fit f32", wb_base::json::number_text(x))));
        }
        Ok(r)
    }

    fn read(&mut self, ty: TyId, j: &Value) -> Result<Val, String> {
        let ck = self.ck;
        let kind = ck.types.kind(ty);
        if let TyKind::Optional(inner) = kind {
            return if matches!(j, Value::Null) {
                Ok(Val::None)
            } else {
                self.read(*inner, j)
            };
        }
        if let TyKind::Range { base, lo, hi } = kind {
            let v = self.read(*base, j)?;
            let x = match &v {
                Val::Int(i) => *i as f64,
                Val::F64(f) => *f,
                _ => return Ok(v),
            };
            let (lo, hi) = (f64::from_bits(*lo), f64::from_bits(*hi));
            return if x >= lo && x <= hi {
                Ok(v)
            } else {
                Err(self.fail(format!(
                    "{} is outside {}",
                    wb_base::json::number_text(x),
                    ck.types.show(ty)
                )))
            };
        }
        match (kind, j) {
            (TyKind::Unit, Value::Null) => Ok(Val::Unit),
            (TyKind::Int(t), Value::String(text)) if t.bits() == 64 => match text.parse::<i128>() {
                Ok(v) if num::fits(*t, v) && !text.starts_with('+') => Ok(Val::Int(num::held(v))),
                _ => Err(self.fail(format!(
                    "expected {}, got {} (a whole number in range, written as a string of digits)",
                    ck.types.show(ty),
                    found(j)
                ))),
            },
            // A number is an `f64`: past 53 bits it may stand for another integer than the one written.
            (TyKind::Int(t), Value::Number(x)) if t.bits() == 64 && x.abs() >= num::F64_WHOLE_LIMIT => {
                Err(self.fail(format!(
                    "expected {}, got {} (a number of more than 53 bits is written as a string of digits)",
                    ck.types.show(ty),
                    found(j)
                )))
            }
            (TyKind::Int(t), Value::Number(x)) => match num::float_to_int(*t, *x) {
                Ok(i) => Ok(Val::Int(i)),
                Err(_) => Err(self.fail(format!(
                    "expected {}, got {} (not a whole number in range)",
                    ck.types.show(ty),
                    found(j)
                ))),
            },
            (TyKind::Float(f), _) => self.float(ty, *f == FloatTy::F32, j).map(Val::F64),
            (TyKind::Bool, Value::Bool(b)) => Ok(Val::Bool(*b)),
            (TyKind::String, Value::String(s)) => Ok(Val::str(s)),
            (TyKind::Char, Value::String(s)) => {
                let mut it = s.chars();
                match (it.next(), it.next()) {
                    (Some(c), None) => Ok(Val::Char(c)),
                    _ => Err(self.wrong(ty, j)),
                }
            }
            (TyKind::List { elem, max }, Value::Array(xs)) => {
                if let Some(m) = max
                    && xs.len() as u64 > *m
                {
                    return Err(self.fail(format!(
                        "{} holds at most {m} items, got {}",
                        ck.types.show(ty),
                        xs.len()
                    )));
                }
                self.items(*elem, xs).map(Val::list)
            }
            (TyKind::Bytes, Value::Array(xs)) => self
                .items(bench_check::ty::U8, xs)
                .map(|items| Val::bytes(items.iter().map(|v| v.as_int() as u8).collect())),
            (TyKind::Set(elem), Value::Array(xs)) => {
                let mut s: OrderedMap<Key, ()> = OrderedMap::new();
                for (i, v) in self.items(*elem, xs)?.into_iter().enumerate() {
                    if s.insert(Key(v), ()).is_some() {
                        return self.at(&format!("[{i}]"), |r| Err(r.fail("a duplicate set member")));
                    }
                }
                Ok(Val::Set(Rc::new(s)))
            }
            (TyKind::Tuple(ts), Value::Array(xs)) if ts.len() == xs.len() => {
                let mut out = Vec::new();
                for (i, (t, x)) in ts.iter().zip(xs).enumerate() {
                    out.push(self.at(&format!("[{i}]"), |r| r.read(*t, x))?);
                }
                Ok(Val::Tuple(Rc::new(out)))
            }
            (TyKind::Vec(n), Value::Array(xs)) if xs.len() == *n as usize => {
                let mut a = [0.0; 4];
                for (i, (slot, x)) in a.iter_mut().zip(xs).enumerate() {
                    *slot = self.at(&format!("[{i}]"), |r| r.float(bench_check::ty::F64, false, x))?;
                }
                Ok(Val::Vec(*n, Rc::new(a)))
            }
            (TyKind::VecF(n), Value::Array(xs)) if xs.len() == *n as usize => {
                let mut a = [0.0; 4];
                for (i, (slot, x)) in a.iter_mut().zip(xs).enumerate() {
                    *slot = self.at(&format!("[{i}]"), |r| r.float(bench_check::ty::F32, true, x))?;
                }
                Ok(Val::VecF(*n, Rc::new(a)))
            }
            (TyKind::Map(k, v, max), Value::Array(pairs)) => {
                let mut m: OrderedMap<Key, Val> = OrderedMap::new();
                for (i, p) in pairs.iter().enumerate() {
                    let Some([key, val]) = p.as_array() else {
                        return self.at(&format!("[{i}]"), |r| {
                            Err(r.fail(format!("expected a [key, value] pair, got {}", found(p))))
                        });
                    };
                    let key = self.at(&format!("[{i}][0]"), |r| r.read(*k, key))?;
                    let val = self.at(&format!("[{i}][1]"), |r| r.read(*v, val))?;
                    if m.insert(Key(key), val).is_some() {
                        return self.at(&format!("[{i}]"), |r| Err(r.fail("a duplicate map key")));
                    }
                }
                // Counted once the keys are known to be distinct: a repeated one is its own refusal.
                if let Some(n) = max
                    && m.len() as u64 > *n
                {
                    return Err(self.fail(format!(
                        "{} holds at most {n} entries, got {}",
                        ck.types.show(ty),
                        m.len()
                    )));
                }
                Ok(Val::Map(Rc::new(m)))
            }
            (TyKind::Map(k, v, max), Value::Object(o)) if self.file && *k == bench_check::ty::STRING => {
                if let Some(m) = max
                    && o.len() as u64 > *m
                {
                    return Err(self.fail(format!(
                        "{} holds at most {m} entries, got {}",
                        ck.types.show(ty),
                        o.len()
                    )));
                }
                let mut m: OrderedMap<Key, Val> = OrderedMap::new();
                for (key, val) in o.iter() {
                    let val = self.at(&format!("[\"{key}\"]"), |r| r.read(*v, val))?;
                    m.insert(Key(Val::str(key)), val);
                }
                Ok(Val::Map(Rc::new(m)))
            }
            (TyKind::Record(d), Value::Object(o)) => match ck.decl(*d) {
                Some(DeclInfo::Record { fields }) => {
                    let mut rec = self.record(*d, 0, fields, o)?;
                    // A builder value carries three hidden fields after its declared ones (bench-eval's
                    // chain.rs `empty_builder`): the Program's name (`[value.name]`), the site of the
                    // whole chain, and a tuple of each field's item site. JSON makes no Program and runs
                    // no chain, so a record read for a builder type gets the parts a run-time chain with
                    // no Program gets (leaf MOnZjl): the empty name, the site `-1` that names none, and
                    // the empty per-field item sites. Without them a read of `.name` or of a site
                    // indexes past the record's fields and panics.
                    if let Some(steps) = ck.builders.get(d) {
                        let mut sites = Vec::with_capacity(fields.len());
                        for sig in steps {
                            sites.push(match sig.form {
                                StepForm::Map => Val::Map(Rc::new(OrderedMap::new())),
                                StepForm::Once | StepForm::Lambda => Val::None,
                                _ => Val::List(Rc::new(Vec::new())),
                            });
                        }
                        rec.fields.push(Val::str(""));
                        rec.fields.push(Val::Int(-1));
                        rec.fields.push(Val::Tuple(Rc::new(sites)));
                    }
                    Ok(Val::Record(Rc::new(rec)))
                }
                _ => Err(self.wrong(ty, j)),
            },
            (TyKind::NameKind(d) | TyKind::TypedName(d, _), Value::String(s)) => {
                let kind = ck.file(d.file).parsed.file.decls[d.index as usize].head().name.clone();
                let known = match (ck.data_names.get(d), self.names.as_mut()) {
                    (Some(listed), _) => listed.iter().any(|n| n == s),
                    (None, Some(f)) => f(*d, s),
                    (None, None) => {
                        return Err(self.fail(format!(
                            "a {kind} is a name a Program declares, which only the built program can read"
                        )));
                    }
                };
                if known {
                    Ok(Val::str(s))
                } else {
                    Err(self.fail(format!("`{s}` is not a {kind}")))
                }
            }
            (TyKind::Enum(d), Value::String(s)) => match ck.decl(*d) {
                Some(DeclInfo::Enum { members }) => match members.iter().position(|m| m == s) {
                    Some(i) => Ok(Val::Enum(*d, i as u32)),
                    None => Err(self.fail(format!(
                        "`{s}` is not a member of {} ({})",
                        ck.types.show(ty),
                        members.join(", ")
                    ))),
                },
                _ => Err(self.wrong(ty, j)),
            },
            (TyKind::Union(d), Value::String(_) | Value::Object(_)) => {
                let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
                    return Err(self.wrong(ty, j));
                };
                let names = || cases.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ");
                let (name, body) = match j {
                    Value::String(s) => (s.as_str(), None),
                    Value::Object(o) if o.len() == 1 => {
                        let (k, v) = o.iter().next().expect("one entry");
                        (k.as_str(), Some(v))
                    }
                    _ => {
                        return Err(self.fail(format!(
                            "expected one case of {} as {{\"<case>\": {{...}}}}, got {}",
                            ck.types.show(ty),
                            found(j)
                        )));
                    }
                };
                let Some(i) = cases.iter().position(|c| c.name == name) else {
                    return Err(self.fail(format!("`{name}` is not a case of {} ({})", ck.types.show(ty), names())));
                };
                let rec = match body {
                    None if cases[i].fields.is_empty() => Rec {
                        decl: *d,
                        index: i as u32,
                        fields: Vec::new(),
                    },
                    None => return Err(self.fail(format!("case `{name}` has fields: write {{\"{name}\": {{...}}}}"))),
                    Some(Value::Object(o)) => {
                        self.at(&format!(".{name}"), |r| r.record(*d, i as u32, &cases[i].fields, o))?
                    }
                    Some(other) => {
                        return self.at(&format!(".{name}"), |r| {
                            Err(r.fail(format!("expected an object of fields, got {}", found(other))))
                        });
                    }
                };
                Ok(Val::Case(Rc::new(rec)))
            }
            _ => Err(self.wrong(ty, j)),
        }
    }

    fn record(
        &mut self,
        decl: DeclRef,
        index: u32,
        fields: &[FieldSig],
        o: &OrderedMap<String, Value>,
    ) -> Result<Rec, String> {
        for (k, _) in o.iter() {
            if !fields.iter().any(|f| &f.name == k) {
                let have = fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
                return Err(self.fail(format!("`{k}` is not a field here ({have})")));
            }
        }
        let mut out = Vec::new();
        for f in fields {
            // An `out <port> = <path>` field is read from its path, so JSON neither needs nor gives it.
            if f.derived.is_some() {
                out.push(Val::None);
                continue;
            }
            match o.get(&f.name) {
                Some(v) => out.push(self.at(&format!(".{}", f.name), |r| r.read(f.ty, v))?),
                None => match f.default {
                    Some(e) => {
                        let v = (self.defaults)(decl, e)
                            .map_err(|e| self.fail(format!("the default of `{}` stopped: {e}", f.name)))?;
                        out.push(v);
                    }
                    None if matches!(self.ck.types.kind(f.ty), TyKind::Optional(_)) => out.push(Val::None),
                    None => return Err(self.fail(format!("the field `{}` is missing", f.name))),
                },
            }
        }
        let mut rec = Rec {
            decl,
            index,
            fields: out,
        };
        rec.refresh(self.ck);
        Ok(rec)
    }
}
