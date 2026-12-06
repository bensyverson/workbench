//! A part, read from its built Program: its language's ports, value outputs and clock. The port
//! reading follows wb-run's `ports.rs` (`step_ports`), which is private and finds a Program only by a
//! `pub let`; a part's `let` is no `pub` in a workbench file, so it is read again here by its `let`.

use bench_check::{Checked, DeclInfo, DeclRef, FileId, LanguageInfo, TyId, TyKind};
use bench_eval::Program;
use bench_rt::Outcome;
use bench_rt::value::Val;
use bench_syntax::ast::{Decl, ExprId, ExprKind, TypeId, TypeKind};
use wb_run::{Clock, Port, PortKind, Seconds};

/// A `step` port with the syntax node of its type, which carries a frame's tag.
#[derive(Clone, Debug)]
pub struct PortInfo {
    pub port: Port,
    pub file: FileId,
    pub node: Option<TypeId>,
}

/// A value output: a state's `out` field.
#[derive(Clone, Debug)]
pub struct OutInfo {
    pub name: String,
    pub ty: TyId,
    pub file: FileId,
    pub node: Option<TypeId>,
}

#[derive(Clone, Debug)]
pub struct PartInfo {
    pub name: String,
    pub language: LanguageInfo,
    /// The package the part's language is declared in.
    pub package: String,
    pub ports: Vec<PortInfo>,
    pub outs: Vec<OutInfo>,
    /// `None` when `clock` could not be read (S128).
    pub clock: Result<Clock, String>,
    /// The top-level params the part's chain holds (`[wb.params]`).
    pub holds: Vec<DeclRef>,
}

fn language_of(ck: &Checked, decl: DeclRef) -> Option<&LanguageInfo> {
    let Some(DeclInfo::Const { ty }) = ck.decl(decl) else {
        return None;
    };
    let TyKind::Record(root) = ck.types.kind(*ty) else {
        return None;
    };
    ck.languages.iter().find(|l| l.root == *root)
}

/// Reads the part `name`.
pub fn read(ck: &Checked, program: &mut Program, name: &str) -> Result<PartInfo, String> {
    let decl = program
        .program_decl(name)
        .ok_or_else(|| format!("`{name}` is no Program"))?;
    let language = language_of(ck, decl)
        .ok_or_else(|| format!("`{name}` has no language"))?
        .clone();
    let package = ck.file(language.decl.file).path.clone();
    let hook = |n: &str| language.hooks.iter().find(|h| h.name == n);
    let step = hook("step");
    let state_ty = hook("init").map(|h| h.sig.ret);
    let ports = match step {
        Some(h) => step_ports(ck, program, name, &language, h),
        None => Vec::new(),
    };
    let outs = state_ty.map(|t| outs_of(ck, t)).unwrap_or_default();
    let value = program.program_value(name).cloned();
    let clock = match (hook("clock"), value.clone()) {
        (None, _) => Ok(Clock::Demand),
        (Some(_), Some(v)) => match program.hook_of(language.decl, "clock", vec![v]) {
            Ok(r) => match r.outcome {
                Outcome::Value(v) => clock_of(ck, &v),
                Outcome::Failed(_) => Err("`clock` failed".to_string()),
            },
            Err(e) => Err(format!("`clock` stopped: {e:?}")),
        },
        _ => Err("the part has no value".to_string()),
    };
    let mut holds = Vec::new();
    if let Some(v) = &value {
        held_params(ck, v, &mut holds, 0);
    }
    Ok(PartInfo {
        name: name.to_string(),
        language,
        package,
        ports,
        outs,
        clock,
        holds,
    })
}

/// The top-level params a value holds, found by walking it (a `Param` held in a field is an id).
fn held_params(ck: &Checked, v: &Val, out: &mut Vec<DeclRef>, depth: usize) {
    if depth > 64 {
        return;
    }
    match v {
        Val::Param(id, _) => {
            if let Some(d) = ck.const_order.get(id.index())
                && !out.contains(d)
            {
                out.push(*d);
            }
        }
        Val::Record(r) | Val::Case(r) => r.fields.iter().for_each(|f| held_params(ck, f, out, depth + 1)),
        Val::List(xs) | Val::Tuple(xs) => xs.iter().for_each(|f| held_params(ck, f, out, depth + 1)),
        _ => {}
    }
}

/// The `Clock` value `clock` gave (`[settle.kit-types]`): the same reading as wb-run's.
fn clock_of(ck: &Checked, v: &Val) -> Result<Clock, String> {
    let bad = || format!("`clock` gave {}, which is no Clock", v.show());
    let Val::Case(r) = v else { return Err(bad()) };
    let Some(DeclInfo::Union { cases }) = ck.decl(r.decl) else {
        return Err(bad());
    };
    match cases.get(r.index as usize).map(|c| c.name.as_str()) {
        Some("tick") => {
            let x = r.fields.first().map_or(f64::NAN, Val::as_f64);
            match Seconds::from_f64(x).filter(|s| !s.is_zero()) {
                Some(period) if x > 0.0 => Ok(Clock::Tick(period)),
                _ => Err(format!(
                    "its clock is `.tick({x})`, which never steps: a tick takes a period above 0 (at least a microsecond) and finite"
                )),
            }
        }
        Some("frame") => Ok(Clock::Frame),
        Some("demand") => Ok(Clock::Demand),
        _ => Err(bad()),
    }
}

/// The state record's `out` fields.
fn outs_of(ck: &Checked, state: TyId) -> Vec<OutInfo> {
    let TyKind::Record(d) = ck.types.kind(state) else {
        return Vec::new();
    };
    let (Some(Decl::Record { fields, .. }), Some(DeclInfo::Record { fields: sigs })) =
        (ck.file(d.file).parsed.file.decls.get(d.index as usize), ck.decl(*d))
    else {
        return Vec::new();
    };
    fields
        .iter()
        .zip(sigs)
        .filter(|(f, _)| f.out)
        .map(|(f, s)| OutInfo {
            name: f.name.clone(),
            ty: s.ty,
            file: d.file,
            node: Some(f.field_type),
        })
        .collect()
}

fn limit_of(ck: &Checked, program: &Program, file: FileId, e: ExprId) -> Option<usize> {
    let f = ck.file(file);
    match &f.parsed.ast[e].kind {
        ExprKind::Int { value, .. } if *value >= 0.0 => Some(*value as usize),
        ExprKind::Ident(n) => {
            let index = f
                .parsed
                .file
                .decls
                .iter()
                .position(|d| matches!(d, Decl::Const { head, .. } if &head.name == n))?;
            let v = program.constant_value(DeclRef {
                file,
                index: index as u32,
            })?;
            usize::try_from(v.as_int()).ok()
        }
        _ => None,
    }
}

fn core_record(ck: &Checked, ty: TyId) -> Option<&str> {
    let TyKind::Record(d) = ck.types.kind(ty) else {
        return None;
    };
    if d.file != ck.core_file {
        return None;
    }
    Some(
        ck.file(d.file)
            .parsed
            .file
            .decls
            .get(d.index as usize)?
            .head()
            .name
            .as_str(),
    )
}

/// The names of `kind` the Program `name` declares (`[port.each-read]`).
fn declared_names(ck: &Checked, program: &Program, name: &str, info: &LanguageInfo, kind: DeclRef) -> Vec<String> {
    let (Some(Val::Record(r)), Some(sigs)) = (program.program_value(name), ck.builders.get(&info.root)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (sig, field) in sigs.iter().zip(&r.fields) {
        if sig.kind.map(|k| ck.types.kind(k)) != Some(&TyKind::NameKind(kind)) {
            continue;
        }
        match field {
            Val::List(xs) => out.extend(xs.iter().filter_map(|x| match x {
                Val::Str(s) => Some(s.to_string()),
                _ => None,
            })),
            Val::Map(m) => out.extend(m.keys().filter_map(|k| match &k.0 {
                Val::Str(s) => Some(s.to_string()),
                _ => None,
            })),
            _ => {}
        }
    }
    out
}

fn step_ports(
    ck: &Checked,
    program: &Program,
    name: &str,
    info: &LanguageInfo,
    h: &bench_check::HookInfo,
) -> Vec<PortInfo> {
    let file = ck.file(info.decl.file);
    let ast = &file.parsed.ast;
    let Some(Decl::Language { hooks, .. }) = file.parsed.file.decls.get(info.decl.index as usize) else {
        return Vec::new();
    };
    let Some(f) = hooks.get(h.index as usize) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (p, ps) in f.params.iter().zip(&h.sig.params).skip(2) {
        let core_named = |n: &str| core_record(ck, ps.ty) == Some(n);
        let (kind, item) = if core_named("Time") {
            (PortKind::Time, ps.ty)
        } else if core_named("Rng") {
            (PortKind::Rng, ps.ty)
        } else if let TypeKind::List { max, last, .. } = &ast[p.param_type].kind
            && let TyKind::List { elem, max: ty_max } = ck.types.kind(ps.ty)
            && matches!(ck.types.kind(*elem), TyKind::Record(_) | TyKind::Union(_))
        {
            let limit = |e: &Option<ExprId>| {
                e.and_then(|e| limit_of(ck, program, info.decl.file, e))
                    .or(ty_max.map(|m| m as usize))
                    .unwrap_or(0)
            };
            let kind = if p.inout {
                PortKind::EventOut { max: limit(max) }
            } else if last.is_some() {
                PortKind::EventLast { last: limit(last) }
            } else {
                let cases: Option<Vec<String>> = match ck.types.kind(*elem) {
                    TyKind::Union(u) => match ck.decl(*u) {
                        Some(DeclInfo::Union { cases }) => Some(cases.iter().map(|c| c.name.clone()).collect()),
                        _ => None,
                    },
                    _ => None,
                };
                let case_max = match (&cases, &ast[p.param_type].kind) {
                    (Some(names), TypeKind::List { cases: limits, .. }) if !limits.is_empty() => names
                        .iter()
                        .map(|n| {
                            limits
                                .iter()
                                .find(|c| &c.name == n)
                                .and_then(|c| limit_of(ck, program, info.decl.file, c.max))
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                PortKind::EventIn {
                    max: limit(max),
                    cases,
                    case_max,
                }
            };
            (kind, *elem)
        } else if let TyKind::Map(k, v) = ck.types.kind(ps.ty)
            && let TyKind::NameKind(kd) = ck.types.kind(*k)
            && !matches!(
                ck.file(kd.file).parsed.file.decls.get(kd.index as usize),
                Some(Decl::Name { kind: nk, .. }) if nk.from.is_some()
            )
        {
            let names = declared_names(ck, program, name, info, *kd);
            let inner = ck.types.optional_inner(*v).unwrap_or(*v);
            match (ck.types.kind(inner), &ast[p.param_type].kind) {
                (TyKind::List { elem, .. }, TypeKind::Map { value, .. })
                    if matches!(ck.types.kind(*elem), TyKind::Record(_) | TyKind::Union(_)) =>
                {
                    let (max, last) = match &ast[*value].kind {
                        TypeKind::List { max, last, .. } => (*max, *last),
                        _ => (None, None),
                    };
                    let bound = last
                        .or(max)
                        .and_then(|e| limit_of(ck, program, info.decl.file, e))
                        .unwrap_or(0);
                    (
                        PortKind::EventEach {
                            names,
                            limit: bound,
                            last: last.is_some(),
                        },
                        *elem,
                    )
                }
                _ => (
                    PortKind::ValueEach {
                        names,
                        optional: inner != *v,
                    },
                    inner,
                ),
            }
        } else {
            let default = ps.default.map(|expr| wb_run::ValueDefault { decl: info.decl, expr });
            (PortKind::Value { default }, ps.ty)
        };
        out.push(PortInfo {
            port: Port {
                name: ps.name.clone(),
                kind,
                ty: ps.ty,
                item,
            },
            file: info.decl.file,
            node: Some(p.param_type),
        });
    }
    out
}
