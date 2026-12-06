//! The builders a panel's `layout` is given: they make nodes, and record on each the structural mistakes made in
//! making it. A prop that is wrong, a child that is not a node and a tree too deep never stop the build.

use crate::node::{Child, Node, NodeType};
use crate::props::{fault, take_props};
use crate::send::{SEND_FIX, SLIDER_FIX};
use crate::values::{num, show};
use wb_base::Value;

/// The most boxes one inside another: far past any panel, and far short of what overflows a stack. No deeper tree is
/// ever made, so nothing that walks one has to guard itself.
pub const DEEPEST: usize = 200;

/// A value as a message names it.
fn named_value(v: Option<&Value>) -> String {
    match v {
        Some(Value::Array(_)) => "an array".into(),
        v => show(v),
    }
}

fn named(child: &Child) -> String {
    match child {
        Child::Node(n) => format!("a {} node", n.kind.as_str()),
        Child::Undefined => "undefined".into(),
        Child::Null => "null".into(),
        Child::Other(v) => named_value(Some(v)),
    }
}

/// What stands where a child would have made the tree too deep, holding the mistake.
fn left_out(child: &Node) -> Node {
    let mut cut = Node::new(NodeType::Text);
    cut.text = "…".into();
    fault(
        &mut cut,
        "G009",
        format!(
            "a {} that makes the panel more than {DEEPEST} boxes deep is left out, with all it holds",
            child.kind.as_str()
        ),
        format!(
            "keep a panel to {DEEPEST} boxes one inside another: give the items of a list to one box (...<array>), not each to a box inside the last"
        ),
    );
    cut
}

fn unique_keys(node: &mut Node) {
    let keys: Vec<Value> = node.held().iter().filter_map(|c| c.props.get("key").cloned()).collect();
    if let Some(twice) = keys
        .iter()
        .enumerate()
        .find(|(i, k)| keys.iter().position(|o| o == *k) != Some(*i))
        .map(|(_, k)| k.clone())
    {
        fault(
            node,
            "G008",
            format!("two children have the key {}", show(Some(&twice))),
            "give each child of one box its own key".into(),
        );
    }
}

fn adopt_depth(node: &mut Node, child_depth: usize) {
    node.depth = node.depth.max(1 + child_depth);
}

fn make(kind: NodeType, props: Option<&Value>, children: Vec<Child>) -> Node {
    let mut node = Node::new(kind);
    take_props(&mut node, props);
    let t = kind.as_str();
    // A gridRow has a grid over it yet, so it stops one short.
    let room = DEEPEST - if kind == NodeType::GridRow { 2 } else { 1 };
    let mut placed: Vec<Option<Node>> = Vec::new();
    for child in children {
        let kept = match child {
            Child::Null => None,
            Child::Node(n) if n.kind == NodeType::GridRow => {
                fault(
                    &mut node,
                    "G007",
                    format!("{t} got a gridRow, which only a grid holds"),
                    "put it in ui.grid({ columns: [<size>, …] }, …), or use ui.row".into(),
                );
                None
            }
            Child::Node(n) => {
                let kept = if n.depth > room { left_out(&n) } else { n };
                adopt_depth(&mut node, kept.depth);
                Some(kept)
            }
            other => {
                let fix = if matches!(other, Child::Other(Value::Array(_))) {
                    "spread the array into the arguments: ...<array>"
                } else {
                    "a child is a ui node, or null to leave it out: <condition> ? <node> : null"
                };
                fault(
                    &mut node,
                    "G007",
                    format!("{t} got a child that is {}", named(&other)),
                    fix.into(),
                );
                None
            }
        };
        placed.push(kept);
    }
    if kind == NodeType::GridRow {
        node.cells = placed;
    } else {
        node.children = placed.into_iter().flatten().collect();
    }
    unique_keys(&mut node);
    node
}

pub fn row(props: Option<&Value>, children: Vec<Child>) -> Node {
    make(NodeType::Row, props, children)
}

pub fn col(props: Option<&Value>, children: Vec<Child>) -> Node {
    make(NodeType::Col, props, children)
}

pub fn grid_row(props: Option<&Value>, cells: Vec<Child>) -> Node {
    make(NodeType::GridRow, props, cells)
}

pub fn grid(props: Option<&Value>, rows: Vec<Child>) -> Node {
    let mut node = make(NodeType::Grid, props, Vec::new());
    let columns = node.props.columns();
    if node.props.get("columns").is_none() {
        if node.issues.is_empty() {
            fault(
                &mut node,
                "G001",
                "grid needs columns".into(),
                "pass ui.grid({ columns: [<size>, …] }, <gridRow>, …)".into(),
            );
        }
        return node;
    }
    let mut scrolling = false;
    for row in rows {
        match row {
            Child::Null => {}
            Child::Node(r) if r.kind == NodeType::GridRow => {
                if r.cells.len() != columns.len() {
                    fault(
                        &mut node,
                        "G007",
                        format!("grid has {} columns and a row of {}", columns.len(), r.cells.len()),
                        "give every gridRow one entry for each column; null leaves a cell empty".into(),
                    );
                } else {
                    if r.props.flag("header") && scrolling {
                        fault(
                            &mut node,
                            "G007",
                            "a header row comes after a row that is not one".into(),
                            "put the rows with header: true first".into(),
                        );
                    }
                    scrolling |= !r.props.flag("header");
                    adopt_depth(&mut node, r.depth);
                    node.children.push(r);
                }
            }
            other => fault(
                &mut node,
                "G007",
                format!("grid got a row that is {}", named(&other)),
                "each row is ui.gridRow({}, <node>, …), one entry for each column; spread a list of rows: ...<array>"
                    .into(),
            ),
        }
    }
    unique_keys(&mut node);
    node
}

pub fn tabs(props: Option<&Value>, children: Vec<Child>) -> Node {
    let mut node = make(NodeType::Tabs, props, children);
    let labels = node.props.labels().len();
    if labels != node.children.len() {
        let message = format!("tabs has {labels} labels and {} children", node.children.len());
        fault(
            &mut node,
            "G001",
            message,
            "pass one label for each child that is not null".into(),
        );
    }
    node
}

/// A slider or a meter: three numbers that must agree.
fn bar(kind: NodeType, props: Option<&Value>) -> Node {
    let mut node = Node::new(kind);
    take_props(&mut node, props);
    let t = kind.as_str();
    let given = |name: &str| matches!(props, Some(Value::Object(m)) if m.contains_key(name));
    let missing: Vec<&str> = ["min", "max", "value"].into_iter().filter(|n| !given(n)).collect();
    let (min, max, value) = (
        node.props.number("min"),
        node.props.number("max"),
        node.props.number("value"),
    );
    if !missing.is_empty() {
        fault(
            &mut node,
            "G001",
            format!("ui.{t} needs {}", missing.join(", ")),
            format!("pass ui.{t}({{ min: <number>, max: <number>, value: <number> }})"),
        );
    } else if let (Some(min), Some(max)) = (min, max) {
        if max <= min {
            fault(
                &mut node,
                "G003",
                format!("{t} max {} is not above min {}", num(max), num(min)),
                "make max larger than min".into(),
            );
        } else if let Some(value) = value
            && (value < min || value > max)
        {
            fault(
                &mut node,
                "G003",
                format!("{t} value {} is outside {} to {}", num(value), num(min), num(max)),
                "keep value from min to max, or widen the range".into(),
            );
        }
    }
    node
}

/// A text or a button: its string, which must be one.
pub fn leaf(kind: NodeType, string: Option<&Value>, props: Option<&Value>) -> Node {
    let mut node = Node::new(kind);
    take_props(&mut node, props);
    if let Some(Value::String(s)) = string {
        node.text = s.clone();
    } else {
        let fix = if kind == NodeType::Text {
            "pass a string first: ui.text(String(<value>), { <prop>: <value> })"
        } else {
            "pass the label first: ui.button(<string>, { send: <send> })"
        };
        fault(
            &mut node,
            "G001",
            format!("ui.{} needs a string, got {}", kind.as_str(), named_value(string)),
            fix.into(),
        );
    }
    node
}

pub fn text_value(string: Option<&Value>, props: Option<&Value>) -> Node {
    leaf(NodeType::Text, string, props)
}

pub fn text(string: &str, props: Option<&Value>) -> Node {
    text_value(Some(&Value::string(string)), props)
}

pub fn button_value(label: Option<&Value>, props: Option<&Value>) -> Node {
    let mut node = leaf(NodeType::Button, label, props);
    if node.props.get("send").is_none() && !node.props.flag("disabled") && node.issues.is_empty() {
        fault(
            &mut node,
            "G006",
            "a button needs send, or disabled: true".into(),
            SEND_FIX.into(),
        );
    }
    node
}

pub fn button(label: &str, props: Option<&Value>) -> Node {
    button_value(Some(&Value::string(label)), props)
}

pub fn slider(props: Option<&Value>) -> Node {
    let mut node = bar(NodeType::Slider, props);
    if node.props.get("send").is_none() && !node.props.flag("disabled") && node.issues.is_empty() {
        fault(
            &mut node,
            "G006",
            "a slider needs send, or disabled: true".into(),
            SLIDER_FIX.into(),
        );
    }
    node
}

pub fn meter(props: Option<&Value>) -> Node {
    bar(NodeType::Meter, props)
}

pub fn space(props: Option<&Value>) -> Node {
    let mut node = Node::new(NodeType::Space);
    take_props(&mut node, props);
    node
}

/// A node's own props from the pairs given: a convenience for Rust callers that write props as code.
pub fn props<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::object(entries.map(|(k, v)| (k.to_string(), v)))
}

/// One send of a tree: where it is, what carries it and what it sends.
#[derive(Clone, Debug, PartialEq)]
pub struct SendSite {
    pub path: String,
    pub kind: NodeType,
    pub send: Value,
    pub disabled: bool,
    /// A slider's range: the numbers it can send, and its step.
    pub range: Option<(f64, f64, Option<f64>)>,
}

/// Every send of a tree, a disabled node's included, each with the path a solved box has.
pub fn sends_of(root: &Node) -> Vec<SendSite> {
    fn walk(node: &Node, path: &str, out: &mut Vec<SendSite>) {
        if let Some(send) = node.props.get("send") {
            let range = (node.kind == NodeType::Slider).then(|| {
                (
                    node.props.number("min").unwrap_or(0.0),
                    node.props.number("max").unwrap_or(0.0),
                    node.props.number("step"),
                )
            });
            out.push(SendSite {
                path: path.to_string(),
                kind: node.kind,
                send: send.clone(),
                disabled: node.props.flag("disabled"),
                range,
            });
        }
        for (child, i) in node.kids() {
            walk(child, &child_path(path, child, i), out);
        }
    }
    let mut out = Vec::new();
    walk(root, root.kind.as_str(), &mut out);
    out
}

/// A child's path: its parent's, its type and its index (a gridRow's cell is named by its column).
pub fn child_path(path: &str, child: &Node, index: usize) -> String {
    format!("{path}/{}[{index}]", child.kind.as_str())
}
