//! A page as web/dom.js keeps it: nodes by id, patches applied in order, and a panic where dom.js
//! would throw (a patch naming a node that does not exist, an id made twice). The diff's patches must
//! rebuild the tree they describe here.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use wb_abi::Patch;

enum Body {
    Element { tag: String },
    Text(String),
}

struct N {
    body: Body,
    parent: u32,
    attrs: BTreeMap<String, String>,
    props: BTreeMap<String, String>,
    kids: Vec<u32>,
    listens: BTreeSet<u32>,
    boxed: bool,
    pixels: Option<(u32, u32, Vec<u8>)>,
}

pub struct Page {
    nodes: HashMap<u32, N>,
}

impl Page {
    /// A page whose host element is node `host`.
    pub fn new(host: u32) -> Page {
        let mut p = Page { nodes: HashMap::new() };
        p.nodes.insert(
            host,
            N {
                body: Body::Element { tag: "host".into() },
                parent: u32::MAX,
                attrs: BTreeMap::new(),
                props: BTreeMap::new(),
                kids: Vec::new(),
                listens: BTreeSet::new(),
                boxed: false,
                pixels: None,
            },
        );
        p
    }

    fn need(&mut self, id: u32) -> &mut N {
        self.nodes
            .get_mut(&id)
            .unwrap_or_else(|| panic!("a patch names node {id}, which does not exist"))
    }

    fn insert(&mut self, id: u32, parent: u32, before: u32, body: Body) {
        assert!(!self.nodes.contains_key(&id), "node {id} made twice");
        self.nodes.insert(
            id,
            N {
                body,
                parent,
                attrs: BTreeMap::new(),
                props: BTreeMap::new(),
                kids: Vec::new(),
                listens: BTreeSet::new(),
                boxed: false,
                pixels: None,
            },
        );
        self.place(id, parent, before);
    }

    fn place(&mut self, id: u32, parent: u32, before: u32) {
        let p = self.need(parent);
        let at = if before == 0 {
            p.kids.len()
        } else {
            p.kids
                .iter()
                .position(|k| *k == before)
                .unwrap_or_else(|| panic!("node {before} is no child of {parent}"))
        };
        p.kids.insert(at, id);
        self.need(id).parent = parent;
    }

    fn detach(&mut self, id: u32) {
        let parent = self.need(id).parent;
        self.need(parent).kids.retain(|k| *k != id);
    }

    fn forget(&mut self, id: u32) {
        let kids = std::mem::take(&mut self.need(id).kids);
        for k in kids {
            self.forget(k);
        }
        self.nodes.remove(&id);
    }

    pub fn apply(&mut self, patches: &[Patch]) {
        for p in patches {
            match p {
                Patch::Create {
                    id,
                    parent,
                    svg: _,
                    tag,
                } => self.insert(*id, *parent, 0, Body::Element { tag: tag.clone() }),
                Patch::CreateBefore {
                    id,
                    parent,
                    before,
                    svg: _,
                    tag,
                } => self.insert(*id, *parent, *before, Body::Element { tag: tag.clone() }),
                Patch::TextNode {
                    id,
                    parent,
                    before,
                    text,
                } => self.insert(*id, *parent, *before, Body::Text(text.clone())),
                Patch::Move { id, parent, before } => {
                    self.detach(*id);
                    self.place(*id, *parent, *before);
                }
                Patch::Attr { id, name, value } => {
                    self.need(*id).attrs.insert(name.clone(), value.clone());
                }
                Patch::RemoveAttr { id, name } => {
                    assert!(
                        self.need(*id).attrs.remove(name).is_some(),
                        "node {id} has no attribute {name}"
                    );
                }
                Patch::Prop { id, name, value } => {
                    self.need(*id).props.insert(name.clone(), value.clone());
                }
                Patch::Text { id, text } => match &mut self.need(*id).body {
                    Body::Text(t) => *t = text.clone(),
                    Body::Element { .. } => panic!("text patch on element {id}"),
                },
                Patch::Clear { id } => {
                    let kids = std::mem::take(&mut self.need(*id).kids);
                    for k in kids {
                        self.forget(k);
                    }
                }
                Patch::Remove { id } => {
                    self.detach(*id);
                    self.forget(*id);
                }
                Patch::Listen { id, event } => {
                    self.need(*id).listens.insert(*event);
                }
                Patch::MarkBox { id } => self.need(*id).boxed = true,
                Patch::UnmarkBox { id } => self.need(*id).boxed = false,
                Patch::Pixels {
                    id,
                    width,
                    height,
                    rgba,
                } => {
                    let n = self.need(*id);
                    assert!(
                        matches!(&n.body, Body::Element { tag } if tag == "canvas"),
                        "pixels on node {id}, which is no canvas"
                    );
                    n.pixels = Some((*width, *height, rgba.to_vec()));
                }
                Patch::Editor { .. } => panic!("no editor in a view"),
            }
        }
    }

    /// The markup of node `id`'s children, as `DomNode::markup` writes it.
    pub fn markup_of_children(&self, id: u32) -> String {
        self.nodes[&id].kids.iter().map(|k| self.markup(*k)).collect()
    }

    pub fn markup(&self, id: u32) -> String {
        let n = &self.nodes[&id];
        match &n.body {
            Body::Text(t) => escape(t),
            Body::Element { tag } => {
                let attrs: String = n.attrs.iter().map(|(k, v)| format!(" {k}=\"{}\"", escape(v))).collect();
                let kids: String = n.kids.iter().map(|k| self.markup(*k)).collect();
                format!("<{tag}{attrs}>{kids}</{tag}>")
            }
        }
    }

    pub fn props(&self, id: u32) -> &BTreeMap<String, String> {
        &self.nodes[&id].props
    }
    pub fn listens(&self, id: u32) -> Vec<u32> {
        self.nodes[&id].listens.iter().copied().collect()
    }
    /// The pixels the page last drew into canvas `id`: its width, height and RGBA bytes.
    pub fn pixels(&self, id: u32) -> Option<&(u32, u32, Vec<u8>)> {
        self.nodes[&id].pixels.as_ref()
    }
    pub fn boxed(&self, id: u32) -> bool {
        self.nodes[&id].boxed
    }
    pub fn count(&self) -> usize {
        self.nodes.len()
    }
    pub fn children(&self, id: u32) -> Vec<u32> {
        self.nodes[&id].kids.clone()
    }
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}
