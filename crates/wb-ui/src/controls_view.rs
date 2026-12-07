//! The generated `controls` view (`[control.generated]`): one form for each Control the page plays
//! (never a `record` one), drawn from its declaration as nodes the kit makes, so no package writes it.
//! Its gestures are kit-made too: a tuple naming the Control, what the element is, the instance's
//! key and the value the form showed, routed by [`route_generated`] with the same rules as a view's own
//! (an input previews, a change commits) and, for a button or trigger, by
//! [`crate::controls_hold::Held`] (down at the press, up at the release). A vector, a point list, a
//! pick and a choice's menu are in [`crate::controls_multi`].

use crate::control_input::{Routed, fit, input_value};
use crate::controls::{ChoiceLook, Control, Field, FieldTy, Kind, NumberLook, Record};
use crate::controls_multi as multi;
use crate::dom::DomNode;
use crate::lower::OptionSpec;
use crate::node::{Element, Gesture, GestureKind, Node, Value};
use crate::play::Phase;
use bench_rt::Val;
use std::rc::Rc;

/// The marker that tells a kit-made gesture from a view's own.
const GENERATED: &str = "wb-controls";

/// A kit-made gesture: the Control, the element's role, the instance's key and the Control's value as
/// the view showed it (the whole vector or list an edit of one component sends the rest of).
pub(crate) fn gesture(kind: GestureKind, control: &str, role: &str, key: Option<&str>, now: &str) -> Value {
    let s = |t: &str| Val::Str(Rc::new(t.to_owned()));
    Value::Gesture(Gesture {
        kind,
        val: Val::Tuple(Rc::new(vec![
            s(GENERATED),
            s(control),
            s(role),
            // an instance's key behind a `k`, so a key that is the empty text is still a key
            s(&key.map(|k| format!("k{k}")).unwrap_or_default()),
            s(now),
        ])),
    })
}

/// What a kit-made gesture is.
pub(crate) struct Generated {
    pub control: String,
    pub role: String,
    pub key: Option<String>,
    /// The Control's value as the form showed it, in [`crate::controls_multi`]'s text (empty for a
    /// form of one input).
    pub now: String,
}

pub(crate) fn read_generated(g: &Gesture) -> Option<Generated> {
    let Val::Tuple(t) = &g.val else { return None };
    let text = |i: usize| match t.get(i) {
        Some(Val::Str(s)) => Some((**s).clone()),
        _ => None,
    };
    (text(0)? == GENERATED).then_some(())?;
    Some(Generated {
        control: text(1)?,
        role: text(2)?,
        key: text(3)?.strip_prefix('k').map(str::to_owned),
        now: text(4)?,
    })
}

/// What a form is drawn from: its Control, the instance's key and the value it shows.
pub(crate) struct Cx<'a> {
    pub control: &'a Control,
    pub key: Option<&'a str>,
    pub now: String,
}

impl Cx<'_> {
    /// The `on` attribute of one of the form's elements.
    pub(crate) fn on(&self, kind: GestureKind, role: &str) -> (&'static str, Value) {
        ("on", gesture(kind, &self.control.name, role, self.key, &self.now))
    }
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

/// One Control's form, or `None` for a kind the generated view does not draw (a `record` one).
fn form(c: &Control, key: Option<&str>, shown: Option<&Field>) -> Option<Node> {
    let cx = Cx {
        control: c,
        key,
        now: multi::now_of(c, shown),
    };
    let on = |kind, role: &str| cx.on(kind, role);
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
                    vec![on(GestureKind::Hold, &format!("button:{b}"))],
                    vec![text(b)],
                )
            })
            .collect(),
        Kind::Triggers { count, first, .. } => (0..*count)
            .map(|i| {
                Node::el(
                    "button",
                    vec![on(GestureKind::Hold, &format!("trigger:{i}"))],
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
        Kind::Choice {
            look: ChoiceLook::Menu, ..
        } => {
            c.schema.field("value").filter(|f| matches!(f.ty, FieldTy::Member(_)))?;
            multi::menu(&cx)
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
        Kind::Vector => multi::vector(&cx, shown),
        Kind::Points { .. } => multi::points(&cx, shown),
        Kind::Pick => multi::pick(&cx),
        Kind::Record => return None,
    };
    let mut kids = vec![Node::el("span", vec![], vec![text(&label)])];
    kids.extend(body);
    Some(Node::el("div", vec![], kids))
}

/// What a Control (and instance) shows: the state's value now.
pub type Shown<'a> = &'a dyn Fn(&str, Option<&str>) -> Option<Field>;

/// The view: a column of the Controls' forms in declaration order, a keyed Control's one for each
/// instance.
pub fn controls_view(controls: &[Control], shown: Shown) -> Node {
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
        let gen_ = read_generated(g)?;
        if gen_.role != "value" {
            return multi::component_value(&gen_.role, &gen_.now);
        }
        let c = controls.iter().find(|c| c.name == gen_.control)?;
        let f = shown(&gen_.control, gen_.key.as_deref()).or_else(|| c.first_value())?;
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

/// The options of the generated view's `select`s (`Options::options_of`): a choice's members, a pick's
/// rows, the shown one selected.
pub fn options_of<'a>(
    controls: &'a [Control],
    shown: &'a dyn Fn(&str, Option<&str>) -> Option<Field>,
) -> impl Fn(&Element) -> Option<Vec<OptionSpec>> + 'a {
    move |e: &Element| {
        if e.tag.name() != "select" {
            return None;
        }
        let Some(Value::Gesture(g)) = e.attrs.get("on") else {
            return None;
        };
        let gen_ = read_generated(g)?;
        let c = controls.iter().find(|c| c.name == gen_.control)?;
        let f = shown(&gen_.control, gen_.key.as_deref()).or_else(|| c.first_value());
        multi::options(c, f.as_ref())
    }
}

/// Routes an event on a node of the generated view: `Ok(None)` when the node is not the kit's own.
/// An input sends a preview and a change a commit; a keyed Control's record gains its `key`. A button
/// or trigger is held, not clicked: [`crate::controls_hold::Held`] routes its press and release.
pub fn route_generated(
    controls: &[Control],
    node: &DomNode,
    g: &Gesture,
    value: &str,
    phase: Option<Phase>,
) -> Option<Routed> {
    let gen_ = read_generated(g)?;
    let c = controls.iter().find(|c| c.name == gen_.control)?;
    let role = gen_.role.as_str();
    let mut record = if let Some(o) = role.strip_prefix("option:") {
        if value != "true" || phase.is_none() {
            return None;
        }
        Record::new().with("value", Field::Member(o.to_owned()))
    } else if role == "value" {
        phase?;
        Record::new().with("value", fit(c, input_value(node, value)))
    } else {
        multi::route(c, node, role, &gen_.now, value, phase)?
    };
    if let Some(k) = gen_.key {
        record.set("key", Field::Str(k));
    }
    Some(Routed::Control {
        control: gen_.control,
        record,
        phase: phase.unwrap_or(Phase::Commit),
    })
}
