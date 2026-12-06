//! Which node takes which prop, and what each prop may be.

use crate::node::{Issue, Node, NodeType};
use crate::send::{SEND_FIX, SLIDER_FIX, send_fault, slider_send_fault};
use crate::values::{MOST, Size, num, show};
use wb_base::Value;

pub const COLORS: [&str; 9] = ["paper", "ink", "dim", "hair", "shade", "accent", "good", "warn", "bad"];
const TONES: [&str; 4] = ["accent", "good", "warn", "bad"];
pub const EDGES: [&str; 4] = ["top", "right", "bottom", "left"];
const JUSTIFY: [&str; 4] = ["start", "center", "end", "space_between"];
const ALIGN: [&str; 3] = ["start", "center", "end"];

/// A node's props, in the order they were given: the report prints them so, and a fix changes one in its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props(Vec<(String, Value)>);

impl Props {
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
    /// Sets a prop; one that is there keeps its place.
    pub fn set(&mut self, name: &str, value: Value) {
        match self.0.iter_mut().find(|(k, _)| k == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name.to_string(), value)),
        }
    }
    pub fn remove(&mut self, name: &str) {
        self.0.retain(|(k, _)| k != name);
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn size(&self, name: &str) -> Option<Size> {
        self.get(name).and_then(Size::from_value)
    }
    pub fn width(&self) -> Option<Size> {
        self.size("width")
    }
    pub fn height(&self) -> Option<Size> {
        self.size("height")
    }
    pub fn number(&self, name: &str) -> Option<f64> {
        self.get(name).and_then(Value::as_f64)
    }
    /// A boolean prop; one that is left out is false.
    pub fn flag(&self, name: &str) -> bool {
        matches!(self.get(name), Some(Value::Bool(true)))
    }
    pub fn text(&self, name: &str) -> Option<&str> {
        self.get(name).and_then(Value::as_str)
    }
    pub fn gap(&self) -> f64 {
        self.number("gap").unwrap_or(0.0)
    }
    /// `pad` as (sides, top and bottom), in px.
    pub fn pads(&self) -> (f64, f64) {
        match self.get("pad") {
            Some(Value::Number(n)) => (*n, *n),
            Some(Value::Array(a)) => match a[..] {
                [Value::Number(y), Value::Number(x)] => (x, y),
                _ => (0.0, 0.0),
            },
            _ => (0.0, 0.0),
        }
    }
    pub fn columns(&self) -> Vec<Size> {
        match self.get("columns") {
            Some(Value::Array(a)) => a.iter().filter_map(Size::from_value).collect(),
            _ => Vec::new(),
        }
    }
    pub fn labels(&self) -> Vec<String> {
        match self.get("labels") {
            Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
            _ => Vec::new(),
        }
    }
    pub fn scroll(&self) -> bool {
        self.flag("scroll")
    }
}

fn number(v: &Value) -> bool {
    matches!(v, Value::Number(n) if n.is_finite())
}
fn pixels(v: &Value) -> bool {
    matches!(v, Value::Number(n) if (0.0..=MOST).contains(n))
}
fn boolean(v: &Value) -> bool {
    matches!(v, Value::Bool(_))
}
fn one_of(list: &[&str], v: &Value) -> bool {
    matches!(v, Value::String(s) if list.contains(&s.as_str()))
}
fn size(v: &Value) -> bool {
    Size::from_value(v).is_some()
}

fn size_fix() -> String {
    format!(
        "use a number of pixels, \"fit\", \"fill\" or {{ fill: <weight> }}, no number above {}",
        num(MOST)
    )
}
fn color_fix() -> String {
    format!("use one of the color names: {}", COLORS.join(", "))
}
fn bool_fix() -> String {
    "use true or false".into()
}

/// Whether a prop's value passes, and the fix to say when it does not. `None` for a name no node knows.
fn check(name: &str, v: &Value) -> Option<(bool, String)> {
    let one = |list: &[&str]| (one_of(list, v), format!("use one of: {}", list.join(", ")));
    Some(match name {
        "width" | "height" => (size(v), size_fix()),
        "key" => (
            matches!(v, Value::String(_)) || number(v),
            "use a string or a finite number".into(),
        ),
        "send" => (send_fault(v).is_none(), SEND_FIX.into()),
        "gap" => (pixels(v), "use a number of pixels, 0 or more".into()),
        "pad" => (
            pixels(v) || matches!(v, Value::Array(a) if a.len() == 2 && a.iter().all(pixels)),
            "use <pixels> or [<top and bottom>, <left and right>]".into(),
        ),
        "justifyContent" => one(&JUSTIFY),
        "alignItems" | "align" => one(&ALIGN),
        "background" | "color" => (one_of(&COLORS, v), color_fix()),
        "line" => (
            matches!(v, Value::Bool(true))
                || match v {
                    Value::Array(a) => a.iter().all(|e| one_of(&EDGES, e)),
                    e => one_of(&EDGES, e),
                },
            format!("use true, false, an edge or a list of edges: {}", EDGES.join(", ")),
        ),
        "scroll" | "header" | "bold" | "wrap" | "disabled" => (boolean(v), bool_fix()),
        "tone" => one(&TONES),
        "columns" => (
            matches!(v, Value::Array(a) if !a.is_empty() && a.iter().all(size)),
            format!("use a list of sizes, one for each column; each: {}", size_fix()),
        ),
        "maxLines" => (
            matches!(v, Value::Number(n) if n.fract() == 0.0 && *n >= 1.0 && n.is_finite()),
            "use a whole number of lines, 1 or more".into(),
        ),
        "min" | "max" | "value" => (number(v), "use a number".into()),
        "step" => (
            matches!(v, Value::Number(n) if n.is_finite() && *n > 0.0),
            "use a number above 0".into(),
        ),
        "labels" => (
            matches!(v, Value::Array(a) if a.iter().all(|s| matches!(s, Value::String(_)))),
            "use a list of strings, one for each child".into(),
        ),
        _ => return None,
    })
}

const EVERY: [&str; 4] = ["width", "height", "key", "send"];
const BOX: [&str; 11] = [
    "width",
    "height",
    "key",
    "send",
    "gap",
    "pad",
    "justifyContent",
    "alignItems",
    "background",
    "line",
    "scroll",
];

/// The props a node takes, in the order the messages list them.
pub fn takes(kind: NodeType) -> Vec<&'static str> {
    let with = |more: &[&'static str]| EVERY.iter().copied().chain(more.iter().copied()).collect::<Vec<_>>();
    match kind {
        NodeType::Row | NodeType::Col => BOX.to_vec(),
        NodeType::Grid => with(&["columns", "gap", "pad"]),
        NodeType::GridRow => vec!["key", "send", "background", "line", "header"],
        NodeType::Tabs => with(&["labels"]),
        NodeType::Text => with(&["color", "bold", "wrap", "maxLines", "align"]),
        NodeType::Button => with(&["tone", "disabled"]),
        NodeType::Slider => with(&["min", "max", "value", "step", "disabled"]),
        NodeType::Meter => with(&["min", "max", "value", "tone"]),
        NodeType::Space => EVERY.to_vec(),
    }
}

pub fn fault(node: &mut Node, code: &'static str, message: String, fix: String) {
    node.issues.push(Issue { code, message, fix });
}

/// Puts on `node` the props that hold, and records the others as mistakes, so the rest still solves.
pub fn take_props(node: &mut Node, props: Option<&Value>) {
    let Some(props) = props else { return };
    let Value::Object(given) = props else {
        let t = node.kind.as_str();
        fault(
            node,
            "G001",
            format!("ui.{t} got {} where its props go", show(Some(props))),
            format!("pass an object of props first: ui.{t}({{ <prop>: <value> }}, …); {{}} when it has none"),
        );
        return;
    };
    let allowed = takes(node.kind);
    let t = node.kind.as_str();
    for (name, value) in given.iter() {
        if !allowed.contains(&name.as_str()) {
            let renamed = if name == "fill" && allowed.contains(&"background") {
                "the color behind a box is background; fill is a size. "
            } else {
                ""
            };
            fault(
                node,
                "G002",
                format!("{t} has no prop \"{name}\""),
                format!("{renamed}{t} takes {}", allowed.join(", ")),
            );
            continue;
        }
        // `line: <condition>` that does not hold: kept off the node, so nothing that draws has to know of it.
        if name == "line" && matches!(value, Value::Bool(false)) {
            continue;
        }
        let dragged = name == "send" && node.kind == NodeType::Slider;
        let (ok, fix) = check(name, value).expect("a prop a node takes has a check");
        let send_fault_text = if name == "send" {
            if dragged {
                slider_send_fault(value)
            } else {
                send_fault(value)
            }
        } else {
            None
        };
        if if dragged { send_fault_text.is_none() } else { ok } {
            node.props.set(name, value.clone());
        } else if name == "send" {
            let why = send_fault_text.unwrap_or_default();
            fault(
                node,
                "G006",
                format!("{why}: {}", show(Some(value))),
                (if dragged { SLIDER_FIX } else { SEND_FIX }).into(),
            );
        } else if (name == "color" || name == "background") && matches!(value, Value::String(_)) {
            fault(
                node,
                "G004",
                format!("{name} is {}, not a color name", show(Some(value))),
                fix,
            );
        } else {
            fault(node, "G003", format!("{t} {name} cannot be {}", show(Some(value))), fix);
        }
    }
    if let Some(max_lines) = node.props.number("maxLines")
        && max_lines > 1.0
        && !node.props.flag("wrap")
    {
        fault(
            node,
            "G003",
            format!(
                "text maxLines {} without wrap, so there is only one line",
                num(max_lines)
            ),
            "add wrap: true, or use maxLines: 1".into(),
        );
        node.props.remove("maxLines");
    }
    let fits_content = match node.props.get("height") {
        None => true,
        Some(h) => h.as_str() == Some("fit"),
    };
    if node.props.scroll() && fits_content {
        fault(
            node,
            "G005",
            "scroll on a box whose height is fit never scrolls".into(),
            "give the box height: \"fill\" or a number of pixels, or remove scroll".into(),
        );
        node.props.remove("scroll");
    }
}
