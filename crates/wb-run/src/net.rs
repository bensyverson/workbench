//! The destinations a built Program holds (bench/HOST.md `[host.destination]`): its endpoints and its models. They are
//! made at build time alone, so the built constants are every destination a run may be asked to call: a `Fetch` or an
//! `Ask` naming another is refused, and `wb check` prints them.

use bench_check::{Checked, DeclInfo, DeclRef, FileId, TyId, TyKind};
use bench_eval::Program;
use bench_rt::Val;
use wb_base::Value;

/// The declaration `name` of the built-in `host` package, when the checked files use it.
fn host_decl(ck: &Checked, name: &str) -> Option<DeclRef> {
    let (file, f) = ck
        .files
        .iter()
        .enumerate()
        .find(|(_, f)| f.pkg.as_deref() == Some("host"))?;
    (0..f.decls.len() as u32)
        .map(|index| DeclRef {
            file: FileId(file as u32),
            index,
        })
        .find(|&d| ck.decl_name(d) == Some(name))
}

/// The type of the field `to` of `host`'s record `request`, when the checked files use `host`.
fn to_ty(ck: &Checked, request: &str) -> Option<TyId> {
    match ck.decl(host_decl(ck, request)?) {
        Some(DeclInfo::Record { fields }) => fields.iter().find(|f| f.name == "to").map(|f| f.ty),
        _ => None,
    }
}

/// The type of `host`'s `Endpoint`.
fn endpoint_ty(ck: &Checked) -> Option<TyId> {
    to_ty(ck, "Fetch")
}

/// Every record of the declaration `decl` that `v` holds.
fn records<'v>(v: &'v Val, decl: DeclRef, out: &mut Vec<&'v Val>) {
    match v {
        Val::Record(r) if r.decl == decl => out.push(v),
        Val::Record(r) | Val::Case(r) => r.fields.iter().for_each(|x| records(x, decl, out)),
        Val::List(xs) | Val::Tuple(xs) => xs.iter().for_each(|x| records(x, decl, out)),
        Val::Map(m) => m.values().for_each(|x| records(x, decl, out)),
        _ => {}
    }
}

/// Each `Endpoint` and then each `Model` among the built constants, once, as a log writes one.
pub fn destinations(ck: &Checked, program: &Program) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for ty in [endpoint_ty(ck), to_ty(ck, "Ask")].into_iter().flatten() {
        let TyKind::Record(decl) = ck.types.kind(ty) else {
            continue;
        };
        let mut held = Vec::new();
        for v in program.constant_values() {
            records(v, *decl, &mut held);
        }
        for v in held {
            // a destination that does not write is one no request can equal
            if let Ok(j) = bench_eval::json::val_to_json(ck, ty, v)
                && !out.contains(&j)
            {
                out.push(j);
            }
        }
    }
    out
}

/// Why one of the built constants stops the Program from running: an `Endpoint` no place would call, a `Model` with a
/// limit below 1, or a `Secret` whose name is none (`[host.endpoint]`, `[host.secret]`). It names the first such `let` and its line, and repeats
/// no value: one may be a pasted key.
pub fn refused_constant(ck: &Checked, program: &Program) -> Option<String> {
    let record = |ty: Option<TyId>| match ck.types.kind(ty?) {
        TyKind::Record(decl) => Some((ty?, *decl)),
        _ => None,
    };
    let endpoint = record(endpoint_ty(ck));
    let model = record(to_ty(ck, "Ask"));
    let secret = host_decl(ck, "Secret");
    let mut found: Vec<(DeclRef, bool, String)> = Vec::new();
    for (d, v) in program.constants() {
        for (ty, decl) in [endpoint, model].into_iter().flatten() {
            let asked = Some((ty, decl)) == model;
            let mut held = Vec::new();
            records(v, decl, &mut held);
            for r in &held {
                if let Ok(j) = bench_eval::json::val_to_json(ck, ty, r)
                    && let Some(why) = match asked {
                        true => wb_host::model_problem(&j),
                        false => wb_host::endpoint_problem(&j),
                    }
                {
                    // the `let` that makes it is told before one that only holds it
                    let holds = !matches!(v, Val::Record(x) if x.decl == decl);
                    let kind = if asked { "a `Model`" } else { "an `Endpoint`" };
                    found.push((d, holds, format!("{kind} is refused: {why}")));
                }
            }
        }
        let mut secrets = Vec::new();
        if let Some(secret) = secret {
            records(v, secret, &mut secrets);
        }
        for r in secrets {
            if let Val::Record(r) = r
                && let Some(Val::Str(name)) = r.fields.first()
                && let Some(why) = wb_host::secret_name_problem(name.as_str())
            {
                let holds = !matches!(v, Val::Record(x) if Some(x.decl) == secret);
                found.push((d, holds, format!("a `Secret` is refused: {why}")));
            }
        }
    }
    let (d, _, why) = found
        .into_iter()
        .min_by_key(|(d, holds, _)| (*holds, d.file.0, d.index))?;
    Some(format!("{why} ({})", place(ck, d)))
}

/// The `let` `d` and where it is written.
fn place(ck: &Checked, d: DeclRef) -> String {
    let name = ck.decl_name(d).unwrap_or("?");
    let line = ck.files.get(d.file.0 as usize).and_then(|f| {
        let head = f.parsed.file.decls.get(d.index as usize)?.head();
        Some(wb_base::OffsetMap::new(&f.text).position(head.span.start)?.line)
    });
    match line {
        Some(line) => format!("`let {name}` (line {line})"),
        None => format!("`let {name}`"),
    }
}
