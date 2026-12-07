//! A Control entry of the `ui` block (VIEWS.md `[control.decl]`, `[control.kinds]`,
//! `[control.record]`): `control <input> = .<kind>(<key>: <value>, …)` plays the Event input
//! `<input>`, and its kind says what record that input must take.

use crate::chain::nearest_tip;
use crate::checked::*;
use crate::codes;
use crate::cx::Ctx;
use crate::decls::{resolve_decl, with_cx};
use crate::modui::kit_decl;
use crate::sema::Sema;
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

pub(crate) fn check_control(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    head: &Head,
    value: ExprId,
    inputs: &[(String, TyId)],
) {
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    // [control.decl]: the kind's keys are checked against the kit's `ControlKind`.
    if let Some(kd) = kit_decl(src, "ControlKind") {
        let kind_ty = sema.types.intern(TyKind::Union(kd));
        with_cx(src, sema, d, Ctx::Const, |cx| {
            cx.expr_as(value, kind_ty);
        });
    }
    // The input: an Event input of `step`, the nearest named when it is not.
    let Some((_, rec)) = inputs.iter().find(|(n, _)| *n == head.name) else {
        let names: Vec<String> = inputs.iter().map(|(n, _)| n.clone()).collect();
        sema.err(
            file,
            codes::CONTROL_NAME,
            head.span,
            format!("`control {}` plays no Event input of `step`.", head.name),
            &nearest_tip(&head.name, &names),
        );
        return;
    };
    let ExprKind::Dot { name: kind, args } = &ast[value].kind else {
        return;
    };
    let span = ast[value].span;
    let bad = |sema: &mut Sema, msg: String, tip: &str| sema.err(file, codes::CONTROL, span, msg, tip);
    let TyKind::Record(rd) = sema.types.kind(*rec).clone() else {
        return;
    };
    resolve_decl(src, sema, rd);
    let Some(DeclInfo::Record { fields }) = sema.info(rd).cloned() else {
        return;
    };
    let shown = sema.types.show(*rec);
    let one = |name: &str| fields.len() == 1 && fields[0].name == name;
    let only_value = |sema: &Sema, accept: &dyn Fn(&TyKind) -> bool| {
        one("value") && accept(&sema.types.kind(sema.types.decay(fields[0].ty)).clone())
    };
    let field = fields.first().map(|f| f.ty);
    match kind.as_str() {
        "record" => {}
        "buttons" => {
            if fields.is_empty() || fields.iter().any(|f| sema.types.decay(f.ty) != BOOL) {
                bad(
                    sema,
                    format!("`.buttons` plays a record of `bool` fields, one per button, and `{shown}` is not one."),
                    "Declare `record <Rec> { <button>: bool, ... }`.",
                );
            } else if let Some(keys) = args
                .as_ref()
                .and_then(|a| a.iter().find(|a| a.label.as_deref() == Some("keys")))
                && let ExprKind::List(items) = &ast[keys.value].kind
                && items.len() != fields.len()
            {
                bad(
                    sema,
                    format!(
                        "`.buttons` gives one key list per button, in the record's order: `{shown}` has {}, `keys` has {}.",
                        fields.len(),
                        items.len()
                    ),
                    "Write one `[.<key>, ...]` for each field of the record.",
                );
            }
        }
        "toggle" => {
            if !only_value(sema, &|k| matches!(k, TyKind::Bool)) {
                bad(
                    sema,
                    format!("`.toggle` plays `{{ value: bool }}`, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: bool }`.",
                );
            }
        }
        "number" => {
            let ranged = field.is_some_and(|t| {
                matches!(sema.types.kind(t), TyKind::Range { base, .. }
                    if *base == F64 || matches!(sema.types.kind(*base), TyKind::Int(_)))
            });
            if !(one("value") && ranged) {
                bad(
                    sema,
                    format!(
                        "`.number` plays `{{ value: f64 in <lo>...<hi> }}` or `{{ value: int in <lo>...<hi> }}`, and `{shown}` is not that."
                    ),
                    "Declare `record <Rec> { value: f64 in <lo>...<hi> = <first> }` (or `int in`, for a whole-number knob): the range is the slider's.",
                );
            }
        }
        "vector" => {
            if !only_value(sema, &|k| matches!(k, TyKind::Vec(2 | 3))) {
                bad(
                    sema,
                    format!("`.vector` plays `{{ value: vec2 }}` or `vec3`, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: vec2 }`.",
                );
            }
        }
        "color" => {
            if !only_value(sema, &|k| matches!(k, TyKind::Vec(3))) {
                bad(
                    sema,
                    format!("`.color` plays `{{ value: vec3 }}`, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: vec3 }`.",
                );
            }
        }
        "choice" => {
            if !only_value(sema, &|k| matches!(k, TyKind::Enum(_))) {
                bad(
                    sema,
                    format!("`.choice` plays `{{ value: <Enum> }}`, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: <Enum> }`: its members are the options.",
                );
            }
        }
        "text" => {
            if !only_value(sema, &|k| matches!(k, TyKind::String)) {
                bad(
                    sema,
                    format!("`.text` plays `{{ value: String }}`, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: String }`.",
                );
            }
        }
        "pick" => {
            if !only_value(sema, &|k| matches!(k, TyKind::NameKind(_) | TyKind::TypedName(..))) {
                bad(
                    sema,
                    format!("`.pick` plays `{{ value: <Name> }}` of a kind of name, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: <Name> }`.",
                );
            }
        }
        "points" => {
            let ok = one("value")
                && field.is_some_and(
                    |t| matches!(sema.types.kind(t), TyKind::List { elem, max: Some(_) } if *elem == VEC2),
                );
            if !ok {
                bad(
                    sema,
                    format!("`.points` plays `{{ value: [vec2 max <n>] }}`, and `{shown}` is not that."),
                    "Declare `record <Rec> { value: [vec2 max <n>] }`.",
                );
            }
        }
        "triggers" => {
            let has = |n: &str, f: &dyn Fn(&TyKind) -> bool| {
                fields
                    .iter()
                    .any(|x| x.name == n && f(&sema.types.kind(sema.types.decay(x.ty)).clone()))
            };
            // `[control.kinds]`: the velocity's range lies inside 0...1; none, or a wider one, is refused.
            let velocity_in_unit = fields.iter().any(|x| {
                x.name == "velocity"
                    && sema.types.range_of(x.ty).is_some_and(|(base, lo, hi)| {
                        matches!(sema.types.kind(base), TyKind::Float(_)) && lo >= 0.0 && hi <= 1.0
                    })
            });
            let ok = fields.len() == 3
                && has("index", &|k| matches!(k, TyKind::Int(_)))
                && has("on", &|k| matches!(k, TyKind::Bool))
                && has("velocity", &|k| matches!(k, TyKind::Float(_)))
                && velocity_in_unit;
            if !ok {
                bad(
                    sema,
                    format!(
                        "`.triggers` plays `{{ index: int, on: bool, velocity: f64 in 0...1 }}` (a range inside 0...1 will do), and `{shown}` is not that."
                    ),
                    "Declare `record <Rec> { index: int, on: bool, velocity: f64 in 0...1 }`.",
                );
            } else if let Some(a) = args.as_ref() {
                // kit/page: at most one key per trigger; fewer bind the first triggers.
                let arg = |l: &str| a.iter().find(|x| x.label.as_deref() == Some(l));
                if let (Some(k), Some(c)) = (arg("keys"), arg("count"))
                    && let ExprKind::List(items) = &ast[k.value].kind
                    && let ExprKind::Int { value, .. } = &ast[c.value].kind
                    && items.len() as f64 > *value
                {
                    bad(
                        sema,
                        format!(
                            "`.triggers` takes at most one key per trigger: `count` is {value}, `keys` has {}.",
                            items.len()
                        ),
                        "Give at most `count` keys, or raise `count`.",
                    );
                }
            }
        }
        _ => {}
    }
}
