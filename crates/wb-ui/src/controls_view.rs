//! The generated `controls` view (`[control.generated]`): one form for each Control the page plays
//! (never a `record` one), drawn from its declaration as nodes the kit makes, so no package writes it.
//! Its gestures are kit-made too: a tuple naming the Control, what the element is and the instance's
//! key, routed by [`route_generated`] with the same rules as a view's own (a click sends one record,
//! an input previews, a change commits). A `vector`, `points` and `pick` Control is not drawn yet.

use crate::control_input::{Routed, fit, input_value};
use crate::controls::{Control, Field, FieldTy, Kind, NumberLook, Record};
use crate::dom::DomNode;
use crate::node::{Element, Gesture, GestureKind, Node, Value};
use crate::play::Phase;
use bench_rt::Val;
use std::rc::Rc;

/// The marker that tells a kit-made gesture from a view's own.
const GENERATED: &str = "wb-controls";

fn gesture(kind: GestureKind, control: &str, role: &str, key: Option<&str>) -> Value {
    let s = |t: &str| Val::Str(Rc::new(t.to_owned()));
    Value::Gesture(Gesture {
        kind,
        val: Val::Tuple(Rc::new(vec![s(GENERATED), s(control), s(role), s(key.unwrap_or(""))])),
    })
}

/// What a kit-made gesture is: its Control, its role and the instance's key.
fn read_generated(g: &Gesture) -> Option<(String, String, Option<String>)> {
    let Val::Tuple(t) = &g.val else { return None };
    let text = |i: usize| match t.get(i) {
        Some(Val::Str(s)) => Some((**s).clone()),
        _ => None,
    };
    (text(0)? == GENERATED).then_some(())?;
    let key = text(3)?;
    Some((text(1)?, text(2)?, (!key.is_empty()).then_some(key)))
}

fn text(s: &str) -> Node {
    Node::text(s)
}

fn num_attrs(c: &Control, extra: &mut Vec<(&'static str, Value)>) {
    if let Some((lo, hi)) = c.value_range() {
        if lo.is_finite() {
            extra.push(("min", Value::Num(lo)));
        }
        if hi.is_finite() {
            extra.push(("max", Value::Num(hi)));
        }
    }
    if let Kind::Number { step: Some(s), .. } = &c.kind {
        extra.push(("step", Value::Num(*s)));
    }
}

/// One Control's form, or `None` for a kind the generated view does not draw.
fn form(c: &Control, key: Option<&str>, shown: Option<&Field>) -> Option<Node> {
    let on = |kind, role: &str| ("on", gesture(kind, &c.name, role, key));
    let input = |ty: &str, mut attrs: Vec<(&'static str, Value)>| {
        attrs.push(("kind", Value::Member(ty.to_owned())));
        Node::el("input", attrs, vec![])
    };
    let label = match key {
        Some(k) => format!("{} [{k}]", c.label),
        None => c.label.clone(),
    };
    let body = match &c.kind {
        Kind::Buttons { buttons, .. } => buttons
            .iter()
            .map(|b| {
                Node::el(
                    "button",
                    vec![on(GestureKind::Send, &format!("button:{b}"))],
                    vec![text(b)],
                )
            })
            .collect(),
        Kind::Triggers { count, first, .. } => (0..*count)
            .map(|i| {
                Node::el(
                    "button",
                    vec![on(GestureKind::Send, &format!("trigger:{i}"))],
                    vec![text(&(first + i as i64).to_string())],
                )
            })
            .collect(),
        Kind::Toggle { .. } => {
            let mut a = vec![on(GestureKind::Play, "value")];
            if matches!(shown, Some(Field::Bool(true))) {
                a.push(("checked", Value::Bool(true)));
            }
            vec![input("checkbox", a)]
        }
        Kind::Number { look, .. } => {
            let mut a = vec![on(GestureKind::Play, "value")];
            num_attrs(c, &mut a);
            vec![input(if *look == NumberLook::Field { "number" } else { "range" }, a)]
        }
        Kind::Color => vec![input("color", vec![on(GestureKind::Play, "value")])],
        Kind::Text { max, lines } => {
            let mut a = vec![on(GestureKind::Play, "value"), ("maxLength", Value::Int(*max as i64))];
            if *lines > 1 {
                a.push(("rows", Value::Int(*lines as i64)));
                vec![Node::el("textarea", a, vec![])]
            } else {
                vec![input("text", a)]
            }
        }
        Kind::Choice { .. } => {
            let Some(FieldTy::Member(opts)) = c.schema.field("value").map(|f| &f.ty) else {
                return None;
            };
            opts.iter()
                .map(|o| {
                    let mut a = vec![on(GestureKind::Play, &format!("option:{o}"))];
                    if matches!(shown, Some(Field::Member(m)) if m == o) {
                        a.push(("checked", Value::Bool(true)));
                    }
                    Node::el("label", vec![], vec![input("radio", a), text(o)])
                })
                .collect()
        }
        Kind::Vector | Kind::Points { .. } | Kind::Pick | Kind::Record => return None,
    };
    let mut kids = vec![Node::el("span", vec![], vec![text(&label)])];
    kids.extend(body);
    Some(Node::el("div", vec![], kids))
}

/// The view: a column of the Controls' forms in declaration order, a keyed Control's one for each
/// instance. `shown` is what a Control (and instance) shows: the state's value now.
pub fn controls_view(controls: &[Control], shown: &dyn Fn(&str, Option<&str>) -> Option<Field>) -> Node {
    let mut kids = Vec::new();
    for c in controls {
        match &c.instances {
            Some(instances) => {
                for i in instances {
                    let s = shown(&c.name, Some(&i.key)).or_else(|| i.value.clone());
                    kids.extend(form(c, Some(&i.key), s.as_ref()));
                }
            }
            None => kids.extend(form(c, None, shown(&c.name, None).or_else(|| c.first_value()).as_ref())),
        }
    }
    Node::el("div", vec![], kids)
}

/// The `value` a native control of the generated view shows (a range's or a text's; `Options::value_of`).
pub fn value_of<'a>(
    controls: &'a [Control],
    shown: &'a dyn Fn(&str, Option<&str>) -> Option<Field>,
) -> impl Fn(&Element) -> Option<String> + 'a {
    move |e: &Element| {
        let Some(Value::Gesture(g)) = e.attrs.get("on") else {
            return None;
        };
        let (name, role, key) = read_generated(g)?;
        if role != "value" {
            return None;
        }
        let c = controls.iter().find(|c| c.name == name)?;
        let f = shown(&name, key.as_deref()).or_else(|| c.first_value())?;
        Some(match f {
            Field::Num(n) => n.to_string(),
            Field::Int(i) => i.to_string(),
            Field::Str(s) => s,
            Field::Vec(v) if v.len() == 3 => {
                let b = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
                format!("#{:02x}{:02x}{:02x}", b(v[0]), b(v[1]), b(v[2]))
            }
            _ => return None,
        })
    }
}

/// Routes an event on a node of the generated view: `Ok(None)` when the node is not the kit's own.
/// A click sends one record (of a buttons Control, the pressed button true and the rest false), an
/// input a preview and a change a commit; a keyed Control's record gains its `key`.
pub fn route_generated(
    controls: &[Control],
    node: &DomNode,
    g: &Gesture,
    value: &str,
    phase: Option<Phase>,
) -> Option<Routed> {
    let (name, role, key) = read_generated(g)?;
    let c = controls.iter().find(|c| c.name == name)?;
    let mut record = if let Some(b) = role.strip_prefix("button:") {
        phase.is_none().then(|| {
            let Kind::Buttons { buttons, .. } = &c.kind else {
                return Record::new();
            };
            let mut r = Record::new();
            for n in buttons {
                r.set(n, Field::Bool(n == b));
            }
            r
        })?
    } else if let Some(i) = role.strip_prefix("trigger:") {
        let Kind::Triggers { first, .. } = &c.kind else {
            return None;
        };
        if phase.is_some() {
            return None;
        }
        let index = *first + i.parse::<i64>().ok()?;
        let f = match c.schema.field("index").map(|f| &f.ty) {
            Some(FieldTy::F64 { .. }) => Field::Num(index as f64),
            _ => Field::Int(index),
        };
        Record::new()
            .with("index", f)
            .with("on", Field::Bool(true))
            .with("velocity", Field::Num(1.0))
    } else if let Some(o) = role.strip_prefix("option:") {
        if value != "true" || phase.is_none() {
            return None;
        }
        Record::new().with("value", Field::Member(o.to_owned()))
    } else if role == "value" {
        phase?;
        Record::new().with("value", fit(c, input_value(node, value)))
    } else {
        return None;
    };
    if let Some(k) = key {
        record.set("key", Field::Str(k));
    }
    Some(Routed::Control {
        control: name,
        record,
        phase: phase.unwrap_or(Phase::Commit),
    })
}
