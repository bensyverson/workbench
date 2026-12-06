//! The tree `ui` builds and what the solver reads: a node, its props as they passed, and the mistakes made making it.

use crate::props::Props;
use wb_base::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeType {
    Row,
    Col,
    Grid,
    GridRow,
    Tabs,
    Text,
    Button,
    Slider,
    Meter,
    Space,
}

impl NodeType {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeType::Row => "row",
            NodeType::Col => "col",
            NodeType::Grid => "grid",
            NodeType::GridRow => "gridRow",
            NodeType::Tabs => "tabs",
            NodeType::Text => "text",
            NodeType::Button => "button",
            NodeType::Slider => "slider",
            NodeType::Meter => "meter",
            NodeType::Space => "space",
        }
    }
}

/// A structural mistake as it was made, before it has a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub code: &'static str,
    pub message: String,
    pub fix: String,
}

/// A node. A gridRow keeps its cells by column (`None` is an empty cell) and no `children`; any other node keeps
/// `children` and no cells, so each child is held once.
#[derive(Clone, Debug)]
pub struct Node {
    pub kind: NodeType,
    /// Only the props that passed.
    pub props: Props,
    pub children: Vec<Node>,
    pub cells: Vec<Option<Node>>,
    /// A text's string or a button's label; empty otherwise.
    pub text: String,
    pub issues: Vec<Issue>,
    /// Set on a copy a fix is tried on: the path of the node it was copied from.
    pub origin: Option<String>,
    /// How many boxes deep it is, itself counted.
    pub(crate) depth: usize,
}

impl Node {
    pub(crate) fn new(kind: NodeType) -> Node {
        Node {
            kind,
            props: Props::default(),
            children: Vec::new(),
            cells: Vec::new(),
            text: String::new(),
            issues: Vec::new(),
            origin: None,
            depth: 1,
        }
    }

    /// Every child with its index: a gridRow's cell by column, which counts empty cells too.
    pub fn kids(&self) -> Vec<(&Node, usize)> {
        if self.kind == NodeType::GridRow {
            self.cells
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.as_ref().map(|c| (c, i)))
                .collect()
        } else {
            self.children.iter().enumerate().map(|(i, c)| (c, i)).collect()
        }
    }

    /// The children as the key check reads them: a gridRow's cells that are not empty.
    pub(crate) fn held(&self) -> Vec<&Node> {
        self.kids().into_iter().map(|(c, _)| c).collect()
    }
}

/// What may be passed where a node goes.
#[derive(Clone, Debug)]
pub enum Child {
    /// `null`: leaves its place out.
    Null,
    /// What JavaScript calls `undefined`.
    Undefined,
    Node(Node),
    /// A value that is not a node: a mistake, G007.
    Other(Value),
}

impl From<Node> for Child {
    fn from(n: Node) -> Child {
        Child::Node(n)
    }
}

impl From<Option<Node>> for Child {
    fn from(n: Option<Node>) -> Child {
        n.map_or(Child::Null, Child::Node)
    }
}
