//! What a Program's language gives a run, read from the checked tree (MODULES.md "The language
//! block" and "Ports"): which hooks it has, each `step` parameter after the state and the Program
//! as a port, the state's value outputs, and the top-level params.

use crate::composed::ParamCurve;
use bench_check::{
    Checked, DeclInfo, DeclRef, Effect, FileId, HookInfo, KeptField, LanguageInfo, TyId, TyKind, keep_fields,
    kept_fields, outcome_effect, request_effect,
};
use bench_eval::Program;
use bench_rt::Val;
use bench_syntax::ast::{Decl, ExprId, ExprKind, StringPart, TypeId, TypeKind};

/// One `step` parameter after `st` and `p` (`[port.params]`).
#[derive(Clone, Debug)]
pub enum PortKind {
    /// `[<Rec> max <n>]` or `[<Union> max <n>]` (`[port.events]`, `[port.union]`): at most `max`
    /// records a step, the rest waiting (`[decide.event-overflow]`). `cases` names a union's cases,
    /// each an input of its own that shares the one queue (`[port.union]`). `case_max` is each
    /// case's own limit by case index (`[port.case-max]`), empty when the type names none.
    EventIn {
        max: usize,
        cases: Option<Vec<String>>,
        case_max: Vec<Option<usize>>,
    },
    /// `[<Rec> last <n>]` (`[port.last]`): the latest `n` records ready, the rest dropped.
    EventLast { last: usize },
    /// `inout [<Rec> max <n>]` (`[port.event-out]`): empty at each step; what it pushes is sent.
    EventOut { max: usize },
    /// `<port>: <T>` or `<port>: <T> = <default>` (`[port.value]`): read now. The default is
    /// evaluated at each step that has no value for the input, so it reads params live.
    Value { default: Option<ValueDefault> },
    /// `<port>: [<Name>: <T>]` or `[<Name>: <T>?]` (`[port.each]`): one value input for each name
    /// the Program declares, in declaration order. A log entry addresses one as `<port>.<name>`; with
    /// `optional` an unwired name reads `none`, else every name needs a value (`[port.each-required]`).
    ValueEach { names: Vec<String>, optional: bool },
    /// `<port>: [<Name>: [<Rec> max <n>]]` or `last <n>` (`[port.each-events]`): one event input for
    /// each declared name, each with its own limit (`last` keeps the latest `limit`, else `limit` is a
    /// most per step); a record waits queued, paired with its name.
    EventEach {
        names: Vec<String>,
        limit: usize,
        last: bool,
    },
    /// `t: Time` (`[port.time]`).
    Time,
    /// `rng: inout Rng` (`[port.rng]`).
    Rng,
    /// `w: WallTime` of the `host` package (`[host.date]`): the run gives it the wall clock it logged, advanced by T.
    /// `default` is what a step with no clock logged reads (the place lacks the capability); without one, the fixed date.
    Wall { default: Option<ValueDefault> },
    /// `<port>: inout Mono` or `inout Stereo` (`[audio.output]`): `channels` lists of `block` silent samples
    /// a step, written by index.
    Audio { channels: usize },
}

/// A value input's default expression, `expr` in the file of the language `decl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueDefault {
    pub decl: DeclRef,
    pub expr: ExprId,
}

/// What an event port is to the host's effects (`[host.outcome-port]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortEffect {
    /// An event output of a request record.
    Request(&'static Effect),
    /// The event input of that request's outcomes, which the host alone feeds: its cases are no inputs of their own.
    Outcome(&'static Effect),
}

/// A `step` parameter: its name, what it is, and its type (an event port's is the list's).
#[derive(Clone, Debug)]
pub struct Port {
    pub name: String,
    pub kind: PortKind,
    pub ty: TyId,
    /// The record or union of an event port; the type itself for a value input.
    pub item: TyId,
    /// The syntax node of the port's type in the language's file, which carries a frame's tag.
    pub node: TypeId,
    pub effect: Option<PortEffect>,
}

/// A value output: a field of the state marked `out` (`[port.out]`).
#[derive(Clone, Debug)]
pub struct Output {
    pub name: String,
    /// The field's index in the state record.
    pub index: usize,
    pub ty: TyId,
    /// The file of the state record, and the syntax node of the field's type (which carries a tag).
    pub file: FileId,
    pub node: TypeId,
}

/// A top-level param (`[param.make]`, `[settle.param-names]`): a value the host owns.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamInfo {
    /// Its `let`'s name.
    pub name: String,
    pub decl: DeclRef,
    /// `Param<int>` rather than `Param<f64>`.
    pub int: bool,
    /// The `in:` bounds, when they are written as number literals.
    pub range: Option<(f64, f64)>,
    /// The `///` doc above its `let`: a title line, then a description.
    pub doc: Option<String>,
    /// What it measures: the `unit:` of its `param(…)` (`[param.unit]`).
    pub unit: Option<String>,
    /// How its slider maps travel to the range: the `curve:` of its `param(…)` (`[param.curve]`).
    pub curve: ParamCurve,
}

/// What the run reads of a Program's language.
#[derive(Clone, Debug)]
pub struct Language {
    /// The language block the Program's root builder belongs to.
    pub info: LanguageInfo,
    pub step: Option<HookInfo>,
    pub has_init: bool,
    pub has_clock: bool,
    pub has_text: bool,
    pub ports: Vec<Port>,
    /// The state's type: `init`'s return type.
    pub state_ty: Option<TyId>,
    /// The state's `out` fields (`[port.out]`, `[port.out-path]`).
    pub outputs: Vec<Output>,
    /// The state's `persist` fields (`[host.persist]`).
    pub kept: Vec<KeptField>,
    /// The state's `keep` fields (`[host.keep]`).
    pub keep: Vec<KeptField>,
    pub params: Vec<ParamInfo>,
}

/// The language of the Program `name`: any Program bench-eval built, a workbench file's part `let`
/// included (`[wb.part-let]`).
pub fn language_of(ck: &Checked, program: &Program, name: &str) -> Option<Language> {
    language_at(ck, program, program.program_decl(name)?)
}

/// The `language` block of the Program `name`: a workbench's files hold several, each with its hooks.
pub(crate) fn language_decl(ck: &Checked, program: &Program, name: &str) -> Option<DeclRef> {
    let Some(DeclInfo::Const { ty }) = ck.decl(program.program_decl(name)?) else {
        return None;
    };
    let TyKind::Record(root) = ck.types.kind(*ty) else {
        return None;
    };
    ck.languages.iter().find(|l| l.root == *root).map(|l| l.decl)
}

/// The language of the Program held by the `let` `decl`: the one reader of a Program's ports, value
/// outputs and params, for a run and for the composition check alike.
pub fn language_at(ck: &Checked, program: &Program, decl: DeclRef) -> Option<Language> {
    let Some(DeclInfo::Const { ty }) = ck.decl(decl) else {
        return None;
    };
    let TyKind::Record(root) = ck.types.kind(*ty) else {
        return None;
    };
    let info = ck.languages.iter().find(|l| l.root == *root)?.clone();
    let hook = |n: &str| info.hooks.iter().find(|h| h.name == n).cloned();
    let step = hook("step");
    let init = hook("init");
    let state_ty = init.as_ref().map(|h| h.sig.ret);
    let ports = match &step {
        Some(h) => step_ports(ck, program, decl, &info, h),
        None => Vec::new(),
    };
    let outputs = state_ty.map(|t| outputs_of(ck, t)).unwrap_or_default();
    let kept = state_ty.map(|t| kept_fields(ck, t)).unwrap_or_default();
    let keep = state_ty.map(|t| keep_fields(ck, t)).unwrap_or_default();
    Some(Language {
        has_init: init.is_some(),
        has_clock: hook("clock").is_some(),
        has_text: hook("text").is_some(),
        info,
        step,
        ports,
        state_ty,
        outputs,
        kept,
        keep,
        params: params_of(ck, program),
    })
}

/// The names of `kind` the Program of the `let` `decl` declares, in the order its builder value holds
/// them (`[port.each-read]`: a loop over the port gives every declared name in declaration order).
fn declared_names(ck: &Checked, program: &Program, decl: DeclRef, info: &LanguageInfo, kind: DeclRef) -> Vec<String> {
    let (Some(Val::Record(r)), Some(sigs)) = (program.constant_value(decl), ck.builders.get(&info.root)) else {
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

fn step_ports(ck: &Checked, program: &Program, decl: DeclRef, info: &LanguageInfo, h: &HookInfo) -> Vec<Port> {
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
        } else if is_wall_time(ck, ps.ty) {
            (
                PortKind::Wall {
                    default: ps.default.map(|expr| ValueDefault { decl: info.decl, expr }),
                },
                ps.ty,
            )
        } else if core_named("Mono") {
            (PortKind::Audio { channels: 1 }, ps.ty)
        } else if core_named("Stereo") {
            (PortKind::Audio { channels: 2 }, ps.ty)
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
        } else if let TyKind::Map(k, v, _) = ck.types.kind(ps.ty)
            && let TyKind::NameKind(kd) = ck.types.kind(*k)
            && !matches!(
                ck.file(kd.file).parsed.file.decls.get(kd.index as usize),
                Some(Decl::Name { kind: nk, .. }) if nk.from.is_some()
            )
        {
            // `[port.each]`: one input for each name of the kind the Program declares.
            let names = declared_names(ck, program, decl, info, *kd);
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
            let default = ps.default.map(|expr| ValueDefault { decl: info.decl, expr });
            (PortKind::Value { default }, ps.ty)
        };
        let effect = match &kind {
            PortKind::EventOut { .. } => request_effect(ck, item).map(PortEffect::Request),
            PortKind::EventIn { .. } => outcome_effect(ck, item).map(PortEffect::Outcome),
            _ => None,
        };
        let kind = match kind {
            PortKind::EventIn { max, case_max, .. } if effect.is_some() => PortKind::EventIn {
                max,
                cases: None,
                case_max,
            },
            kind => kind,
        };
        out.push(Port {
            effect,
            name: ps.name.clone(),
            kind,
            ty: ps.ty,
            item,
            node: p.param_type,
        });
    }
    out
}

/// How many of the ready records of an event input one step takes (`[decide.event-overflow]`,
/// `[port.case-max]`): in order, until the next would pass the total `max` or its own case's limit;
/// that record and every one after it wait. `ready` gives each record's case index.
pub fn deliverable(ready: impl Iterator<Item = usize>, max: usize, case_max: &[Option<usize>]) -> usize {
    let mut taken = vec![0usize; case_max.len()];
    let mut n = 0;
    for case in ready {
        if n >= max {
            break;
        }
        if let Some(Some(m)) = case_max.get(case) {
            if taken[case] >= *m {
                break;
            }
            taken[case] += 1;
        }
        n += 1;
    }
    n
}

/// A list limit: an integer literal, or a top-level constant of the language's file.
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

/// Whether `ty` is the record `WallTime` of the built-in `host` package.
fn is_wall_time(ck: &Checked, ty: TyId) -> bool {
    let TyKind::Record(d) = ck.types.kind(ty) else {
        return false;
    };
    ck.file(d.file).pkg.as_deref() == Some("host") && ck.decl_name(*d) == Some("WallTime")
}

/// The name of the core record `ty` is (`Time`, `Rng`, `ParamF64`), if it is one.
pub fn core_record(ck: &Checked, ty: TyId) -> Option<&str> {
    let TyKind::Record(d) = ck.types.kind(ty) else {
        return None;
    };
    core_decl_name(ck, *d)
}

fn core_decl_name(ck: &Checked, d: DeclRef) -> Option<&str> {
    if d.file != ck.core_file {
        return None;
    }
    let decl = ck.file(d.file).parsed.file.decls.get(d.index as usize)?;
    Some(decl.head().name.as_str())
}

/// The state record's `out` fields, by the record declaration's AST (`[port.out]`).
fn outputs_of(ck: &Checked, state: TyId) -> Vec<Output> {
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
        .enumerate()
        .filter(|(_, (f, _))| f.out)
        .map(|(i, (f, s))| Output {
            name: f.name.clone(),
            index: i,
            ty: s.ty,
            file: d.file,
            node: f.field_type,
        })
        .collect()
}

/// The names of the top-level params (`params_of`'s), which need no build to read.
pub(crate) fn param_names(ck: &Checked) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for (fi, f) in ck.files.iter().enumerate() {
        if FileId(fi as u32) == ck.core_file {
            continue;
        }
        for (di, decl) in f.parsed.file.decls.iter().enumerate() {
            let (Decl::Const { head, .. }, Some(DeclInfo::Const { ty })) = (decl, f.decls.get(di)) else {
                continue;
            };
            if matches!(core_record(ck, *ty), Some("ParamInt" | "ParamF64")) {
                out.insert(head.name.clone());
            }
        }
    }
    out
}

/// Every top-level `let` of a user file whose type is `Param<f64>` or `Param<int>`, in file order.
fn params_of(ck: &Checked, program: &Program) -> Vec<ParamInfo> {
    let mut out = Vec::new();
    for (fi, f) in ck.files.iter().enumerate() {
        if FileId(fi as u32) == ck.core_file {
            continue;
        }
        for (di, decl) in f.parsed.file.decls.iter().enumerate() {
            let Decl::Const { head, value, .. } = decl else {
                continue;
            };
            let Some(DeclInfo::Const { ty }) = f.decls.get(di) else {
                continue;
            };
            let int = match core_record(ck, *ty) {
                Some("ParamInt") => true,
                Some("ParamF64") => false,
                _ => continue,
            };
            let decl_ref = DeclRef {
                file: FileId(fi as u32),
                index: di as u32,
            };
            out.push(ParamInfo {
                name: head.name.clone(),
                decl: decl_ref,
                int,
                range: program.param_call_bounds(FileId(fi as u32), *value),
                doc: head.doc.clone(),
                unit: param_unit(ck, decl_ref),
                curve: param_curve(ck, decl_ref),
            });
        }
    }
    out
}

/// The overrides for each param named in `set` in the checked text `ck`: its `let` and its value
/// (`Val::Int` for a `Param<int>`), as `Program::new_with_params` reads them. A name no user file's
/// `let` holds is skipped. A host that draws a Program of a text checks itself builds with these,
/// so its views read the params' values a run has set.
pub fn param_overrides(ck: &Checked, set: &[(String, f64)]) -> Vec<(DeclRef, Val)> {
    let mut out = Vec::new();
    for (fi, f) in ck.files.iter().enumerate() {
        if FileId(fi as u32) == ck.core_file {
            continue;
        }
        for (di, decl) in f.parsed.file.decls.iter().enumerate() {
            let Decl::Const { head, .. } = decl else {
                continue;
            };
            let Some(x) = set.iter().find(|(n, _)| *n == head.name) else {
                continue;
            };
            // a value played reaches the first let of its name, as the run's `set_param` does
            if out.iter().any(|(d, _): &(DeclRef, Val)| {
                matches!(ck.file(d.file).parsed.file.decls.get(d.index as usize),
                    Some(Decl::Const { head: h, .. }) if h.name == head.name)
            }) {
                continue;
            }
            let Some(DeclInfo::Const { ty }) = f.decls.get(di) else {
                continue;
            };
            let int = match core_record(ck, *ty) {
                Some("ParamInt") => true,
                Some("ParamF64") => false,
                _ => continue,
            };
            out.push((
                DeclRef {
                    file: FileId(fi as u32),
                    index: di as u32,
                },
                if int { Val::Int(x.1 as i64) } else { Val::F64(x.1) },
            ));
        }
    }
    out
}

/// The labeled argument `label` of the `param(…)` call the constant `d` is made by.
fn param_arg<'a>(ck: &'a Checked, d: DeclRef, label: &str) -> Option<(&'a bench_syntax::ast::Ast, ExprId)> {
    let file = ck.file(d.file);
    let Some(Decl::Const { value, .. }) = file.parsed.file.decls.get(d.index as usize) else {
        return None;
    };
    let ast = &file.parsed.ast;
    let ExprKind::Call { args, .. } = &ast[*value].kind else {
        return None;
    };
    args.iter()
        .find(|a| a.label.as_deref() == Some(label))
        .map(|a| (ast, a.value))
}

/// The `unit:` text of the `param(…)` a constant is made by (`[param.unit]`).
pub fn param_unit(ck: &Checked, d: DeclRef) -> Option<String> {
    let (ast, unit) = param_arg(ck, d, "unit")?;
    match &ast[unit].kind {
        ExprKind::String(parts) => match parts.as_slice() {
            [StringPart::Text { value, .. }] => Some(value.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The `curve:` of the `param(…)` a constant is made by (`[param.curve]`).
pub fn param_curve(ck: &Checked, d: DeclRef) -> ParamCurve {
    match param_arg(ck, d, "curve").map(|(ast, c)| &ast[c].kind) {
        Some(ExprKind::Dot { name, .. }) if name == "log" => ParamCurve::Log,
        _ => ParamCurve::Linear,
    }
}
