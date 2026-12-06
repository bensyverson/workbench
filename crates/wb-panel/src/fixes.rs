//! A fix is offered only if solving with it adds no new fault: each candidate is made on a copy of the tree, which is
//! solved, and its faults compared with the tree's own.

use crate::candidates::{Candidate, Edit};
use crate::layout::{Layout, layout};
use crate::node::{Node, NodeType};
use crate::problems::{Axis, Found, ProblemKind, px};
use crate::props::Props;
use crate::ui::child_path;
use std::collections::{BTreeMap, HashMap};
use wb_base::Value;

/// A copy of a tree with the edits made. Each copy remembers the path it came from, so a fault found in it can be
/// told from a new one.
fn copy(node: &Node, path: &str, edits: &HashMap<String, Vec<Edit>>) -> Option<Node> {
    let here: &[Edit] = edits.get(path).map_or(&[], Vec::as_slice);
    if here.iter().any(|e| e.remove) {
        return None;
    }
    let mut props: Props = node.props.clone();
    for e in here {
        for (name, value) in &e.set {
            match value {
                None => props.remove(name),
                Some(v) => props.set(name, v.clone()),
            }
        }
        if let Some((at, size)) = e.column {
            let mut columns: Vec<Value> = match props.get("columns") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            while columns.len() <= at {
                columns.push(Value::Null);
            }
            columns[at] = size.to_value();
            props.set("columns", Value::Array(columns));
        }
    }
    let length = if node.kind == NodeType::GridRow {
        node.cells.len()
    } else {
        node.children.len()
    };
    let mut kids: Vec<Option<Node>> = vec![None; length];
    for (child, i) in node.kids() {
        kids[i] = copy(child, &child_path(path, child, i), edits);
    }
    let mut clone = Node::new(node.kind);
    clone.props = props;
    clone.text = node.text.clone();
    clone.origin = Some(path.to_string());
    if node.kind == NodeType::GridRow {
        clone.cells = kids;
    } else {
        clone.children = kids.into_iter().flatten().collect();
    }
    if !here.iter().any(|e| e.wrap) {
        return Some(clone);
    }
    let mut wrapper = Node::new(NodeType::Col);
    wrapper.props.set("height", Value::string("fill"));
    wrapper.props.set("scroll", Value::Bool(true));
    wrapper.children = vec![clone];
    wrapper.origin = Some(format!("new {path}"));
    Some(wrapper)
}

/// What names a fault across a tree and its copies.
fn identity(l: &Layout, f: &Found) -> String {
    let b = &l.items[f.box_id];
    format!(
        "{} {} {}{}{}",
        f.kind.as_str(),
        f.axis.map_or("", Axis::as_str),
        if f.cell { "cell " } else { "" },
        if f.column.is_some() { "column " } else { "" },
        b.node.origin.as_deref().unwrap_or(&b.path)
    )
}

fn severity(l: &Layout, found: &[Found]) -> BTreeMap<String, f64> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for f in found {
        let e = out.entry(identity(l, f)).or_insert(f64::NEG_INFINITY);
        *e = e.max(f.excess);
    }
    out
}

/// Whether the change removes the faults it is for and leaves every other no worse.
fn works(
    node: &Node,
    width: f64,
    height: f64,
    l: &Layout,
    before: &BTreeMap<String, f64>,
    targets: &[String],
    c: &Candidate,
) -> bool {
    if c.edits.is_empty() {
        return false;
    }
    let mut edits: HashMap<String, Vec<Edit>> = HashMap::new();
    for e in &c.edits {
        edits.entry(e.path.clone()).or_default().push(e.clone());
    }
    let Some(tried) = copy(node, node.kind.as_str(), &edits) else {
        return false;
    };
    let root = layout(&tried, width, height, l.measure);
    let after = severity(&root, &root.find(width, height));
    if targets.iter().any(|t| after.contains_key(t)) {
        return false;
    }
    for (id, excess) in &after {
        match before.get(id) {
            Some(was) if *excess <= was + 0.01 => {}
            _ => return false,
        }
    }
    let Some((keep, h)) = &c.keep else { return true };
    root.items
        .iter()
        .any(|b| b.node.origin.as_deref() == Some(keep.as_str()) && b.h >= *h)
}

/// What to say when no change can be offered.
fn fallback(l: &Layout, worst: &Found, excess: f64) -> String {
    let b = &l.items[worst.box_id];
    let path = &b.path;
    if worst.kind == ProblemKind::Unmeasured {
        return format!("leave spare room beside {path}, or use characters with a known width");
    }
    let short = if worst.kind == ProblemKind::Empty {
        format!("{path} has no room")
    } else {
        let how = if worst.axis == Some(Axis::High) {
            " in height"
        } else if matches!(worst.kind, ProblemKind::Squeezed | ProblemKind::Clipped) || worst.axis == Some(Axis::Wide) {
            " in width"
        } else {
            ""
        };
        format!("{path} is {} px short{how}", px(excess))
    };
    let label = if b.node.kind == NodeType::Button {
        "shorten the label, "
    } else {
        ""
    };
    format!(
        "no one change tried here fixes this without a new problem: {short}; {label}take something out or give it more room"
    )
}

/// Adds the way to say a cut is meant, which no layout minds.
fn or_meant(l: &Layout, worst: &Found, text: Option<String>) -> Option<String> {
    let b = &l.items[worst.box_id];
    if worst.kind != ProblemKind::Clipped || b.node.kind != NodeType::Text {
        return text;
    }
    Some(match text {
        Some(t) => format!("{t}; or maxLines: 1 on {} if the cut is meant", b.path),
        None => format!(
            "set maxLines: 1 on {} if the cut is meant; no other change tried here shows it whole without a new problem",
            b.path
        ),
    })
}

/// The fix line of one fault and its repeats: `all` is every fault of the tree, `members` the repeats this line
/// speaks for and `worst` one of them. `l` is the tree solved as it stands.
pub fn fix_for(
    l: &Layout,
    node: &Node,
    width: f64,
    height: f64,
    all: &[Found],
    members: &[&Found],
    worst: &Found,
) -> String {
    let before = severity(l, all);
    let targets: Vec<String> = members.iter().map(|m| identity(l, m)).collect();
    let need = members.iter().map(|m| m.need).fold(f64::NEG_INFINITY, f64::max);
    let excess = members.iter().map(|m| m.excess).fold(f64::NEG_INFINITY, f64::max);
    let each: Vec<Vec<Candidate>> = members.iter().map(|m| l.candidates(m, need, excess)).collect();
    let first = l.candidates(worst, need, excess);
    for candidate in &first {
        if candidate.edits.is_empty() {
            continue;
        }
        let same: Vec<Option<&Candidate>> = each
            .iter()
            .map(|list| list.iter().find(|c| c.id == candidate.id))
            .collect();
        if same.iter().any(Option::is_none) {
            continue;
        }
        let mut edits: Vec<Edit> = Vec::new();
        for e in same.iter().flatten().flat_map(|c| c.edits.iter()) {
            if !edits.contains(e) {
                edits.push(e.clone());
            }
        }
        let tried = Candidate {
            edits,
            ..candidate.clone()
        };
        if works(node, width, height, l, &before, &targets, &tried) {
            return or_meant(l, worst, Some(candidate.text.clone())).unwrap_or_default();
        }
    }
    // A change that is only words (tab labels) is advice, not a change to try.
    let advice = first.iter().find(|c| c.edits.is_empty()).map(|c| c.text.clone());
    or_meant(l, worst, None)
        .or(advice)
        .unwrap_or_else(|| fallback(l, worst, excess))
}
