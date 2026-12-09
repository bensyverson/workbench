//! A panel as a person reads it: the text of its boxes in reading order. wb-panel solves where a box goes; reading order is
//! the tree's (a row left to right, a column and a grid top to bottom), so no solving is needed to read it.

use super::print::number;
use wb_panel::{Node, NodeType};

/// The lines a panel's tree reads as: a text's string, a button's label, a slider's or meter's value, and each box's
/// children in order. A tabs box reads what the page shows: one `tab "<label>"` line for each tab (the shown one marked
/// `(shown)`), then the shown tab's content. The page shows a tabs box's first tab; `tab` names another, for each tabs
/// box that has a tab of that label.
pub(super) fn lines(node: &Node, tab: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    walk(node, tab, &mut out);
    out
}

/// Every tab label of every tabs box in the tree.
pub(super) fn labels(node: &Node) -> Vec<String> {
    let mut out = Vec::new();
    if node.kind == NodeType::Tabs {
        out.extend(node.props.labels());
    }
    for (child, _) in node.kids() {
        out.extend(labels(child));
    }
    out
}

fn walk(node: &Node, tab: Option<&str>, out: &mut Vec<String>) {
    if node.kind == NodeType::Tabs {
        let names = node.props.labels();
        let shown = tab
            .and_then(|t| names.iter().position(|n| n == t))
            .filter(|i| *i < node.children.len())
            .unwrap_or(0);
        for (i, name) in names.iter().enumerate() {
            let mark = if i == shown { " (shown)" } else { "" };
            out.push(format!("tab {}{mark}", super::print::quote_always(name)));
        }
        if let Some(child) = node.children.get(shown) {
            walk(child, tab, out);
        }
        return;
    }
    match node.kind {
        NodeType::Text | NodeType::Button => out.extend(node.text.lines().map(str::to_owned)),
        NodeType::Slider | NodeType::Meter => {
            let value = node.props.number("value").map_or_else(String::new, number);
            out.push(format!("{} {value}", node.kind.as_str()).trim_end().to_owned());
        }
        _ => {}
    }
    for (child, _) in node.kids() {
        walk(child, tab, out);
    }
}
