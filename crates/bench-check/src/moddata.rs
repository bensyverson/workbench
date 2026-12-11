//! What a data file holds, read when the program is checked (`[settle.data-checked]`): whether its
//! JSON fits the type a `file` declaration gives it (`[file.json]`, `[file.missing]`), and the names a
//! `name ... from` path reaches in it (`[settle.data-strings]`). The shape check follows
//! `bench_rt::json::json_to_val`'s rules for the types a file may hold, without making a value.

use crate::checked::*;
use crate::sema::Sema;
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::PathStep;
use wb_base::Value;

/// How deep the walk goes before it stops: the reader's own limit on nesting.
const MAX_DEPTH: usize = wb_base::json::MAX_DEPTH;

/// What is wrong with `j` as a value of `ty`, with its path (`$[1].price: ...`), or `None`.
pub(crate) fn decode_problem(src: &Sources, sema: &mut Sema, ty: TyId, j: &Value) -> Option<String> {
    let mut path = String::from("$");
    walk(src, sema, ty, j, &mut path, 0).err()
}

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

fn walk(src: &Sources, sema: &mut Sema, ty: TyId, j: &Value, path: &mut String, depth: usize) -> Result<(), String> {
    let fail = |path: &str, msg: String| Err(format!("{path}: {msg}"));
    if depth > MAX_DEPTH {
        return Ok(());
    }
    let kind = sema.types.kind(ty).clone();
    let wrong = |sema: &Sema, path: &str| -> Result<(), String> {
        Err(format!("{path}: expected {}, got {}", sema.types.show(ty), found(j)))
    };
    let at = |sema: &mut Sema, seg: &str, t: TyId, v: &Value, path: &mut String| {
        let n = path.len();
        path.push_str(seg);
        let r = walk(src, sema, t, v, path, depth + 1);
        path.truncate(n);
        r
    };
    match (kind, j) {
        (TyKind::Optional(inner), _) => {
            if matches!(j, Value::Null) {
                Ok(())
            } else {
                walk(src, sema, inner, j, path, depth)
            }
        }
        (TyKind::Range { base, lo, hi }, _) => {
            walk(src, sema, base, j, path, depth)?;
            let (lo, hi) = (f64::from_bits(lo), f64::from_bits(hi));
            // The reader's test: the strings `nan`, `inf` and `-inf` are floats, and a NaN is outside any range.
            let x = match j {
                Value::Number(x) => Some(*x),
                Value::String(s) => match s.as_str() {
                    "nan" => Some(f64::NAN),
                    "inf" => Some(f64::INFINITY),
                    "-inf" => Some(f64::NEG_INFINITY),
                    _ => None,
                },
                _ => None,
            };
            match x {
                Some(x) if !(x >= lo && x <= hi) => fail(
                    path,
                    format!(
                        "{} is outside {} (the range {}...{})",
                        found(j),
                        sema.types.show(ty),
                        wb_base::json::number_text(lo),
                        wb_base::json::number_text(hi)
                    ),
                ),
                _ => Ok(()),
            }
        }
        // A 64-bit integer is a string of digits, as the reader takes it (`[num.wide]`).
        (TyKind::Int(t), Value::String(text))
            if t.bits() == 64
                && !text.starts_with('+')
                && text.parse::<i128>().is_ok_and(|v| (t.min()..=t.max()).contains(&v)) =>
        {
            Ok(())
        }
        (TyKind::Int(t), Value::Number(x)) => {
            // Below 2^53 a whole `f64` is the one integer it reads as: a 64-bit one past that is a string.
            if x.fract() == 0.0 && *x >= t.min() as f64 && *x <= t.max() as f64 && x.abs() < 9007199254740992.0 {
                Ok(())
            } else {
                fail(
                    path,
                    format!("expected {}, got {} (not a whole number in range)", t.name(), found(j)),
                )
            }
        }
        (TyKind::Float(FloatTy::F32), Value::Number(x)) if x.is_finite() => {
            // The reader's own test (`num::f32r`): a finite number that rounds to infinity is refused.
            if (*x as f32).is_infinite() {
                fail(path, format!("{} does not fit f32", found(j)))
            } else {
                Ok(())
            }
        }
        (TyKind::Float(_), Value::Number(x)) if x.is_finite() => Ok(()),
        (TyKind::Float(_), Value::String(s)) if matches!(s.as_str(), "nan" | "inf" | "-inf") => Ok(()),
        (TyKind::Bool, Value::Bool(_)) | (TyKind::String, Value::String(_)) => Ok(()),
        (TyKind::Char, Value::String(s)) if s.chars().count() == 1 => Ok(()),
        (TyKind::List { elem, max }, Value::Array(xs)) => {
            if let Some(m) = max
                && xs.len() as u64 > m
            {
                return fail(
                    path,
                    format!("{} holds at most {m} items, got {}", sema.types.show(ty), xs.len()),
                );
            }
            for (i, x) in xs.iter().enumerate() {
                at(sema, &format!("[{i}]"), elem, x, path)?;
            }
            Ok(())
        }
        (TyKind::Map(_, v, max), Value::Object(o)) => {
            if let Some(m) = max
                && o.len() as u64 > m
            {
                return fail(
                    path,
                    format!("{} holds at most {m} entries, got {}", sema.types.show(ty), o.len()),
                );
            }
            for (k, x) in o.iter() {
                at(sema, &format!("[\"{k}\"]"), v, x, path)?;
            }
            Ok(())
        }
        (TyKind::Enum(d), Value::String(s)) => {
            crate::decls::resolve_decl(src, sema, d);
            match sema.info(d) {
                Some(DeclInfo::Enum { members }) if !members.contains(s) => fail(
                    path,
                    format!(
                        "`{s}` is not a member of {} ({})",
                        sema.types.show(ty),
                        members.join(", ")
                    ),
                ),
                _ => Ok(()),
            }
        }
        (TyKind::Record(d), Value::Object(o)) => {
            crate::decls::resolve_decl(src, sema, d);
            let Some(DeclInfo::Record { fields }) = sema.info(d).cloned() else {
                return Ok(());
            };
            for (k, _) in o.iter() {
                if !fields.iter().any(|f| &f.name == k) {
                    let have = fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
                    return fail(path, format!("`{k}` is not a field here ({have})"));
                }
            }
            for f in &fields {
                match o.get(&f.name) {
                    Some(v) => at(sema, &format!(".{}", f.name), f.ty, v, path)?,
                    None => {
                        let optional = matches!(sema.types.kind(f.ty), TyKind::Optional(_));
                        if f.default.is_none() && !optional && f.derived.is_none() {
                            return Err(format!(
                                "{path}.{}: missing, and it is neither optional nor defaulted",
                                f.name
                            ));
                        }
                    }
                }
            }
            Ok(())
        }
        // A type a file cannot decode into is refused where it is declared; an error type is silent.
        (TyKind::Error | TyKind::Never | TyKind::Param(_), _) => Ok(()),
        (
            TyKind::Union(_)
            | TyKind::Tuple(_)
            | TyKind::Vec(_)
            | TyKind::VecF(_)
            | TyKind::Set(_)
            | TyKind::Bytes
            | TyKind::Func { .. },
            _,
        ) => Ok(()),
        _ => wrong(sema, path),
    }
}

/// The strings a `name ... from` path reaches in the file's JSON, each with its path in the file
/// (`$.items[2].id`), in file order.
pub(crate) fn reached(json: &Value, steps: &[PathStep]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut path = String::from("$");
    collect(json, steps, &mut path, &mut out);
    out
}

fn collect(j: &Value, steps: &[PathStep], path: &mut String, out: &mut Vec<(String, String)>) {
    let Some((step, rest)) = steps.split_first() else {
        if let Value::String(s) = j {
            out.push((s.clone(), path.clone()));
        }
        return;
    };
    let n = path.len();
    match (step, j) {
        (PathStep::Each, Value::Array(xs)) => {
            for (i, x) in xs.iter().enumerate() {
                path.push_str(&format!("[{i}]"));
                collect(x, rest, path, out);
                path.truncate(n);
            }
        }
        (PathStep::Field(f), Value::Object(o)) => {
            // A missing optional field reaches no name.
            if let Some(v) = o.get(f) {
                path.push_str(&format!(".{f}"));
                collect(v, rest, path, out);
                path.truncate(n);
            }
        }
        _ => {}
    }
}

/// What is wrong with a string as a name, if anything (`[settle.data-strings]`).
pub fn name_problem(s: &str) -> Option<&'static str> {
    let mut chars = s.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if !first_ok || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Some("is not an identifier (letters, digits and `_`, not starting with a digit)");
    }
    if s == "_" {
        return Some("is `_`, the wildcard, not an identifier");
    }
    if bench_syntax::lexer::is_reserved(s) {
        return Some("is a reserved word");
    }
    None
}
