//! A builder for DOM patches: allocates node ids and records creates, attributes and text.

use wb_abi::Patch;

/// The first id of a dynamically made node; the chrome's own nodes have fixed ids below it.
pub const FIRST_DYNAMIC: u32 = 100;

pub struct Nodes {
    next: u32,
    pub patches: Vec<Patch>,
}

impl Nodes {
    pub fn new(next: u32) -> Nodes {
        Nodes {
            next: next.max(FIRST_DYNAMIC),
            patches: Vec::new(),
        }
    }

    pub fn next_id(&self) -> u32 {
        self.next
    }

    /// Makes an HTML element with a chosen id (one of the chrome's fixed ids).
    pub fn put(&mut self, id: u32, parent: u32, tag: &str, attrs: &[(&str, &str)]) {
        self.patches.push(Patch::Create {
            id,
            parent,
            svg: false,
            tag: tag.into(),
        });
        for (name, value) in attrs {
            self.attr(id, name, value);
        }
    }

    /// Takes the patches made so far.
    pub fn take(&mut self) -> Vec<Patch> {
        std::mem::take(&mut self.patches)
    }

    /// Makes an HTML element as `parent`'s last child; returns its id.
    pub fn el(&mut self, parent: u32, tag: &str, attrs: &[(&str, &str)]) -> u32 {
        self.make(parent, tag, false, attrs)
    }

    /// Makes an SVG element as `parent`'s last child; returns its id.
    pub fn svg(&mut self, parent: u32, tag: &str, attrs: &[(&str, &str)]) -> u32 {
        self.make(parent, tag, true, attrs)
    }

    fn make(&mut self, parent: u32, tag: &str, svg: bool, attrs: &[(&str, &str)]) -> u32 {
        let id = self.next;
        self.next += 1;
        self.patches.push(Patch::Create {
            id,
            parent,
            svg,
            tag: tag.into(),
        });
        for (name, value) in attrs {
            self.attr(id, name, value);
        }
        id
    }

    pub fn attr(&mut self, id: u32, name: &str, value: &str) {
        self.patches.push(Patch::Attr {
            id,
            name: name.into(),
            value: value.into(),
        });
    }

    /// Takes an attribute off an element.
    pub fn remove_attr(&mut self, id: u32, name: &str) {
        self.patches.push(Patch::RemoveAttr { id, name: name.into() });
    }

    pub fn text(&mut self, id: u32, text: &str) {
        self.patches.push(Patch::Text { id, text: text.into() });
    }

    /// An element holding only text.
    pub fn el_text(&mut self, parent: u32, tag: &str, attrs: &[(&str, &str)], text: &str) -> u32 {
        let id = self.el(parent, tag, attrs);
        self.text(id, text);
        id
    }

    pub fn clear(&mut self, id: u32) {
        self.patches.push(Patch::Clear { id });
    }

    pub fn listen(&mut self, id: u32, event: u32) {
        self.patches.push(Patch::Listen { id, event });
    }

    /// The node is a box the page reports pointer points against and its size by `RESIZE`.
    pub fn mark_box(&mut self, id: u32) {
        self.patches.push(Patch::MarkBox { id });
    }
}
