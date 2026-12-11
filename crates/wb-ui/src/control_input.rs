//! A view's clicks and bound inputs turned into what they send (`[gesture.send]`, `[gesture.play]`,
//! `[gesture.bind]`, `[gesture.set]`; the retired JS view module's input rules): a click on `send(<input>, <record>)`
//! sends that record, a native control bound by `play` sends `{ value: <its value> }` as a preview on
//! each `input` and a commit at `change`, and `bind` and `set` give a target's value. A value is held to
//! the element's own `min` and `max` as a range input already holds its own (the retired JS view module's `clampInput`);
//! the Control's range is then checked, never clamped.

use crate::controls::{Control, Field, FieldTy, Kind, N012, Record, Refusal};
use crate::dom::DomNode;
use crate::drag_schema::DragSchema;
use crate::events::frame_point;
use crate::node::Extent;
use crate::play::Phase;
use crate::view::View;
use bench_check::{Checked, DeclInfo};
use bench_rt::Val;
use wb_abi::Event;
use wb_abi::schema::event;
use wb_base::Literal;

/// What an event on a view's node sends.
#[derive(Clone, Debug, PartialEq)]
pub enum Routed {
    /// A record to the Control `control` (a keyed Control's instance is in the record's `key`).
    Control {
        control: String,
        record: Record,
        phase: Phase,
    },
    /// A value to the target at `address` (`bind`, `set`).
    Target {
        address: String,
        value: Field,
        phase: Phase,
    },
}

/// What the value of a native input is as the run takes it (the retired JS view module's `inputSends`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sends {
    Number,
    Bool,
    Text,
}

/// The type of the value a native input sends, from its tag and its `type` as the markup writes them.
pub fn input_sends(tag: &str, ty: Option<&str>) -> Sends {
    if !tag.eq_ignore_ascii_case("input") {
        return Sends::Text;
    }
    match ty.map(str::to_ascii_lowercase).as_deref() {
        Some("checkbox") => Sends::Bool,
        Some("range" | "number") => Sends::Number,
        _ => Sends::Text,
    }
}

/// A number held to the input's own `min` and `max`; one that is not a number is returned as it is.
pub fn clamp_input(v: f64, min: Option<&str>, max: Option<&str>) -> f64 {
    if !v.is_finite() {
        return v;
    }
    let lo = min.and_then(|m| m.parse::<f64>().ok()).unwrap_or(f64::NEG_INFINITY);
    let hi = max.and_then(|m| m.parse::<f64>().ok()).unwrap_or(f64::INFINITY);
    v.max(lo).min(hi)
}

/// A native input's value text as the run takes it: a number (an emptied input is 0, as `Number("")`),
/// a bool from a checkbox, text from anything else.
pub fn input_value(el: &DomNode, text: &str) -> Field {
    let tag = el.tag().unwrap_or("");
    let ty = el.attrs.get("type").map(String::as_str);
    match input_sends(tag, ty) {
        Sends::Bool => Field::Bool(text == "true"),
        Sends::Number => {
            let n = if text.trim().is_empty() {
                0.0
            } else {
                text.trim().parse().unwrap_or(f64::NAN)
            };
            Field::Num(clamp_input(
                n,
                el.attrs.get("min").map(String::as_str),
                el.attrs.get("max").map(String::as_str),
            ))
        }
        Sends::Text => Field::Str(text.to_owned()),
    }
}

/// The input's value as the Control's `value` field holds it: a whole number into an `int` (only a `.number`
/// Control's: a view's own record Control gets the fraction refused by its judge, and a tie rounds up as
/// `round_number`'s does), a member of an enum from a select's text, a color from `#rrggbb`.
pub fn fit(c: &Control, f: Field) -> Field {
    let Some(decl) = c.schema.field("value") else { return f };
    match (&decl.ty, f) {
        (FieldTy::Int { .. }, Field::Num(n)) if n.is_finite() && matches!(c.kind, Kind::Number { .. }) => {
            Field::Int(bench_math::round_half_up(n) as i64)
        }
        (FieldTy::F64 { .. }, Field::Int(i)) => Field::Num(i as f64),
        (FieldTy::Member(_), Field::Str(s)) => Field::Member(s),
        (FieldTy::Vec(3), Field::Str(s)) => match hex_color(&s) {
            Some(v) => Field::Vec(v),
            None => Field::Str(s),
        },
        (_, f) => f,
    }
}

/// The literal a value a view sent (`bind`, `set`) writes to a place that holds `place` now: a text is the target's own
/// type when that is a member, a number or a bool (a `set`'s value reaches here as the text it prints as), else a text.
/// `None` for a number that is not finite or a text the place's type cannot read.
pub fn literal_for(place: Option<&Field>, sent: &Field) -> Option<Literal> {
    Some(match (sent, place) {
        (Field::Int(i), _) => Literal::Int(*i),
        (Field::Num(n), _) => Literal::F64(n.is_finite().then_some(*n)?),
        (Field::Bool(b), _) => Literal::Bool(*b),
        (Field::Member(m), _) => Literal::Member(m.clone()),
        (Field::Vec(v), _) => Literal::Vec(v.clone()),
        (Field::Points(p), _) => Literal::Points(p.clone()),
        // `set(<target>, none)`: an optional place's `none` (`[control.auto]`)
        (Field::Auto(_), _) => Literal::None,
        (Field::Str(s), Some(Field::Member(_))) => Literal::Member(s.strip_prefix('.').unwrap_or(s).to_owned()),
        (Field::Str(s), Some(Field::Num(_))) => Literal::F64(s.trim().parse().ok().filter(|n: &f64| n.is_finite())?),
        (Field::Str(s), Some(Field::Int(_))) => Literal::Int(s.trim().parse().ok()?),
        (Field::Str(s), Some(Field::Bool(_))) => Literal::Bool(s.trim().parse().ok()?),
        (Field::Str(s), _) => Literal::Str(s.clone()),
    })
}

fn hex_color(s: &str) -> Option<Vec<f64>> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    (0..3)
        .map(|i| {
            u8::from_str_radix(&h[2 * i..2 * i + 2], 16)
                .ok()
                .map(|b| f64::from(b) / 255.0)
        })
        .collect()
}

fn bad(why: String) -> Refusal {
    Refusal {
        code: N012,
        message: format!("a gesture's payload is not well-typed ({why}), so nothing is sent and the run is unchanged"),
    }
}

/// A gesture's case name and its field values by name.
fn case<'v>(ck: &'v Checked, v: &'v Val) -> Option<(&'v str, Vec<(&'v str, &'v Val)>)> {
    let Val::Case(rec) = v else { return None };
    let DeclInfo::Union { cases } = ck.decl(rec.decl)? else {
        return None;
    };
    let c = cases.get(rec.index as usize)?;
    Some((
        c.name.as_str(),
        c.fields
            .iter()
            .map(|f| f.name.as_str())
            .zip(rec.fields.iter())
            .collect(),
    ))
}

fn val_field<'v>(fields: &[(&str, &'v Val)], name: &str) -> Option<&'v Val> {
    fields.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

/// The text of a `String` field of a gesture.
fn text_of(v: Option<&Val>) -> Option<String> {
    match v? {
        Val::Str(s) => Some((**s).clone()),
        _ => None,
    }
}

/// The address a `bind(<target>)` gesture writes to; `None` for any other gesture.
pub fn bind_target(ck: &Checked, g: &crate::node::Gesture) -> Option<String> {
    let (name, fields) = case(ck, &g.val)?;
    (name == "bind").then(|| text_of(val_field(&fields, "target")))?
}

/// The Control a `play(<control>, <value>)` gesture plays; `None` for any other gesture.
pub fn play_control(ck: &Checked, g: &crate::node::Gesture) -> Option<String> {
    let (name, fields) = case(ck, &g.val)?;
    (name == "play").then(|| text_of(val_field(&fields, "control")))?
}

/// What a `play(<input>, <value>)` gesture shows in its native control: the value as the view printed it
/// (`[gesture.play]`); `None` for any other gesture.
pub fn play_shows(ck: &Checked, g: &crate::node::Gesture) -> Option<String> {
    let (name, fields) = case(ck, &g.val)?;
    if name != "play" {
        return None;
    }
    // the value as it prints: a text as it is, a number or a bool as `{<value>}` writes it
    match val_field(&fields, "shows")? {
        Val::Str(s) => Some((**s).clone()),
        Val::Int(i) => Some(i.to_string()),
        Val::F64(x) => Some(bench_rt::fmt::js_f64(*x)),
        Val::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Reads what an event on a view's node sends: the nearest node at or above the target that holds an
/// `on` gesture is the sender (senders nest, `[gesture.send]`). `controls` are the page's Controls, by
/// which a record is read; a payload that is no well-typed record, or a Control the page lacks, is an
/// N012 refusal, never a crash. An event that sends nothing gives `Ok(None)`.
pub fn route(ck: &Checked, view: &View, controls: &[Control], ev: &Event) -> Result<Option<Routed>, Refusal> {
    route_in(ck, view, controls, ev, None)
}

/// `route` for a view drawn in a frame of `extent`: a click's `send` whose record has the one `point2 @ <F>` field a drag
/// fills (`DragSchema::point`) gets the press's frame point there, so a click says where it happened (`[gesture.send]`).
/// Every other field keeps the written value, and with no extent, no press point or no such field the record is as written.
pub fn route_in(
    ck: &Checked,
    view: &View,
    controls: &[Control],
    ev: &Event,
    extent: Option<&Extent>,
) -> Result<Option<Routed>, Refusal> {
    let phase = match ev.kind {
        event::ACTIVATE => None,
        event::INPUT => Some(Phase::Preview),
        event::CHANGE_VALUE => Some(Phase::Commit),
        _ => return Ok(None),
    };
    // a pick on a select that lists its own options is the picked option's `set` (`[gesture.options]`)
    let picked = match view.node(ev.target) {
        Some(sel) if ev.kind == event::CHANGE_VALUE && sel.tag() == Some("select") && sel.gestures.is_none() => {
            match crate::lower::picked_option(sel, &ev.value).and_then(|o| Some((o.id, o.gestures.as_ref()?))) {
                Some((id, g)) => Some(crate::view::Holder { id, gestures: g }),
                None => return Ok(None),
            }
        }
        _ => None,
    };
    let Some(holder) = picked.or_else(|| view.holders(ev.target).into_iter().find(|h| h.gestures.on.is_some())) else {
        return Ok(None);
    };
    let Some(g) = &holder.gestures.on else { return Ok(None) };
    if let Some(el) = view.node(holder.id)
        && let Some(r) = crate::controls_view::route_generated(controls, el, g, &ev.value, phase)
    {
        return Ok(Some(r));
    }
    if crate::controls_view::read_generated(g).is_some() {
        return Ok(None); // the kit's own, and not played by this event (a held button is `Held`'s)
    }
    let Some((name, fields)) = case(ck, &g.val) else {
        return Err(bad(format!("it is {}", g.val.show())));
    };
    let find = |n: &str| -> Result<&Control, Refusal> {
        controls
            .iter()
            .find(|c| c.name == n)
            .ok_or_else(|| bad(format!("the page has no Control '{n}'")))
    };
    match (name, phase) {
        ("send", None) => {
            let cname = text_of(val_field(&fields, "control")).ok_or_else(|| bad("its control is no name".into()))?;
            let c = find(&cname)?;
            let payload = val_field(&fields, "record").ok_or_else(|| bad("it has no record".into()))?;
            let mut record = Record::read(ck, payload, &c.schema)?;
            if let (Some(extent), Val::Record(r)) = (extent, payload)
                && let Some(point) = DragSchema::of_decl(ck, r.decl).and_then(|s| s.point().map(str::to_owned))
                && let Some([x, y]) = frame_point(
                    [f64::from(ev.x), f64::from(ev.y)],
                    [f64::from(ev.box_w), f64::from(ev.box_h)],
                    extent,
                )
            {
                record.set(&point, Field::Vec(vec![x, y]));
            }
            Ok(Some(Routed::Control {
                control: cname,
                record,
                phase: Phase::Commit,
            }))
        }
        ("set", None | Some(Phase::Commit)) => {
            let address =
                text_of(val_field(&fields, "target")).ok_or_else(|| bad("its target is no address".into()))?;
            // the gesture keeps the value as the view wrote it (a text, a number, a member, a vector): the target's type
            // judges it when it is written
            let value = match val_field(&fields, "value") {
                Some(v) => {
                    crate::controls_read::field_of(ck, v).ok_or_else(|| bad(format!("its value is {}", v.show())))?
                }
                None => return Err(bad("it has no value".into())),
            };
            Ok(Some(Routed::Target {
                address,
                value,
                phase: Phase::Commit,
            }))
        }
        ("play", Some(phase)) => {
            let cname = text_of(val_field(&fields, "control")).ok_or_else(|| bad("its control is no name".into()))?;
            let c = find(&cname)?;
            let Some(el) = view.node(holder.id) else {
                return Ok(None);
            };
            let value = fit(c, input_value(el, &ev.value));
            Ok(Some(Routed::Control {
                control: cname,
                record: Record::new().with("value", value),
                phase,
            }))
        }
        ("bind", Some(phase)) => {
            let address =
                text_of(val_field(&fields, "target")).ok_or_else(|| bad("its target is no address".into()))?;
            let Some(el) = view.node(holder.id) else {
                return Ok(None);
            };
            Ok(Some(Routed::Target {
                address,
                value: input_value(el, &ev.value),
                phase,
            }))
        }
        _ => Ok(None),
    }
}
