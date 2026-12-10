//! A panel's result, a bench-rt value of `packages/view`'s `Box`, read into the solver's tree (`wb_panel::Node`)
//! and the gestures its boxes carry. Names, not positions, as `read` does: the case, field and member names come
//! from the checked program. A prop is passed to the solver under the name the retired JS panel module gives it, so what a box does
//! not take is the solver's G002 and a wrong value its G003; this reads shapes only.
//!
//! A box's `on` is a gesture the core keeps. The solver needs a `send` on a box that sends (a button, a slider),
//! so each gesture's place in [`Read::gestures`] is its `send`'s name (`g0`, `g1`, …): the drawing finds the
//! gesture again from the solved box's props, and no path has to be counted.

use crate::controls::Control;
use crate::node::{Gesture, GestureKind};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig};
use bench_rt::{Rec, Val};
use wb_base::Value;
use wb_panel::ui;
use wb_panel::{Child, Node};

/// The deepest tree a panel may return, as for a view's.
pub const MAX_DEPTH: usize = crate::read::MAX_DEPTH;

/// Why a value is no box.
#[derive(Clone, Debug, PartialEq)]
pub enum PanelReadError {
    /// Not a case of `Box`, or a field of the wrong shape; the text is what it was.
    NotABox(String),
    TooDeep,
}

/// What a slider shows: a range, a step and a value now. A slider the panel binds to a Control
/// (`play(<input>, <value>)`) reads it from the Control's declaration, as a native range input does
/// in a render view (`[gesture.range]`); one bound to a target (`bind(<target>)`) from [`TargetOf`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderState {
    pub min: f64,
    pub max: f64,
    pub value: f64,
    pub step: Option<f64>,
}

/// The state of the slider bound to the target at an address (a path value's string), read by the
/// host from the Program: the target's type range, or a param's `in:` range
/// (`bench_eval::Program::param_range`), and the value it holds now.
pub type TargetOf<'a> = &'a dyn Fn(&str) -> Option<SliderState>;

/// What a caller adds to reading a panel.
#[derive(Default)]
pub struct PanelOptions<'a> {
    /// The declared Controls, which a `play` slider takes its range, step and value from. Without one
    /// a slider runs from 0 to 1 and shows 0.
    pub controls: &'a [Control],
    /// What a `bind` slider shows, by its target's address.
    pub target_of: Option<TargetOf<'a>>,
}

/// A box's gesture, with the one thing a slider's identity needs of it: where it sends to (a `bind`'s target, a
/// `play`'s Control), so a drag never moves to another target. What the gesture sends is not in it.
#[derive(Clone, Debug)]
pub struct PanelGesture {
    pub gesture: Gesture,
    pub target: String,
}

/// A panel read: the solver's tree and its gestures, indexed by the names the tree's `send`s hold.
#[derive(Debug)]
pub struct Read {
    pub node: Node,
    pub gestures: Vec<PanelGesture>,
    /// The Controls the boxes name, for the pickers they open (`file_gestures`).
    pub files: Vec<Control>,
}

/// Reads boxes of one checked program.
pub struct BoxReader<'a> {
    ck: &'a Checked,
}

struct Walk<'a, 'o> {
    r: &'a BoxReader<'a>,
    opts: &'a PanelOptions<'o>,
    gestures: Vec<PanelGesture>,
}

impl<'a> BoxReader<'a> {
    pub fn new(ck: &'a Checked) -> BoxReader<'a> {
        BoxReader { ck }
    }

    /// A panel's result as the solver's tree.
    pub fn read(&self, v: &Val, opts: &PanelOptions) -> Result<Read, PanelReadError> {
        let mut walk = Walk {
            r: self,
            opts,
            gestures: Vec::new(),
        };
        let node = walk.node(v, 0)?;
        Ok(Read {
            node,
            gestures: walk.gestures,
            files: opts.controls.to_vec(),
        })
    }

    fn case<'c>(&'c self, rec: &Rec) -> Option<(&'c str, &'c [FieldSig])> {
        match self.ck.decl(rec.decl)? {
            DeclInfo::Union { cases } => {
                let c = cases.get(rec.index as usize)?;
                Some((c.name.as_str(), c.fields.as_slice()))
            }
            _ => None,
        }
    }

    fn fields<'c>(&'c self, rec: &Rec) -> Option<&'c [FieldSig]> {
        match self.ck.decl(rec.decl)? {
            DeclInfo::Record { fields } => Some(fields.as_slice()),
            _ => None,
        }
    }

    fn member(&self, d: DeclRef, i: u32) -> Option<String> {
        match self.ck.decl(d)? {
            DeclInfo::Enum { members } => members.get(i as usize).cloned(),
            _ => None,
        }
    }
}

/// The value of the field called `name`, by the declaration's field list.
fn field<'v>(values: &'v [Val], sigs: &[FieldSig], name: &str) -> Option<&'v Val> {
    values.get(sigs.iter().position(|f| f.name == name)?)
}

fn number(v: &Val) -> Option<f64> {
    match v {
        Val::F64(x) => Some(*x),
        Val::Int(x) => Some(*x as f64),
        _ => None,
    }
}

impl Walk<'_, '_> {
    fn bad<T>(&self, v: &Val) -> Result<T, PanelReadError> {
        Err(PanelReadError::NotABox(v.show()))
    }

    fn node(&mut self, v: &Val, depth: usize) -> Result<Node, PanelReadError> {
        if depth > MAX_DEPTH {
            return Err(PanelReadError::TooDeep);
        }
        let Val::Case(rec) = v else { return self.bad(v) };
        let Some((case, sigs)) = self.r.case(rec) else {
            return self.bad(v);
        };
        let get = |name: &str| field(&rec.fields, sigs, name);
        let props_val = get("props").ok_or_else(|| PanelReadError::NotABox(v.show()))?;
        match case {
            "row" | "col" => {
                let (props, _) = self.props(props_val, Slot::Press)?;
                let Some(Val::List(kids)) = get("kids") else {
                    return self.bad(v);
                };
                let kids = self.boxes(kids, depth)?;
                Ok(if case == "row" {
                    ui::row(Some(&props), kids)
                } else {
                    ui::col(Some(&props), kids)
                })
            }
            "grid" => {
                let (mut props, _) = self.props(props_val, Slot::Press)?;
                let Some(Val::List(columns)) = get("columns") else {
                    return self.bad(v);
                };
                let sizes = columns
                    .iter()
                    .map(|s| self.size(s).ok_or_else(|| PanelReadError::NotABox(s.show())))
                    .collect::<Result<Vec<_>, _>>()?;
                put(&mut props, "columns", Value::Array(sizes));
                let mut rows: Vec<Child> = Vec::new();
                match get("header") {
                    Some(Val::List(cells)) => {
                        let cells = self.boxes(cells, depth)?;
                        rows.push(Child::Node(ui::grid_row(
                            Some(&Value::object([("header", Value::Bool(true))])),
                            cells,
                        )));
                    }
                    Some(Val::None) | None => {}
                    Some(other) => return self.bad(other),
                }
                let Some(Val::List(body)) = get("rows") else {
                    return self.bad(v);
                };
                for row in body.iter() {
                    rows.push(Child::Node(self.grid_row(row, depth)?));
                }
                Ok(ui::grid(Some(&props), rows))
            }
            "tabs" => {
                let (mut props, _) = self.props(props_val, Slot::Press)?;
                let Some(Val::List(pages)) = get("pages") else {
                    return self.bad(v);
                };
                let mut labels = Vec::new();
                let mut kids: Vec<Child> = Vec::new();
                for page in pages.iter() {
                    let Val::Tuple(pair) = page else { return self.bad(page) };
                    let [Val::Str(label), content] = &pair[..] else {
                        return self.bad(page);
                    };
                    labels.push(Value::string((**label).clone()));
                    kids.push(Child::Node(self.node(content, depth + 1)?));
                }
                put(&mut props, "labels", Value::Array(labels));
                Ok(ui::tabs(Some(&props), kids))
            }
            "label" | "button" => {
                let (props, _) = self.props(props_val, Slot::Press)?;
                let Some(Val::Str(text)) = get("value") else {
                    return self.bad(v);
                };
                Ok(if case == "label" {
                    ui::text(text, Some(&props))
                } else {
                    ui::button(text, Some(&props))
                })
            }
            "slider" => {
                let (mut props, gesture) = self.props(props_val, Slot::Slider)?;
                let state = gesture
                    .and_then(|i| self.slider_state(&self.gestures[i]))
                    .unwrap_or(SliderState {
                        min: 0.0,
                        max: 1.0,
                        value: 0.0,
                        step: None,
                    });
                put(&mut props, "min", Value::Number(state.min));
                put(&mut props, "max", Value::Number(state.max));
                // a value outside its range is the solver's G003; a slider shows its end instead
                let (lo, hi) = (state.min.min(state.max), state.min.max(state.max));
                put(&mut props, "value", Value::Number(state.value.clamp(lo, hi)));
                if let Some(step) = state.step {
                    put(&mut props, "step", Value::Number(step));
                }
                Ok(ui::slider(Some(&props)))
            }
            "meter" => {
                let (mut props, _) = self.props(props_val, Slot::Press)?;
                for name in ["min", "max", "value"] {
                    let n = get(name)
                        .and_then(number)
                        .ok_or_else(|| PanelReadError::NotABox(v.show()))?;
                    put(&mut props, name, Value::Number(n));
                }
                Ok(ui::meter(Some(&props)))
            }
            "space" => {
                let (props, _) = self.props(props_val, Slot::Press)?;
                Ok(ui::space(Some(&props)))
            }
            _ => self.bad(v),
        }
    }

    fn boxes(&mut self, kids: &[Val], depth: usize) -> Result<Vec<Child>, PanelReadError> {
        kids.iter().map(|k| self.node(k, depth + 1).map(Child::Node)).collect()
    }

    fn grid_row(&mut self, v: &Val, depth: usize) -> Result<Node, PanelReadError> {
        let Val::Record(rec) = v else { return self.bad(v) };
        let Some(sigs) = self.r.fields(rec) else {
            return self.bad(v);
        };
        let (Some(props), Some(Val::List(cells))) =
            (field(&rec.fields, sigs, "props"), field(&rec.fields, sigs, "cells"))
        else {
            return self.bad(v);
        };
        let (props, _) = self.props(props, Slot::Press)?;
        let cells = self.boxes(cells, depth)?;
        Ok(ui::grid_row(Some(&props), cells))
    }

    /// A `Size` as the solver's value: pixels, `"fit"`, `"fill"` or `{ fill: <weight> }`.
    fn size(&self, v: &Val) -> Option<Value> {
        let Val::Case(rec) = v else { return None };
        let (case, sigs) = self.r.case(rec)?;
        Some(match case {
            "px" => Value::Number(number(field(&rec.fields, sigs, "n")?)?),
            "fit" => Value::string("fit"),
            "fill" => {
                let w = number(field(&rec.fields, sigs, "weight")?)?;
                if w == 1.0 {
                    Value::string("fill")
                } else {
                    Value::object([("fill", Value::Number(w))])
                }
            }
            _ => return None,
        })
    }

    fn enum_name(&self, v: &Val) -> Option<String> {
        match v {
            Val::Enum(d, i) => self.r.member(*d, *i),
            _ => None,
        }
    }

    /// A `Props` record as the solver's props, with the index of its gesture if it has one. Only what differs from
    /// the default is passed, so a prop a box does not take is a finding only when it was written.
    fn props(&mut self, v: &Val, slot: Slot) -> Result<(Value, Option<usize>), PanelReadError> {
        let Val::Record(rec) = v else { return self.bad(v) };
        let Some(sigs) = self.r.fields(rec) else {
            return self.bad(v);
        };
        let mut out: Vec<(String, Value)> = Vec::new();
        let mut gesture = None;
        for (sig, val) in sigs.iter().zip(rec.fields.iter()) {
            if matches!(val, Val::None) {
                continue;
            }
            let name = sig.name.as_str();
            let bad = || PanelReadError::NotABox(val.show());
            let mut give = |k: &str, v: Value| out.push((k.to_owned(), v));
            match name {
                "width" | "height" => give(name, self.size(val).ok_or_else(bad)?),
                "key" => match val {
                    Val::Str(s) => give("key", Value::string((**s).clone())),
                    _ => return Err(bad()),
                },
                "on" => gesture = Some(self.gesture(val)?),
                "gap" | "pad" => {
                    let n = number(val).ok_or_else(bad)?;
                    if n != 0.0 {
                        give(name, Value::Number(n));
                    }
                }
                "justify" => {
                    let m = self.enum_name(val).ok_or_else(bad)?;
                    give(
                        "justifyContent",
                        Value::string(if m == "between" { "space_between" } else { &m }),
                    );
                }
                "align" => {
                    let m = self.enum_name(val).ok_or_else(bad)?;
                    // `stretch` is the default, which the solver names by leaving it out
                    if m != "stretch" {
                        give("alignItems", Value::string(m));
                    }
                }
                "background" | "color" | "tone" => give(name, Value::string(self.enum_name(val).ok_or_else(bad)?)),
                "line" => {
                    let Val::List(edges) = val else { return Err(bad()) };
                    if !edges.is_empty() {
                        let list = edges
                            .iter()
                            .map(|e| self.enum_name(e).map(Value::string).ok_or_else(bad))
                            .collect::<Result<_, _>>()?;
                        give("line", Value::Array(list));
                    }
                }
                "scroll" | "bold" | "wrap" | "disabled" => match val {
                    Val::Bool(true) => give(name, Value::Bool(true)),
                    Val::Bool(false) => {}
                    _ => return Err(bad()),
                },
                "maxLines" => give(name, Value::Number(number(val).ok_or_else(bad)?)),
                "textAlign" => {
                    let m = self.enum_name(val).ok_or_else(bad)?;
                    give(
                        "align",
                        Value::string(match m.as_str() {
                            "left" => "start",
                            "right" => "end",
                            other => other,
                        }),
                    );
                }
                _ => return Err(bad()),
            }
        }
        if let Some(i) = gesture {
            let name = format!("g{i}");
            let send = match slot {
                Slot::Slider => Value::object([("param", Value::string(name))]),
                Slot::Press => {
                    Value::object([("control", Value::string(name)), ("value", Value::object::<String>([]))])
                }
            };
            out.push(("send".to_owned(), send));
        }
        Ok((Value::object(out), gesture))
    }

    /// What a slider shows, from where its gesture sends: a Control's declaration, or a target's.
    fn slider_state(&self, g: &PanelGesture) -> Option<SliderState> {
        match g.gesture.kind {
            GestureKind::Play => {
                let c = self.opts.controls.iter().find(|c| c.name == g.target)?;
                let (min, max) = c.value_range().filter(|(lo, hi)| lo.is_finite() && hi.is_finite())?;
                let shows = match &g.gesture.val {
                    Val::Case(rec) => {
                        let (_, sigs) = self.r.case(rec)?;
                        match field(&rec.fields, sigs, "shows") {
                            Some(Val::Str(t)) => t.trim().parse::<f64>().ok(),
                            Some(Val::F64(x)) => Some(*x),
                            Some(Val::Int(i)) => Some(*i as f64),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let value = shows
                    .or_else(|| c.first_value().and_then(|f| f.as_f64()))
                    .unwrap_or(min);
                Some(SliderState {
                    min,
                    max,
                    value,
                    step: c.step(),
                })
            }
            GestureKind::Bind => self.opts.target_of.and_then(|f| f(&g.target)),
            _ => None,
        }
    }

    fn gesture(&mut self, v: &Val) -> Result<usize, PanelReadError> {
        let Val::Case(rec) = v else { return self.bad(v) };
        let Some((case, sigs)) = self.r.case(rec) else {
            return self.bad(v);
        };
        let target = ["target", "control"]
            .iter()
            .find_map(|n| match field(&rec.fields, sigs, n) {
                Some(Val::Str(s)) => Some((**s).clone()),
                _ => None,
            })
            .unwrap_or_default();
        self.gestures.push(PanelGesture {
            gesture: Gesture {
                kind: GestureKind::from_case(case),
                val: v.clone(),
            },
            target,
        });
        Ok(self.gestures.len() - 1)
    }
}

#[derive(Clone, Copy)]
enum Slot {
    Press,
    Slider,
}

/// Sets a prop on an object value, in place.
fn put(props: &mut Value, name: &str, v: Value) {
    if let Value::Object(m) = props {
        m.insert(name.to_owned(), v);
    }
}

/// The index a solved box's `send` names: which of [`Read::gestures`] it carries.
pub fn gesture_index(send: &Value) -> Option<usize> {
    let name = send.get("control").or_else(|| send.get("param"))?.as_str()?;
    name.strip_prefix('g')?.parse().ok()
}
