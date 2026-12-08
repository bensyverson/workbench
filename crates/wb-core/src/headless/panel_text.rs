//! A panel as a person reads it: the text of its boxes in reading order. wb-panel solves where a box goes; reading order is
//! the tree's (a row left to right, a column and a grid top to bottom), so no solving is needed to read it.

use super::print::number;
use wb_panel::{Node, NodeType};

/// The lines a panel's tree reads as: a text's string, a button's label, a slider's or meter's value, and each box's
/// children in order. A tabs box reads every tab, not only the chosen one.
pub(super) fn lines(node: &Node) -> Vec<String> {
    let mut out = Vec::new();
    walk(node, &mut out);
    out
}

fn walk(node: &Node, out: &mut Vec<String>) {
    match node.kind {
        NodeType::Text | NodeType::Button => out.extend(node.text.lines().map(str::to_owned)),
        NodeType::Slider | NodeType::Meter => {
            let value = node.props.number("value").map_or_else(String::new, number);
            out.push(format!("{} {value}", node.kind.as_str()).trim_end().to_owned());
        }
        _ => {}
    }
    for (child, _) in node.kids() {
        walk(child, out);
    }
}
