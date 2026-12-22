//! Builder declarations (MODULES.md "Builders"): each field's form (`StepSig`) and the type a
//! hook reads it as (`[value.fields]`). A builder is a record to the rest of the checker: its
//! `DeclInfo::Record` holds the read types, and the steps are kept beside it in `Sema::builders`.

use crate::checked::*;
use crate::codes;
use crate::sema::Sema;
use crate::source::Sources;
use crate::ty::*;
use crate::typeres::{const_int, resolve_type};
use bench_syntax::ast::*;

pub(crate) fn resolve_builder(src: &Sources, sema: &mut Sema, d: DeclRef, fields: &[Field]) -> DeclInfo {
    let file = d.file;
    let mut sigs: Vec<FieldSig> = Vec::new();
    let mut steps: Vec<StepSig> = Vec::new();
    for f in fields {
        if sigs.iter().any(|s| s.name == f.name) {
            sema.err(
                file,
                codes::DUPLICATE_DECL,
                f.span,
                format!("The field `{}` is declared twice.", f.name),
                "",
            );
            continue;
        }
        if matches!(f.name.as_str(), "in" | "out" | "frame") {
            sema.err(
                file,
                codes::BUILDER_STEP,
                f.span,
                format!(
                    "A builder has no field called `{}`: a Program value's handles use it (`<part>.in`, `<part>.out`, `<part>.frame`).",
                    f.name
                ),
                "Name the field for its step, such as `input`.",
            );
            continue;
        }
        if f.name == "name" {
            sema.err(
                file,
                codes::BUILDER_STEP,
                f.span,
                "A builder has no field called `name`: every builder value already has `name`, the Program's."
                    .to_string(),
                "Name the field for its step, such as `title`.",
            );
            continue;
        }
        let (read, step) = field_step(src, sema, file, f);
        sigs.push(FieldSig {
            name: f.name.clone(),
            ty: read,
            default: f.default,
            declares: false,
            derived: None,
        });
        steps.push(step);
    }
    sema.builders.insert(d, steps);
    DeclInfo::Record { fields: sigs }
}

/// The limits written in a list's or map's brackets.
fn limit(src: &Sources, file: FileId, e: Option<ExprId>) -> Option<u64> {
    e.and_then(|e| const_int(src, file, e, 0))
}

fn field_step(src: &Sources, sema: &mut Sema, file: FileId, f: &Field) -> (TyId, StepSig) {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut node = f.field_type;
    // `<T>? = none` writes what leaving the step out already holds: no default of its own.
    let written = matches!(ast[node].kind, TypeKind::Optional(_));
    let default = f
        .default
        .filter(|d| !(written && matches!(ast[*d].kind, ExprKind::None)));
    let mut optional = default.is_some();
    if let TypeKind::Optional(inner) = &ast[node].kind {
        optional = true;
        node = *inner;
        if matches!(ast[node].kind, TypeKind::List { .. } | TypeKind::Map { .. }) {
            sema.err(
                file,
                codes::BUILDER_STEP,
                f.span,
                "A list or map field is never optional: no call already gives an empty one.".to_string(),
                "Remove the `?`.",
            );
        }
    }
    let mut step = StepSig {
        name: f.name.clone(),
        form: StepForm::Once,
        item: None,
        kind: None,
        named_ty: None,
        required: !optional,
        min: None,
        max: None,
    };
    // A kind of name, from `<Name>` or `<Name><f64>` (which also fixes the names' type).
    let name_kind = |sema: &mut Sema, t: TyId| -> Option<(TyId, Option<TyId>)> {
        match sema.types.kind(t).clone() {
            TyKind::NameKind(_) => Some((t, None)),
            TyKind::TypedName(d, x) => Some((sema.types.intern(TyKind::NameKind(d)), Some(x))),
            _ => None,
        }
    };
    match &ast[node].kind {
        TypeKind::List { elem, max, min, .. } => {
            step.min = limit(src, file, *min);
            step.max = limit(src, file, *max);
            step.required = false;
            if let TypeKind::New(inner) = &ast[*elem].kind {
                let k = resolve_type(src, sema, file, &[], *inner);
                step.form = StepForm::New;
                let nk = name_kind(sema, k);
                if nk.is_none() && k != ERROR {
                    let shown = sema.types.show(k);
                    sema.err(
                        file,
                        codes::NAME_KIND,
                        ast[*inner].span,
                        format!("`new {shown}` declares a name, and `{shown}` is not a kind of name."),
                        "Declare the kind with `name <Name>` and write `[new <Name>]`.",
                    );
                }
                step.kind = nk.map(|(t, _)| t);
                step.named_ty = nk.and_then(|(_, x)| x);
                // Read with the declaring field's typed names, as a map's keys are (`[typed.declaring-field]`).
                let read = sema.types.list(k);
                return (read, step);
            }
            let et = resolve_type(src, sema, file, &[], *elem);
            if matches!(sema.types.kind(et), TyKind::Union(_)) {
                step.form = StepForm::UnionList;
                step.item = Some(et);
            } else if let Some((k, _)) = name_kind(sema, et) {
                step.form = StepForm::Names;
                step.kind = Some(k);
                return (sema.types.list(k), step);
            } else {
                step.form = StepForm::List;
                step.item = Some(et);
            }
            // The read keeps the declared `max`, so a `.points(to: (p) => p.<list>)` finds its bound.
            let read = match step.max {
                Some(max) => sema.types.intern(TyKind::List {
                    elem: et,
                    max: Some(max),
                }),
                None => sema.types.list(et),
            };
            (read, step)
        }
        TypeKind::Map {
            key, value, max, min, ..
        } => {
            step.min = limit(src, file, *min);
            step.max = limit(src, file, *max);
            step.required = false;
            let (k, v) = crate::typeres::resolve_map_parts(src, sema, file, &[], *key, *value);
            step.form = StepForm::Map;
            let nk = name_kind(sema, k);
            step.kind = nk.map(|(t, _)| t);
            step.named_ty = nk.and_then(|(_, x)| x);
            step.item = Some(v);
            // The map reads with the declaring field's typed key, so a loop over it hands out typed names
            // (`[typed.declaring-field]`).
            (sema.types.map_max(k, v, step.max), step)
        }
        TypeKind::Func { .. } => {
            let t = resolve_type(src, sema, file, &[], node);
            step.form = StepForm::Lambda;
            step.item = Some(t);
            // A defaulted field always holds a function, so it reads as one (like the other forms).
            let read = if optional && default.is_none() {
                sema.types.intern(TyKind::Optional(t))
            } else {
                t
            };
            (read, step)
        }
        _ => {
            let t = resolve_type(src, sema, file, &[], node);
            step.item = Some(t);
            // An alias of an optional (`type Maybe = String?`) is as optional as a written `?`.
            if sema.types.optional_inner(t).is_some() {
                step.required = false;
            }
            let read = if default.is_none() && optional && t != ERROR {
                sema.types.optional(t).unwrap_or(t)
            } else {
                t
            };
            (read, step)
        }
    }
}

/// A builder's step names are its field names, the case names of its union-list fields and the
/// step functions whose first parameter takes it; they must all differ (`[settle.builder-names]`).
pub(crate) fn check_builder_names(src: &Sources, sema: &mut Sema, d: DeclRef, head: &Head) {
    let file = d.file;
    let parsed = &src.files[file.0 as usize].parsed;
    let ast = &parsed.ast;
    let mut taken: Vec<String> = sema
        .builders
        .get(&d)
        .map(|steps| steps.iter().map(|s| s.name.clone()).collect())
        .unwrap_or_default();
    // The case names of union-list fields.
    let unions: Vec<DeclRef> = sema
        .builders
        .get(&d)
        .map(|steps| {
            steps
                .iter()
                .filter(|s| s.form == StepForm::UnionList)
                .filter_map(|s| match s.item.map(|t| sema.types.kind(t).clone()) {
                    Some(TyKind::Union(u)) => Some(u),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    for u in unions {
        crate::decls::resolve_decl(src, sema, u);
        let Some(DeclInfo::Union { cases }) = sema.info(u).cloned() else {
            continue;
        };
        for c in cases {
            if taken.contains(&c.name) {
                sema.err(
                    file,
                    codes::BUILDER_STEP,
                    head.span,
                    format!("The step name `{}` is used twice in `{}`.", c.name, head.name),
                    "A field, a case of a union-list field and a step function must all have different names.",
                );
            } else {
                taken.push(c.name);
            }
        }
    }
    for decl in &parsed.file.decls {
        let Decl::Fn(f) = decl else { continue };
        let Some(p) = f.params.first() else { continue };
        let takes_builder =
            matches!(&ast[p.param_type].kind, TypeKind::Named { name, qualifier: None } if *name == head.name);
        if takes_builder && taken.contains(&f.head.name) {
            sema.err(
                file,
                codes::BUILDER_STEP,
                f.head.span,
                format!(
                    "The step function `{}` has the name of a step of `{}`.",
                    f.head.name, head.name
                ),
                "A field, a case of a union-list field and a step function must all have different names.",
            );
        }
    }
}
