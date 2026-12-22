//! A Control entry of the `ui` block (VIEWS.md `[control.decl]`, `[control.kinds]`,
//! `[control.record]`, `[control.to]`): `control <name> = .<kind>(<key>: <value>, …)`, a case of the
//! view package's `ControlKind`, checked as any case is. The entry is its place: it fixes the case's
//! `<B>` to the block's builder and, for a Control that plays the Event input `<name>`, `<T>` to that
//! input's `value` (`[case.type-var]`). A Control with `to:` plays its target instead, `Value<T>` with
//! `T` the type the path reads as. Which records a kind plays is one rule, `kind_fits`, judged once.

use crate::chain::nearest_tip;
use crate::checked::*;
use crate::codes;
use crate::cx::{CasePlace, Ctx};
use crate::decls::{resolve_decl, with_cx};
use crate::modui::{kit_decl, list_inputs};
use crate::sema::Sema;
use crate::sema::{decl_name, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

/// What a Control's record is held to: an Event input's (its range and first value are the Control's)
/// or a target's (`to:`), whose range and whole-number rule are the target's own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Plays {
    Input,
    Target,
}

/// The kind that plays a value of type `t`, for a tip.
fn kind_for(sema: &Sema, t: TyId) -> Option<&'static str> {
    Some(match sema.types.kind(sema.types.decay(t)) {
        TyKind::Float(_) | TyKind::Int(_) => "`.number`",
        TyKind::Bool => "`.toggle`",
        TyKind::Vec(2) => "`.vector`",
        TyKind::Vec(3) => "`.vector` or `.color`",
        TyKind::Enum(_) => "`.choice`",
        TyKind::String => "`.text`",
        TyKind::NameKind(_) | TyKind::TypedName(..) => "`.pick`",
        TyKind::List { elem, max: Some(_) } if *elem == VEC2 => "`.points`",
        _ => return None,
    })
}

/// `[control.kinds]`: whether a Control of `kind` plays a record of `fields` (`shown` its type), or the
/// message and tip that say why not. One rule for an Event input's record and a target's `Value<T>`;
/// an input's record also carries the slider's range, so its number must be ranged.
fn kind_fits(sema: &Sema, kind: &str, fields: &[FieldSig], shown: &str, plays: Plays) -> Result<(), (String, String)> {
    let one = fields.len() == 1 && fields[0].name == "value";
    let value = fields.first().map_or(ERROR, |f| f.ty);
    let k = sema.types.kind(sema.types.decay(value)).clone();
    let (fits, wants, declare): (bool, &str, &str) = match kind {
        "record" | "buttons" | "triggers" => return Ok(()),
        "toggle" => (
            one && matches!(k, TyKind::Bool),
            "`{ value: bool }`",
            "Declare `record <Rec> { value: bool }`.",
        ),
        "number" => {
            let ranged = matches!(sema.types.kind(value), TyKind::Range { base, .. }
                if *base == F64 || matches!(sema.types.kind(*base), TyKind::Int(_)));
            let number = matches!(k, TyKind::Float(_) | TyKind::Int(_));
            (
                one && if plays == Plays::Input { ranged } else { number },
                "`{ value: f64 in <lo>...<hi> }` or `{ value: int in <lo>...<hi> }`",
                "Declare `record <Rec> { value: f64 in <lo>...<hi> = <first> }` (or `int in`, for a whole-number knob): the range is the slider's.",
            )
        }
        "vector" => (
            one && matches!(k, TyKind::Vec(2 | 3)),
            "`{ value: vec2 }` or `vec3`",
            "Declare `record <Rec> { value: vec2 }`.",
        ),
        "color" => (
            one && matches!(k, TyKind::Vec(3)),
            "`{ value: vec3 }`",
            "Declare `record <Rec> { value: vec3 }`.",
        ),
        "choice" => (
            one && matches!(k, TyKind::Enum(_)),
            "`{ value: <Enum> }`",
            "Declare `record <Rec> { value: <Enum> }`: its members are the options.",
        ),
        "text" => (
            one && matches!(k, TyKind::String),
            "`{ value: String }`",
            "Declare `record <Rec> { value: String }`.",
        ),
        "pick" => (
            one && matches!(k, TyKind::NameKind(_) | TyKind::TypedName(..)),
            "`{ value: <Name> }` of a kind of name",
            "Declare `record <Rec> { value: <Name> }`.",
        ),
        "file" => (
            fields.iter().map(|f| f.name.as_str()).eq(["name", "media", "blob"]),
            "the `host` package's `File`",
            "Take `<input>: [File max <n>]`, with `use host { File }`.",
        ),
        "points" => (
            one && matches!(sema.types.kind(value), TyKind::List { elem, max: Some(_) } if *elem == VEC2),
            "`{ value: [vec2 max <n>] }`",
            "Declare `record <Rec> { value: [vec2 max <n>] }`.",
        ),
        _ => return Ok(()),
    };
    if fits {
        return Ok(());
    }
    if plays == Plays::Target {
        let target = sema.types.show(sema.types.decay(value));
        let plays = match kind {
            "number" => "a number (`f64` or `int`)",
            "toggle" => "a `bool`",
            "vector" => "a `vec2` or `vec3`",
            "color" => "a `vec3`",
            "choice" => "an enum",
            "text" => "a `String`",
            "pick" => "a name of a kind",
            _ => "`[vec2 max <n>]`",
        };
        let tip = match kind_for(sema, value) {
            Some(k) => format!("Use {k} for a `{target}` target, or point `to:` at {plays}."),
            None => format!("Point `to:` at {plays}."),
        };
        return Err((
            format!("`.{kind}` plays {plays}, and the target of `to:` is `{target}`."),
            tip,
        ));
    }
    Err((
        format!("`.{kind}` plays {wants}, and `{shown}` is not that."),
        declare.to_string(),
    ))
}

/// Checks the Control entry `control <head> = <value>` of the `ui` block `d` whose builder is `root`.
/// Gives the record the Control plays (`Control<R>`'s `R`: the Event input's, or `Value<T>` for a
/// `to:`), `ERROR` when there is none, and the target's type for a Control with `to:`.
pub(crate) fn check_control(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    head: &Head,
    value: ExprId,
    inputs: &[(String, TyId)],
    (root, state): (TyId, Option<TyId>),
) -> (TyId, Option<TyId>) {
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    let Some(kd) = kit_decl(src, "ControlKind") else {
        return (ERROR, None);
    };
    let (kind, args) = match &ast[value].kind {
        ExprKind::Dot { name, args } => (Some(name.clone()), args.clone().unwrap_or_default()),
        _ => (None, Vec::new()),
    };
    // `to: none` is the field's own default: the Control plays the input of its name.
    let to_arg = args
        .iter()
        .find(|a| a.label.as_deref() == Some("to") && !matches!(ast[a.value].kind, ExprKind::None))
        .map(|a| a.value);
    // `[control.to]`: with a target the Control's name is its own, not one of `step`'s inputs.
    let input = match to_arg {
        Some(_) => None,
        None => inputs.iter().find(|(n, _)| *n == head.name).map(|(_, r)| *r),
    };
    let input_fields: Option<Vec<FieldSig>> = input.and_then(|r| match sema.types.kind(r).clone() {
        TyKind::Record(rd) => {
            resolve_decl(src, sema, rd);
            match sema.info(rd) {
                Some(DeclInfo::Record { fields }) => Some(fields.clone()),
                _ => None,
            }
        }
        _ => None,
    });
    let input_value = input_fields
        .as_ref()
        .and_then(|fs| fs.iter().find(|f| f.name == "value").map(|f| f.ty));
    // [control.decl]: the kind is a case of the kit's `ControlKind`, made in this place.
    let kind_ty = sema.types.intern(TyKind::Union(kd));
    with_cx(src, sema, d, Ctx::Const, |cx| {
        cx.case_place = Some(CasePlace {
            root,
            value: input_value,
            state,
        });
        cx.expr_as(value, kind_ty);
        cx.case_place = None;
    });
    let span = ast[value].span;
    if let Some(e) = to_arg {
        // The target: the type the lambda's path reads as, its range included.
        let target = sema.files[file.0 as usize]
            .exprs
            .get(e.index())
            .and_then(|i| i.as_ref())
            .and_then(|i| match sema.types.kind(i.ty) {
                TyKind::Func { ret, .. } => match sema.types.kind(*ret) {
                    TyKind::Path(x) if *x != ERROR => Some(*x),
                    _ => None,
                },
                _ => None,
            });
        let Some(target) = target else {
            return (ERROR, None);
        };
        // `[control.shows]`, `[control.auto]`: a plain target shows what it holds, one source; an optional one's `none`
        // is the Program's pick, which `shows:` may name.
        let inner = sema.types.optional_inner(target);
        if inner.is_none()
            && let Some(a) = args.iter().find(|a| a.label.as_deref() == Some("shows"))
        {
            sema.err(
                file,
                codes::CONTROL,
                ast[a.value].span,
                "A Control shows one source: it has `to:` and `shows:`.".to_string(),
                "Drop `shows:`: a Control with `to:` shows the value its target holds (on an optional target, `<T>?`, `shows:` names the value the Program picks while it is `none`).",
            );
        }
        let rec = match kit_decl(src, "Value") {
            Some(vd) => {
                resolve_decl(src, sema, vd);
                sema.types.name_nominal(vd, "Value");
                sema.types.intern(TyKind::RecordOf(vd, target))
            }
            None => ERROR,
        };
        // the kind plays an optional target's inner type (`[control.auto]`)
        let fields = vec![FieldSig {
            name: "value".to_string(),
            ty: inner.unwrap_or(target),
            default: None,
            declares: false,
            derived: None,
        }];
        if let Some(kind) = &kind {
            let shown = sema.types.show(rec);
            if let Err((msg, tip)) = kind_fits(sema, kind, &fields, &shown, Plays::Target) {
                sema.err(file, codes::CONTROL, span, msg, &tip);
            }
        }
        return (rec, Some(target));
    }
    // The input: an Event input of `step`, the nearest named when it is not.
    let Some(rec) = input else {
        // A step input of that name whose elements are no record: its type is the problem, not its name.
        if let Decl::Ui { head: ui, .. } = decl_of(src, d)
            && let Some((_, elem)) = list_inputs(src, sema, file, &ui.name)
                .into_iter()
                .find(|(n, _)| *n == head.name)
        {
            let shown = sema.types.show(elem);
            sema.err(
                file,
                codes::CONTROL_NAME,
                head.span,
                format!(
                    "`control {}` plays a record, and `step`'s input `{}` holds `{shown}`, which is not one.",
                    head.name, head.name
                ),
                "Declare `record <Rec> { ... }` for the input's elements (a `union` input cannot be played): `<input>: [<Rec> max <n>]`.",
            );
            return (ERROR, None);
        }
        if let Decl::Ui { head: ui, .. } = decl_of(src, d)
            && let Some(port) = union_port_of(src, sema, file, &ui.name, &head.name)
        {
            sema.err(
                file,
                codes::CONTROL_NAME,
                head.span,
                format!(
                    "`control {}` plays a record, and `{}` is a case of `step`'s union input `{port}`, whose cases are no Control names.",
                    head.name, head.name
                ),
                "Give what the Control plays its own record input: `<input>: [<Rec> max <n>]`.",
            );
            return (ERROR, None);
        }
        let names: Vec<String> = inputs.iter().map(|(n, _)| n.clone()).collect();
        sema.err(
            file,
            codes::CONTROL_NAME,
            head.span,
            format!("`control {}` plays no Event input of `step`.", head.name),
            &nearest_tip(&head.name, &names),
        );
        return (ERROR, None);
    };
    // `[host.started]`: the run alone gives it, once
    if matches!(sema.types.kind(rec), TyKind::Record(r)
        if decl_name(src, *r) == "Started" && src.files[r.file.0 as usize].pkg.as_deref() == Some("host"))
    {
        sema.err(
            file,
            codes::CONTROL,
            head.span,
            format!(
                "`control {}` plays `step`'s input of `Started`, and `Started` is the run's own: it arrives once, at the run's first instant.",
                head.name
            ),
            "Remove the Control. For a button a person presses, declare `record Go {}` and take `go: [Go max 1]`.",
        );
        return (ERROR, None);
    }
    let (Some(kind), Some(fields)) = (kind, input_fields) else {
        return (rec, None);
    };
    let shown = sema.types.show(rec);
    let bad = |sema: &mut Sema, msg: String, tip: &str| sema.err(file, codes::CONTROL, span, msg, tip);
    // the host's `File` itself: a record of the same field names is another type (and `host.file.pick` finds only the host's)
    let host_file = matches!(sema.types.kind(rec), TyKind::Record(fd)
        if decl_name(src, *fd) == "File" && src.files[fd.file.0 as usize].pkg.as_deref() == Some("host"));
    let fits = kind_fits(sema, &kind, &fields, &shown, Plays::Input).and_then(|()| {
        if kind == "file" && !host_file {
            Err((
                format!("`.file` plays the `host` package's `File`, and `{shown}` is another record."),
                "Take `<input>: [File max <n>]`, with `use host { File }`.".to_string(),
            ))
        } else {
            Ok(())
        }
    });
    if let Err((msg, tip)) = fits {
        let code = if kind == "file" {
            codes::FILE_CONTROL
        } else {
            codes::CONTROL
        };
        sema.err(file, code, span, msg, &tip);
        return (rec, None);
    }
    // What only an Event input's record is held to: one button or trigger per field and key.
    let arg = |l: &str| args.iter().find(|x| x.label.as_deref() == Some(l));
    match kind.as_str() {
        "buttons" => {
            if fields.is_empty() || fields.iter().any(|f| sema.types.decay(f.ty) != BOOL) {
                bad(
                    sema,
                    format!("`.buttons` plays a record of `bool` fields, one per button, and `{shown}` is not one."),
                    "Declare `record <Rec> { <button>: bool, ... }`.",
                );
            } else if let Some(keys) = arg("keys")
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
            } else if let (Some(k), Some(c)) = (arg("keys"), arg("count"))
                && let ExprKind::List(items) = &ast[k.value].kind
                && let ExprKind::Int { value, .. } = &ast[c.value].kind
                && items.len() as f64 > *value
            {
                // The retired JS page module: at most one key per trigger; fewer bind the first triggers.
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
        _ => {}
    }
    (rec, None)
}

/// The union input of `ui`'s `step` that has a case named `case` (`[port.union]`).
fn union_port_of(src: &Sources, sema: &mut Sema, file: FileId, ui: &str, case: &str) -> Option<String> {
    list_inputs(src, sema, file, ui).into_iter().find_map(|(port, elem)| {
        let TyKind::Union(u) = *sema.types.kind(elem) else {
            return None;
        };
        resolve_decl(src, sema, u);
        match sema.info(u) {
            Some(DeclInfo::Union { cases }) if cases.iter().any(|c| c.name == case) => Some(port),
            _ => None,
        }
    })
}
