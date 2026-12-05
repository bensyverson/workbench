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
    let mut optional = f.default.is_some();
    if let TypeKind::Optional(inner) = &ast[node].kind {
        optional = true;
        node = *inner;
    }
    let mut step = StepSig {
        name: f.name.clone(),
        form: StepForm::Once,
        item: None,
        kind: None,
        required: !optional,
        min: None,
        max: None,
    };
    let name_kind = |sema: &Sema, t: TyId| matches!(sema.types.kind(t), TyKind::NameKind(_)).then_some(t);
    match &ast[node].kind {
        TypeKind::List { elem, max, min, .. } => {
            step.min = limit(src, file, *min);
            step.max = limit(src, file, *max);
            step.required = false;
            if let TypeKind::New(inner) = &ast[*elem].kind {
                let k = resolve_type(src, sema, file, &[], *inner);
                step.form = StepForm::New;
                step.kind = name_kind(sema, k);
                let read = sema.types.list(k);
                return (read, step);
            }
            let et = resolve_type(src, sema, file, &[], *elem);
            if let Some(k) = name_kind(sema, et) {
                step.form = StepForm::Names;
                step.kind = Some(k);
            } else {
                step.form = StepForm::List;
                step.item = Some(et);
            }
            (sema.types.list(et), step)
        }
        TypeKind::Map {
            key, value, max, min, ..
        } => {
            step.min = limit(src, file, *min);
            step.max = limit(src, file, *max);
            step.required = false;
            let k = resolve_type(src, sema, file, &[], *key);
            let v = resolve_type(src, sema, file, &[], *value);
            step.form = StepForm::Map;
            step.kind = name_kind(sema, k);
            step.item = Some(v);
            (sema.types.map(k, v), step)
        }
        TypeKind::Func { .. } => {
            let t = resolve_type(src, sema, file, &[], node);
            step.form = StepForm::Lambda;
            step.item = Some(t);
            let read = if optional {
                sema.types.intern(TyKind::Optional(t))
            } else {
                t
            };
            (read, step)
        }
        _ => {
            let t = resolve_type(src, sema, file, &[], node);
            step.item = Some(t);
            let read = if f.default.is_none() && optional && t != ERROR {
                sema.types.optional(t).unwrap_or(t)
            } else {
                t
            };
            (read, step)
        }
    }
}
