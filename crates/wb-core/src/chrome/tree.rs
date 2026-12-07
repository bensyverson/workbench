//! A tree of DOM nodes made the way `Nodes` makes patches (`el`, `el_text`, `svg`), so a pane's code reads the same and ends in
//! a `DomNode` the view diffs. Ids are positions in the arena; the root is 0.

use wb_ui::dom::DomNode;

pub struct Tree {
    nodes: Vec<(usize, DomNode)>,
}

impl Tree {
    /// A tree whose root is `tag` with `attrs`.
    pub fn new(tag: &str, attrs: &[(&str, &str)]) -> Tree {
        let mut t = Tree { nodes: Vec::new() };
        t.nodes.push((0, with_attrs(DomNode::element(tag, false), attrs)));
        t
    }

    pub fn el(&mut self, parent: usize, tag: &str, attrs: &[(&str, &str)]) -> usize {
        self.push(parent, with_attrs(DomNode::element(tag, false), attrs))
    }

    pub fn svg(&mut self, parent: usize, tag: &str, attrs: &[(&str, &str)]) -> usize {
        self.push(parent, with_attrs(DomNode::element(tag, true), attrs))
    }

    pub fn el_text(&mut self, parent: usize, tag: &str, attrs: &[(&str, &str)], text: &str) -> usize {
        let id = self.el(parent, tag, attrs);
        self.text(id, text);
        id
    }

    pub fn text(&mut self, parent: usize, text: &str) {
        self.push(parent, DomNode::text(text));
    }

    /// A node the caller finishes (a key, a listener) before it is placed.
    pub fn node(&mut self, id: usize) -> &mut DomNode {
        &mut self.nodes[id].1
    }

    fn push(&mut self, parent: usize, n: DomNode) -> usize {
        self.nodes.push((parent, n));
        self.nodes.len() - 1
    }

    /// The finished tree: each node's children are the nodes made under it, in order.
    pub fn finish(mut self) -> DomNode {
        while self.nodes.len() > 1 {
            let (parent, mut n) = self.nodes.pop().expect("more than the root");
            // nodes come off last first, so a parent's kids gather reversed; all of a node's kids are
            // popped before it is, so it is turned round as it is placed
            n.kids.reverse();
            self.nodes[parent].1.kids.push(n);
        }
        let mut root = self.nodes.pop().expect("the root").1;
        root.kids.reverse();
        root
    }
}

fn with_attrs(mut n: DomNode, attrs: &[(&str, &str)]) -> DomNode {
    for (k, v) in attrs {
        n.attrs.insert((*k).to_owned(), (*v).to_owned());
    }
    n
}
