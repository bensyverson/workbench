//! The generated controls view's forms for the kinds that are more than one input (the retired JS page module's
//! `widgets.js`): a vector's components, a point list and a pick from the host's rows, plus the
//! options a choice or a pick lists as a `select` (`[gesture.options]`). Each edit sends the whole
//! value: the view shows the Control's value when it is drawn, and each gesture carries that value
//! (`Generated::now`) so an edit of one component can send the rest as they were shown.
//!
//! The declaration does not give a vector's or a point list's component a range yet (`FieldTy::Vec` is
//! only its width), so each component runs from 0 to 1, as `widgets.js` does with no bound.

use crate::control_input::input_value;
use crate::controls::{Control, Field, FieldTy, Kind, Record};
use crate::controls_view::Cx;
use crate::dom::DomNode;
use crate::lower::OptionSpec;
use crate::node::{GestureKind, Node, Value};
use crate::play::Phase;

/// The range of a component of a vector or a point, and the step of its slider.
const LO: f64 = 0.0;
const HI: f64 = 1.0;
const STEP: f64 = (HI - LO) / 200.0;

fn join(v: impl Iterator<Item = String>, sep: &str) -> String {
    v.collect::<Vec<_>>().join(sep)
}

pub(crate) fn enc_nums(v: &[f64]) -> String {
    join(v.iter().map(f64::to_string), ",")
}

pub(crate) fn dec_nums(s: &str) -> Option<Vec<f64>> {
    if s.is_empty() {
        return Some(Vec::new());
    }
    s.split(',').map(|x| x.parse().ok()).collect()
}

fn enc_points(p: &[[f64; 2]]) -> String {
    join(p.iter().map(|q| format!("{},{}", q[0], q[1])), ";")
}

fn dec_points(s: &str) -> Option<Vec<[f64; 2]>> {
    if s.is_empty() {
        return Some(Vec::new());
    }
    s.split(';')
        .map(|q| {
            let (x, y) = q.split_once(',')?;
            Some([x.parse().ok()?, y.parse().ok()?])
        })
        .collect()
}

fn dims_of(c: &Control) -> usize {
    match c.schema.field("value").map(|f| &f.ty) {
        Some(FieldTy::Vec(n)) => usize::from(*n),
        _ => 3,
    }
}

fn points_max(c: &Control) -> usize {
    match c.schema.field("value").map(|f| &f.ty) {
        Some(FieldTy::Points { max: Some(m) }) => usize::try_from(*m).unwrap_or(usize::MAX),
        _ => usize::MAX,
    }
}

/// The vector the view shows: the shown value cut or padded to the declared width.
fn vector_now(c: &Control, shown: Option<&Field>) -> Vec<f64> {
    let v = match shown {
        Some(Field::Vec(v)) => v.as_slice(),
        _ => &[],
    };
    (0..dims_of(c)).map(|i| v.get(i).copied().unwrap_or(0.0)).collect()
}

fn points_now(shown: Option<&Field>) -> Vec<[f64; 2]> {
    match shown {
        Some(Field::Points(p)) => p.clone(),
        _ => Vec::new(),
    }
}

/// What a gesture's `now` holds for a Control of this kind, shown as `shown`.
pub(crate) fn now_of(c: &Control, shown: Option<&Field>) -> String {
    match &c.kind {
        Kind::Vector => enc_nums(&vector_now(c, shown)),
        Kind::Points { .. } => enc_points(&points_now(shown)),
        _ => String::new(),
    }
}

/// A slider and a number box for one component, both playing `role`.
fn pair(cx: &Cx, role: &str, title: &str) -> Node {
    let one = |ty: &str| {
        Node::el(
            "input",
            vec![
                cx.on(GestureKind::Play, role),
                ("kind", Value::Member(ty.to_owned())),
                ("min", Value::Num(LO)),
                ("max", Value::Num(HI)),
                ("step", Value::Num(STEP)),
                ("title", Value::Str(title.to_owned())),
            ],
            vec![],
        )
    };
    // the value each shows is `value_of`'s, from the gesture's `now`
    Node::el("span", vec![], vec![one("range"), one("number")])
}

pub(crate) fn vector(cx: &Cx, shown: Option<&Field>) -> Vec<Node> {
    let now = vector_now(cx.control, shown);
    (0..now.len())
        .map(|i| {
            let axis = ["x", "y", "z"].get(i).copied().unwrap_or("w");
            Node::el(
                "label",
                vec![],
                vec![
                    Node::text(axis),
                    pair(cx, &format!("vec:{i}"), &format!("{axis} of {}", cx.control.label)),
                ],
            )
        })
        .collect()
}

pub(crate) fn points(cx: &Cx, shown: Option<&Field>) -> Vec<Node> {
    let now = points_now(shown);
    let mut out: Vec<Node> = (0..now.len())
        .map(|i| {
            Node::el(
                "div",
                vec![],
                vec![
                    pair(cx, &format!("pt:{i}:x"), &format!("x of point {i}")),
                    pair(cx, &format!("pt:{i}:y"), &format!("y of point {i}")),
                    Node::el(
                        "button",
                        vec![
                            cx.on(GestureKind::Send, &format!("pt-del:{i}")),
                            ("title", Value::Str(format!("remove point {i}"))),
                        ],
                        vec![Node::text("x")],
                    ),
                ],
            )
        })
        .collect();
    let mut add = vec![cx.on(GestureKind::Send, "pt-add")];
    if now.len() >= points_max(cx.control) {
        add.push(("disabled", Value::Bool(true)));
    }
    out.push(Node::el("button", add, vec![Node::text("Add point")]));
    out
}

/// A pick: a list of the host's rows (the filter box of the retired JS page module's is the page's own, not drawn here).
pub(crate) fn pick(cx: &Cx) -> Vec<Node> {
    if cx.control.rows.is_empty() {
        return vec![Node::el("span", vec![], vec![Node::text("no data")])];
    }
    vec![Node::el("select", vec![cx.on(GestureKind::Play, "value")], vec![])]
}

/// A choice drawn as a menu: the same `select`, its options the type's members.
pub(crate) fn menu(cx: &Cx) -> Vec<Node> {
    vec![Node::el("select", vec![cx.on(GestureKind::Play, "value")], vec![])]
}

/// A name read as words (a choice's member, a view's or a param's name; the name stays what is played and written): the leading dot of a page word dropped, `-` and `_` and a lower-to-upper step splitting words, the
/// first word capitalized and the others lowercase (an all-capitals word of two letters or more, an acronym, is kept).
pub fn readable(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in name.trim_start_matches('.').chars() {
        if c == '-' || c == '_' || c == '.' || c.is_whitespace() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
        } else {
            if c.is_uppercase() && prev.is_some_and(char::is_lowercase) && !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            cur.push(c);
        }
        prev = Some(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let acronym = w.chars().count() > 1 && w.chars().all(char::is_uppercase);
        if acronym {
            out.push_str(w);
        } else if i == 0 {
            let mut cs = w.chars();
            if let Some(f) = cs.next() {
                out.extend(f.to_uppercase());
                out.push_str(&cs.as_str().to_lowercase());
            }
        } else {
            out.push_str(&w.to_lowercase());
        }
    }
    out
}

/// The options of the `select` of a choice or a pick, one for each member or row; `shown` selects one.
pub(crate) fn options(c: &Control, shown: Option<&Field>) -> Option<Vec<OptionSpec>> {
    match &c.kind {
        Kind::Choice { .. } => {
            let FieldTy::Member(members) = &c.schema.field("value")?.ty else {
                return None;
            };
            Some(
                members
                    .iter()
                    .map(|m| OptionSpec {
                        value: m.clone(),
                        text: c.option_text(m),
                        selected: matches!(shown, Some(Field::Member(s)) if s == m),
                    })
                    .collect(),
            )
        }
        Kind::Pick => Some(
            c.rows
                .iter()
                .map(|r| OptionSpec {
                    value: r.key.clone(),
                    text: r.text.clone(),
                    selected: matches!(shown, Some(Field::Str(s)) if *s == r.key),
                })
                .collect(),
        ),
        _ => None,
    }
}

/// The number a component's inputs show, from the gesture's `now`.
pub(crate) fn component_value(role: &str, now: &str) -> Option<String> {
    if let Some(i) = role.strip_prefix("vec:") {
        return dec_nums(now)?.get(i.parse::<usize>().ok()?).map(f64::to_string);
    }
    let (i, axis) = role.strip_prefix("pt:")?.split_once(':')?;
    let p = *dec_points(now)?.get(i.parse::<usize>().ok()?)?;
    Some(if axis == "x" { p[0] } else { p[1] }.to_string())
}

/// What an event on one of these elements sends, as the record's `value` (the key is the caller's):
/// an edit of a component sends the whole value with that component replaced, a click on a point's
/// remove or the add button sends the list without or with a point. `None` when the role is not one
/// of these, or the event is not one that role plays.
pub(crate) fn route(
    c: &Control,
    node: &DomNode,
    role: &str,
    now: &str,
    value: &str,
    phase: Option<Phase>,
) -> Option<Record> {
    let number = |value: &str| match input_value(node, value) {
        Field::Num(n) => Some(n),
        _ => None,
    };
    let field = if let Some(i) = role.strip_prefix("vec:") {
        phase?;
        let mut v = dec_nums(now)?;
        *v.get_mut(i.parse::<usize>().ok()?)? = number(value)?;
        Field::Vec(v)
    } else if let Some(rest) = role.strip_prefix("pt:") {
        phase?;
        let (i, axis) = rest.split_once(':')?;
        let mut p = dec_points(now)?;
        let q = p.get_mut(i.parse::<usize>().ok()?)?;
        q[usize::from(axis != "x")] = number(value)?;
        Field::Points(p)
    } else if let Some(i) = role.strip_prefix("pt-del:") {
        phase.is_none().then_some(())?;
        let mut p = dec_points(now)?;
        let i = i.parse::<usize>().ok()?;
        (i < p.len()).then_some(())?;
        p.remove(i);
        Field::Points(p)
    } else if role == "pt-add" {
        phase.is_none().then_some(())?;
        let mut p = dec_points(now)?;
        (p.len() < points_max(c)).then_some(())?;
        p.push([(LO + HI) / 2.0, (LO + HI) / 2.0]);
        Field::Points(p)
    } else {
        return None;
    };
    Some(Record::new().with("value", field))
}
