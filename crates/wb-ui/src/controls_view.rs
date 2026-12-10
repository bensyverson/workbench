//! The generated `controls` view (`[control.generated]`): one form for each Control the page plays
//! (never a `record` one), drawn from its declaration as nodes the kit makes, so no package writes it.
//! Its gestures are kit-made too: a tuple naming the Control, what the element is, the instance's
//! key and the value the form showed, routed by [`route_generated`] with the same rules as a view's own
//! (an input previews, a change commits) and, for a button or trigger, by
//! [`crate::controls_hold::Held`] (down at the press, up at the release). A vector, a point list, a
//! pick and a choice's menu are in [`crate::controls_multi`].

use crate::control_input::{Routed, fit, input_value};
use crate::controls::{ChoiceLook, Control, Curve, Field, FieldTy, Kind, NumberLook, Record};
use crate::controls_multi as multi;
use crate::dom::DomNode;
use crate::lower::OptionSpec;
use crate::node::{Element, Gesture, GestureKind, Node, Value};
use crate::param_slider;
use crate::play::Phase;
use bench_rt::Val;
use std::rc::Rc;

/// The marker that tells a kit-made gesture from a view's own.
const GENERATED: &str = "wb-controls";

/// A choice with no look written is a menu past this many members, else radios.
const MENU_PAST: usize = 3;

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
pub struct Generated {
    pub control: String,
    pub role: String,
    pub key: Option<String>,
    /// The Control's value as the form showed it, in [`crate::controls_multi`]'s text (empty for a
    /// form of one input).
    pub now: String,
}

pub fn read_generated(g: &Gesture) -> Option<Generated> {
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

/// `on: pick(<control>)` of the generated form's file button.
pub fn file_gesture(control: &str) -> Value {
    gesture(GestureKind::Pick, control, "file", None, "")
}

/// `drop: drop(<control>)` of the generated form's file row.
pub fn file_drop(control: &str) -> Value {
    Value::Opaque(Val::Str(Rc::new(control.to_owned())))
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

fn class(names: &str) -> (&'static str, Value) {
    ("class", Value::Str(names.to_owned()))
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
    if let Some(s) = c.step() {
        extra.push(("step", Value::Num(s)));
    }
}

/// The attributes of a number's slider: the same as its field's, except along a log curve, where the travel is the
/// curve's (`param_slider`, the mapping a param's slider has) and the field alone holds the range and the step.
fn range_attrs(c: &Control, attrs: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let Some(range) = c.log_range() else {
        return attrs.to_vec();
    };
    let int = matches!(c.schema.field("value").map(|f| &f.ty), Some(FieldTy::Int { .. }));
    let [lo, hi, step] = param_slider::input_attrs(range, Curve::Log, int);
    let travel = |n: &str| Value::Num(n.parse().unwrap_or(0.0));
    let mut out: Vec<_> = attrs
        .iter()
        .filter(|(n, _)| !matches!(*n, "min" | "max" | "step"))
        .cloned()
        .collect();
    out.extend([("min", travel(&lo)), ("max", travel(&hi)), ("step", travel(&step))]);
    out
}

/// What a number Control's slider shows for the value `n`: its place along the curve when it has one.
fn slider_position(c: &Control, n: f64) -> f64 {
    c.log_range()
        .map_or(n, |range| param_slider::position(n, range, Curve::Log))
}

/// The value a number Control's slider left at `at` plays: along its curve when it has one, rounded to the Control's
/// step and held to its range.
fn slider_value(c: &Control, at: f64) -> f64 {
    let Some(range) = c.log_range() else {
        return at;
    };
    let int = matches!(c.schema.field("value").map(|f| &f.ty), Some(FieldTy::Int { .. }));
    let v = param_slider::value_at(at, range, Curve::Log, int);
    match c.step() {
        Some(step) if step > 0.0 => ((v / step).round() * step).clamp(range.0, range.1),
        _ => v,
    }
}

/// The text an auto checkbox's gesture keeps of the value its field shows: what unchecking writes (`[control.auto]`).
fn auto_text(f: &Field) -> String {
    match f {
        Field::Num(n) => n.to_string(),
        Field::Int(i) => i.to_string(),
        Field::Bool(b) => b.to_string(),
        Field::Str(s) | Field::Member(s) => s.clone(),
        Field::Vec(v) => multi::enc_nums(v),
        Field::Points(_) | Field::Auto(_) => String::new(),
    }
}

/// The value an auto checkbox's text `now` is, read as the Control's `value` field: what unchecking writes.
fn auto_value(c: &Control, now: &str) -> Option<Field> {
    let f = match &c.schema.field("value")?.ty {
        FieldTy::F64 { .. } | FieldTy::Int { .. } => Field::Num(now.parse().ok().filter(|n: &f64| n.is_finite())?),
        FieldTy::Bool => Field::Bool(now == "true"),
        FieldTy::Member(_) => Field::Member(now.to_owned()),
        FieldTy::Vec(_) => Field::Vec(multi::dec_nums(now)?),
        FieldTy::Str => Field::Str(now.to_owned()),
        FieldTy::Points { .. } | FieldTy::Any => return None,
    };
    Some(fit(c, f))
}

/// One Control's form, or `None` for a kind the generated view does not draw (a `record` one).
fn form(c: &Control, key: Option<&str>, shown: Option<&Field>, note: Option<String>) -> Option<Node> {
    // `[control.auto]`: while an optional target is `none` the box is checked and the field shows the Program's pick
    let auto_on = matches!(shown, Some(Field::Auto(_)));
    let picked = c.field_shows(shown);
    let shown = picked.as_ref();
    let mut auto_box = c.auto.then(|| {
        let now = shown.map(auto_text).unwrap_or_default();
        let mut a = vec![
            ("on", gesture(GestureKind::Play, &c.name, "auto", key, &now)),
            ("kind", Value::Member("checkbox".to_owned())),
        ];
        if auto_on {
            a.push(("checked", Value::Bool(true)));
        }
        Node::el(
            "label",
            vec![
                class("wb-auto"),
                (
                    "title",
                    Value::Str("Auto: the program picks this value. Clear it to set your own.".to_owned()),
                ),
            ],
            vec![Node::el("input", a, vec![]), text("auto")],
        )
    });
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
    // a number's value is a field of its own, in the value column; every other body spans it
    let mut value_cell = None;
    let body = match &c.kind {
        Kind::Buttons { buttons, .. } => buttons
            .iter()
            .map(|b| {
                // a lone button is the Control: its title names it, else its member does
                let name = if buttons.len() == 1 {
                    c.label.clone()
                } else {
                    multi::readable(b)
                };
                Node::el(
                    "button",
                    vec![on(GestureKind::Hold, &format!("button:{b}"))],
                    vec![text(&name)],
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
            if *look == NumberLook::Field {
                vec![input("number", a)]
            } else {
                // the slider and its field play one value: either moves the other
                // the unit's slot is always there, so every value column is as wide
                let unit = Node::el("span", vec![class("wb-unit")], c.unit.iter().map(|u| text(u)).collect());
                let mut cell = vec![input("number", a.clone()), unit];
                cell.extend(auto_box.take());
                value_cell = Some(Node::el("div", vec![class("wb-val")], cell));
                vec![input("range", range_attrs(c, &a))]
            }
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
        Kind::Choice { look, .. } => {
            let Some(FieldTy::Member(opts)) = c.schema.field("value").map(|f| &f.ty) else {
                return None;
            };
            let menu = match look {
                ChoiceLook::Menu => true,
                ChoiceLook::Auto => opts.len() > MENU_PAST,
                ChoiceLook::Tabs | ChoiceLook::Radio => false,
            };
            if menu {
                multi::menu(&cx)
            } else {
                opts.iter()
                    .map(|o| {
                        let mut a = vec![on(GestureKind::Play, &format!("option:{o}"))];
                        if matches!(shown, Some(Field::Member(m)) if m == o) {
                            a.push(("checked", Value::Bool(true)));
                        }
                        Node::el("label", vec![], vec![input("radio", a), text(&c.option_text(o))])
                    })
                    .collect()
            }
        }
        Kind::Vector => multi::vector(&cx, shown),
        Kind::Points { .. } => multi::points(&cx, shown),
        Kind::Pick => multi::pick(&cx),
        // a button that opens the place's picker, the last file's name and why the last one was refused; the row takes a
        // drop too (`[host.file-control]`)
        Kind::File { multiple, .. } => {
            let label = if *multiple { "Choose files…" } else { "Choose file…" };
            let mut cell = vec![Node::el(
                "button",
                vec![("on", file_gesture(&c.name))],
                vec![text(label)],
            )];
            if let Some(Field::Str(name)) = shown {
                cell.push(Node::el("span", vec![class("wb-file-name")], vec![text(name)]));
            }
            if let Some(why) = &note {
                cell.push(Node::el(
                    "span",
                    vec![class("wb-refused"), ("title", Value::Str(why.clone()))],
                    vec![text(why)],
                ));
            }
            cell
        }
        Kind::Record => return None,
    };
    let mut body = body;
    body.extend(auto_box);
    let mut label_attrs = vec![class("wb-label")];
    if let Some(note) = &c.note {
        label_attrs.push(("title", Value::Str(note.clone())));
    }
    let ctl = if value_cell.is_some() {
        "wb-ctl"
    } else {
        "wb-ctl wb-wide"
    };
    let mut kids = vec![
        Node::el("span", label_attrs, vec![text(&label)]),
        Node::el("div", vec![class(ctl)], body),
    ];
    kids.extend(value_cell);
    let mut row = vec![class("wb-row")];
    if matches!(c.kind, Kind::File { .. }) {
        row.push(("drop", file_drop(&c.name)));
    }
    Some(Node::el("div", row, kids))
}

/// What a Control (and instance) shows: the state's value now.
pub type Shown<'a> = &'a dyn Fn(&str, Option<&str>) -> Option<Field>;

/// What the form says beside a Control: why the last file given to it was refused.
pub type Noted<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The view: a column of the Controls' forms in declaration order, a keyed Control's one for each
/// instance.
pub fn controls_view(controls: &[Control], shown: Shown) -> Node {
    controls_view_noted(controls, shown, &|_| None)
}

/// [`controls_view`] with the notes of `[host.file-control]`.
pub fn controls_view_noted(controls: &[Control], shown: Shown, notes: Noted) -> Node {
    let mut kids = Vec::new();
    for c in controls {
        match &c.instances {
            Some(instances) => {
                for i in instances {
                    let s = shown(&c.name, Some(&i.key)).or_else(|| i.value.clone());
                    kids.extend(form(c, Some(&i.key), s.as_ref(), notes(&c.name)));
                }
            }
            None => {
                let s = shown(&c.name, None).or_else(|| c.first_value());
                kids.extend(form(c, None, s.as_ref(), notes(&c.name)));
            }
        }
    }
    Node::el("div", vec![class("wb-form")], kids)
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
        let f = c.field_shows(shown(&gen_.control, gen_.key.as_deref()).as_ref())?;
        let on_range = matches!(e.attrs.get("kind"), Some(Value::Member(k)) if k == "range");
        Some(match f {
            Field::Num(n) if on_range => slider_position(c, n).to_string(),
            Field::Int(i) if on_range => slider_position(c, i as f64).to_string(),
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
        let f = c.field_shows(shown(&gen_.control, gen_.key.as_deref()).as_ref());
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
    } else if role == "auto" {
        // `[control.auto]`: checking writes `none`, unchecking the value the field showed; each is one edit
        phase?;
        let value = if value == "true" {
            Field::Auto(None)
        } else {
            auto_value(c, &gen_.now)?
        };
        let mut record = Record::new().with("value", value);
        if let Some(k) = gen_.key {
            record.set("key", Field::Str(k));
        }
        return Some(Routed::Control {
            control: gen_.control,
            record,
            phase: Phase::Commit,
        });
    } else if role == "value" {
        phase?;
        let sent = match input_value(node, value) {
            Field::Num(at) if node.attrs.get("type").map(String::as_str) == Some("range") => {
                Field::Num(slider_value(c, at))
            }
            other => other,
        };
        Record::new().with("value", fit(c, sent))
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
