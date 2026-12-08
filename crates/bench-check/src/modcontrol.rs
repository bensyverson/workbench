//! A Control entry of the `ui` block (VIEWS.md `[control.decl]`, `[control.kinds]`,
//! `[control.record]`): `control <input> = .<kind>(<key>: <value>, …)` plays the Event input
//! `<input>`, and its kind says what record that input must take. A Control with `to:`
//! (`[control.to]`) plays a target instead: `to: (p) => p.<field>.value`, a key path over the
//! block's builder, whose type is the one its kind plays.

use crate::chain::nearest_tip;
use crate::checked::*;
use crate::codes;
use crate::cx::{Ctx, Cx};
use crate::decls::{resolve_decl, with_cx};
use crate::modui::kit_decl;
use crate::sema::Sema;
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

/// What a Control's `to:` is being read as while its kind is checked (`[control.to]`).
#[derive(Clone, Debug)]
pub(crate) struct ControlTo {
    /// The `ui` block's builder: the type of the lambda's parameter.
    pub root: TyId,
    /// The type of the path the lambda returns, once read.
    pub read: Option<TyId>,
    /// Whether a `to:` was written, read or not: the Control plays no Event input then.
    pub given: bool,
    /// The enum a choice's `label:` function takes, once read (`[gesture.options]`).
    pub label: Option<TyId>,
}

impl Cx<'_> {
    /// `to: (p) => <path>` of a Control's kind (`[control.to]`): the lambda is checked with `p` the
    /// block's builder and its body read as a key path, whose type goes to `Sema::control_to`.
    /// `false` when `label` is not that `to:`, so the ordinary rules judge the field.
    pub(crate) fn control_target(&mut self, label: &str, e: ExprId) -> bool {
        if label == "label" && self.sema.control_to.is_some() {
            return self.control_label(e);
        }
        if label != "to" {
            return false;
        }
        let Some(ControlTo { root, given: false, .. }) = self.sema.control_to.clone() else {
            return false;
        };
        if let Some(t) = self.sema.control_to.as_mut() {
            t.given = true;
        }
        let ast = self.ast();
        let span = self.span(e);
        let shape = |cx: &mut Cx| {
            cx.err(
                span,
                codes::CONTROL_TO,
                "A Control's `to:` is a lambda of the builder that returns a key path.".to_string(),
                "Write `to: (p) => p.<field>.value`: one parameter, the path as the body, no block.",
            );
        };
        let ExprKind::Lambda { params, ret, body } = &ast[e].kind else {
            shape(self);
            self.expr(e, None);
            return true;
        };
        let body = *body;
        let plain = params.len() == 1 && ret.is_none() && matches!(body, Body::Expr(_));
        if !plain {
            shape(self);
        }
        let want = self.sema.types.fresh_param("T");
        let func = self.sema.types.func(vec![root; params.len()], want, Fails::No);
        self.lambda_arg(e, func, false);
        if let (true, Body::Expr(b)) = (plain, body)
            && let Some(have) = self.generic_path(b)
            && let Some(ControlTo { read, .. }) = self.sema.control_to.as_mut()
        {
            *read = match self.sema.types.kind(have) {
                TyKind::Path(x) => Some(*x),
                _ => None,
            };
        }
        true
    }
}

impl Cx<'_> {
    /// `label: <fn>` of a choice (`[gesture.options]`): a function of the choice's enum that returns the `String` each
    /// option shows. Read here as an ordinary function value; the enum goes to `ControlTo::label` for the kind's check.
    fn control_label(&mut self, e: ExprId) -> bool {
        let t = self.expr(e, None);
        let t = self.sema.types.decay(t);
        let span = self.span(e);
        let found = match self.sema.types.kind(t).clone() {
            TyKind::Func { params, ret, .. } if params.len() == 1 => {
                let p = self.sema.types.decay(params[0]);
                (matches!(self.sema.types.kind(p), TyKind::Enum(_)) && self.sema.types.decay(ret) == STRING)
                    .then_some(p)
            }
            _ => None,
        };
        match found {
            Some(p) => {
                if let Some(c) = self.sema.control_to.as_mut() {
                    c.label = Some(p);
                }
            }
            None if t != ERROR => self.err(
                span,
                codes::CONTROL,
                "A choice's `label:` is a function from its enum that returns a `String`.".to_string(),
                "Write `label: <name>` for a `fn <name>(<member>: <Enum>) -> String`.",
            ),
            None => {}
        }
        true
    }
}

/// Whether a Control of `kind` plays a target of type `t`, what it plays and a tip (`[control.to]`).
fn kind_target(sema: &Sema, kind: &str, t: TyId) -> (bool, &'static str, &'static str) {
    let k = sema.types.kind(sema.types.decay(t)).clone();
    match kind {
        "number" => (
            matches!(k, TyKind::Float(_) | TyKind::Int(_)),
            "a number (`f64` or `int`)",
            "Point `to:` at a number: `(p) => p.<field>.value`.",
        ),
        "toggle" => (
            matches!(k, TyKind::Bool),
            "a `bool`",
            "Point `to:` at a `bool` place, or play a number with `.number`.",
        ),
        "vector" => (
            matches!(k, TyKind::Vec(2 | 3)),
            "a `vec2` or `vec3`",
            "Point `to:` at a `vec2` or `vec3` place.",
        ),
        "color" => (
            matches!(k, TyKind::Vec(3)),
            "a `vec3`",
            "Point `to:` at a `vec3` place.",
        ),
        "choice" => (
            matches!(k, TyKind::Enum(_)),
            "an enum",
            "Point `to:` at an enum place: its members are the options.",
        ),
        "text" => (
            matches!(k, TyKind::String),
            "a `String`",
            "Point `to:` at a `String` place.",
        ),
        "pick" => (
            matches!(k, TyKind::NameKind(_) | TyKind::TypedName(..)),
            "a name of a kind",
            "Point `to:` at a place that holds a name.",
        ),
        "points" => (
            matches!(k, TyKind::List { elem, max: Some(_) } if elem == VEC2),
            "`[vec2 max <n>]`",
            "Point `to:` at a `[vec2 max <n>]` place.",
        ),
        _ => (true, "", ""),
    }
}

pub(crate) fn check_control(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    head: &Head,
    value: ExprId,
    inputs: &[(String, TyId)],
    root: TyId,
) -> Option<TyId> {
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    // [control.decl]: the kind's keys are checked against the kit's `ControlKind`.
    sema.control_to = Some(ControlTo {
        root,
        read: None,
        given: false,
        label: None,
    });
    if let Some(kd) = kit_decl(src, "ControlKind") {
        let kind_ty = sema.types.intern(TyKind::Union(kd));
        with_cx(src, sema, d, Ctx::Const, |cx| {
            cx.expr_as(value, kind_ty);
        });
    }
    // `[control.to]`: with a target the Control plays it, not an Event input, and its kind must fit the target.
    let label = sema.control_to.as_ref().and_then(|t| t.label);
    let wrong_enum = |sema: &mut Sema, want: Option<TyId>| {
        if let (Some(l), Some(w)) = (label, want)
            && sema.types.decay(w) != l
        {
            let (a, b) = (sema.types.show(l), sema.types.show(sema.types.decay(w)));
            sema.err(
                file,
                codes::CONTROL,
                ast[value].span,
                format!("The `label:` function takes `{a}`, and the choice plays `{b}`."),
                "Write a `label:` function of the choice's own enum.",
            );
        }
    };
    if let Some(ControlTo { read, .. }) = sema.control_to.take().filter(|t| t.given) {
        wrong_enum(sema, read);
        if let (Some(target), ExprKind::Dot { name: kind, .. }) = (read, &ast[value].kind) {
            let (fits, plays, tip) = kind_target(sema, kind, target);
            if !fits {
                let shown = sema.types.show(sema.types.decay(target));
                sema.err(
                    file,
                    codes::CONTROL_TO_TYPE,
                    ast[value].span,
                    format!("`.{kind}` plays {plays}, and the target of `to:` is `{shown}`."),
                    tip,
                );
            }
        }
        return read;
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
        return None;
    };
    let ExprKind::Dot { name: kind, args } = &ast[value].kind else {
        return None;
    };
    let span = ast[value].span;
    let bad = |sema: &mut Sema, msg: String, tip: &str| sema.err(file, codes::CONTROL, span, msg, tip);
    let TyKind::Record(rd) = sema.types.kind(*rec).clone() else {
        return None;
    };
    resolve_decl(src, sema, rd);
    let Some(DeclInfo::Record { fields }) = sema.info(rd).cloned() else {
        return None;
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
            wrong_enum(sema, field);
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
    None
}
