//! The page's DOM as the patches built it, kept without a browser: what `print` reads of a pane no rendered tree describes
//! (the chrome's panes, the params form, a workbench's text panes), and how many nodes a command changed under each host.

use std::collections::{BTreeMap, BTreeSet};
use wb_abi::Patch;

/// One node: an element (its tag and attributes) or a text node.
#[derive(Clone, Debug, Default)]
struct Node {
    tag: Option<String>,
    text: String,
    attrs: BTreeMap<String, String>,
    parent: u32,
    kids: Vec<u32>,
}

/// Every node the two cores made, by id. The page's fixed nodes (the root and the hosts `page::chrome` makes) exist before
/// any patch names them, so a node first met as a parent is made on the spot.
#[derive(Default)]
pub(crate) struct Mirror {
    nodes: BTreeMap<u32, Node>,
    /// The nodes a patch touched since the last `take_touched`.
    touched: BTreeSet<u32>,
}

impl Mirror {
    pub(crate) fn apply(&mut self, patches: &[Patch]) {
        for p in patches {
            self.apply_one(p);
        }
    }

    fn apply_one(&mut self, p: &Patch) {
        match p {
            Patch::Create { id, parent, tag, .. } => self.insert(*id, *parent, None, Some(tag.clone()), String::new()),
            Patch::CreateBefore {
                id,
                parent,
                before,
                tag,
                ..
            } => self.insert(*id, *parent, Some(*before), Some(tag.clone()), String::new()),
            Patch::TextNode {
                id,
                parent,
                before,
                text,
            } => self.insert(*id, *parent, (*before != 0).then_some(*before), None, text.clone()),
            Patch::Editor { id, parent } => self.insert(*id, *parent, None, Some("editor".into()), String::new()),
            Patch::Attr { id, name, value } => {
                self.node(*id).attrs.insert(name.clone(), value.clone());
                self.touched.insert(*id);
            }
            Patch::RemoveAttr { id, name } => {
                self.node(*id).attrs.remove(name);
                self.touched.insert(*id);
            }
            Patch::Text { id, text } => {
                // an element's text replaces its children, as `textContent` does
                let kids = std::mem::take(&mut self.node(*id).kids);
                for k in kids {
                    self.drop_tree(k);
                }
                self.node(*id).text = text.clone();
                self.touched.insert(*id);
            }
            Patch::Clear { id } => {
                let kids = std::mem::take(&mut self.node(*id).kids);
                for k in kids {
                    self.drop_tree(k);
                }
                self.node(*id).text.clear();
                self.touched.insert(*id);
            }
            Patch::Remove { id } => {
                self.detach(*id);
                self.drop_tree(*id);
            }
            Patch::Move { id, parent, before } => {
                self.detach(*id);
                self.place(*id, *parent, (*before != 0).then_some(*before));
            }
            Patch::Prop { id, name, value } => {
                self.node(*id).attrs.insert(name.clone(), value.clone());
                self.touched.insert(*id);
            }
            // the mirror keeps no pixels: a shot reads an image node's from the view's tree
            Patch::Listen { .. } | Patch::MarkBox { .. } | Patch::UnmarkBox { .. } | Patch::Pixels { .. } => {}
        }
    }

    fn node(&mut self, id: u32) -> &mut Node {
        self.nodes.entry(id).or_default()
    }

    fn insert(&mut self, id: u32, parent: u32, before: Option<u32>, tag: Option<String>, text: String) {
        if self.nodes.contains_key(&id) {
            self.detach(id);
            self.drop_tree(id);
        }
        self.nodes.insert(
            id,
            Node {
                tag,
                text,
                ..Node::default()
            },
        );
        self.place(id, parent, before);
    }

    fn place(&mut self, id: u32, parent: u32, before: Option<u32>) {
        self.node(id).parent = parent;
        let kids = &mut self.node(parent).kids;
        match before.and_then(|b| kids.iter().position(|k| *k == b)) {
            Some(at) => kids.insert(at, id),
            None => kids.push(id),
        }
        self.touched.insert(id);
    }

    /// Whether the page still has node `id`.
    pub(crate) fn has(&self, id: u32) -> bool {
        self.nodes.contains_key(&id)
    }

    fn detach(&mut self, id: u32) {
        let Some(parent) = self.nodes.get(&id).map(|n| n.parent) else {
            return;
        };
        if let Some(p) = self.nodes.get_mut(&parent) {
            p.kids.retain(|k| *k != id);
        }
        self.touched.insert(parent);
    }

    fn drop_tree(&mut self, id: u32) {
        if let Some(n) = self.nodes.remove(&id) {
            self.touched.insert(id);
            for k in n.kids {
                self.drop_tree(k);
            }
        }
    }

    /// The text a person reads in `id`'s subtree, a line per block element that holds text, in document order; blank lines
    /// dropped. An `<input>` reads as its value.
    pub(crate) fn lines(&self, id: u32) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = String::new();
        self.walk(id, &mut line, &mut out);
        flush(&mut line, &mut out);
        out
    }

    fn walk(&self, id: u32, line: &mut String, out: &mut Vec<String>) {
        let Some(n) = self.nodes.get(&id) else { return };
        let block = n.tag.as_deref().is_some_and(is_block);
        if block {
            flush(line, out);
        }
        match n.tag.as_deref() {
            None => line.push_str(&n.text),
            Some("input" | "select" | "textarea") => {
                if let Some(v) = n.attrs.get("value") {
                    if !line.is_empty() && !line.ends_with(' ') {
                        line.push(' ');
                    }
                    line.push_str(&format!("[{v}]"));
                }
            }
            Some(_) => line.push_str(&n.text),
        }
        for k in &n.kids {
            self.walk(*k, line, out);
        }
        if block {
            flush(line, out);
        }
    }

    /// The nodes touched since the last call, counted under each of `hosts` (a touched node is counted for the nearest
    /// host above it).
    pub(crate) fn take_touched(&mut self, hosts: &[u32]) -> BTreeMap<u32, usize> {
        let mut counts = BTreeMap::new();
        for id in std::mem::take(&mut self.touched) {
            let mut at = id;
            for _ in 0..4096 {
                if hosts.contains(&at) {
                    *counts.entry(at).or_insert(0) += 1;
                    break;
                }
                match self.nodes.get(&at) {
                    Some(n) if n.parent != at => at = n.parent,
                    _ => break,
                }
            }
        }
        counts
    }
}

fn flush(line: &mut String, out: &mut Vec<String>) {
    let t = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if !t.is_empty() {
        out.push(t);
    }
    line.clear();
}

/// The tags a browser starts on a line of their own.
fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "div"
            | "p"
            | "pre"
            | "li"
            | "ul"
            | "ol"
            | "tr"
            | "table"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "section"
            | "label"
            | "br"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(id: u32, parent: u32, tag: &str) -> Patch {
        Patch::Create {
            id,
            parent,
            svg: false,
            tag: tag.into(),
        }
    }

    #[test]
    fn text_reads_by_block_and_follows_clear_and_remove() {
        let mut m = Mirror::default();
        m.apply(&[
            create(10, 1, "div"),
            create(11, 10, "div"),
            Patch::Text {
                id: 11,
                text: "T = 1.0".into(),
            },
            create(12, 10, "span"),
            Patch::Text {
                id: 12,
                text: "a".into(),
            },
            create(13, 10, "span"),
            Patch::Text {
                id: 13,
                text: "b".into(),
            },
        ]);
        assert_eq!(m.lines(10), ["T = 1.0", "ab"]);
        m.apply(&[Patch::Remove { id: 12 }]);
        assert_eq!(m.lines(10), ["T = 1.0", "b"]);
        m.apply(&[Patch::Clear { id: 10 }]);
        assert!(m.lines(10).is_empty());
        assert!(!m.has(11));
    }

    #[test]
    fn touched_nodes_are_counted_under_their_host() {
        let mut m = Mirror::default();
        m.apply(&[create(10, 1, "div"), create(20, 1, "div")]);
        m.take_touched(&[]);
        m.apply(&[
            create(11, 10, "div"),
            create(12, 10, "div"),
            // a node touched twice is one node changed
            Patch::Attr {
                id: 11,
                name: "x".into(),
                value: "1".into(),
            },
        ]);
        let counts = m.take_touched(&[10, 20]);
        assert_eq!(counts.get(&10), Some(&2), "{counts:?}");
        assert_eq!(counts.get(&20), None);
    }
}
