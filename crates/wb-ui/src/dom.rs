//! What the page holds, as data: a tree of DOM nodes with the strings the browser reads. Lowering
//! makes it from typed nodes, the diff turns the last one into the next one's patches, and the
//! gestures the nodes carry stay here, in the core, because only node ids cross.

use crate::node::Gesture;
use bench_rt::Val;
use std::collections::BTreeMap;

/// The gestures an element carries, as the run made them, for the leaves that play them.
#[derive(Clone, Debug, Default)]
pub struct Gestures {
    pub on: Option<Gesture>,
    pub drag: Option<Val>,
    pub over: Option<Val>,
    /// `drop: drop(<input>)` (`[host.gestures]`).
    pub drop: Option<Val>,
    /// Where a drag's point starts: the element's `from`, else its `at` (`[drag.point]`). Neither draws
    /// anything here; `land` places an `at` element on its own.
    pub start: Option<[f64; 2]>,
}

/// What a GPU surface's `<canvas>` shows: the shader (the function value the run made) and the frame its pixels
/// stand for, as `[x0, y0, dx, dy]`: pixel `p` of a `W` by `H` canvas (its center, from the bottom left, as GL counts)
/// shows the point `(x0, y0) + p / (W, H) * (dx, dy)` (`[gpu.pixel]`).
#[derive(Clone, Debug)]
pub struct Canvas {
    pub shader: Val,
    pub frame: [f64; 4],
    /// An accumulating surface's pass count and display function (`[gpu.accumulate]`); `None` for a surface of one pass.
    pub accumulate: Option<Accumulating>,
}

/// What a canvas of an accumulating surface adds: the number of passes its view asked for (as the run wrote it, so it
/// may be wrong: `findings` says so) and the function run on the mean, if there is one.
#[derive(Clone, Debug)]
pub struct Accumulating {
    pub passes: i64,
    pub show: Option<Val>,
}

/// An element, or text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Element {
        tag: String,
        /// Made in the SVG namespace.
        svg: bool,
    },
    Text(String),
}

/// One DOM node of a view.
#[derive(Clone, Debug)]
pub struct DomNode {
    /// The id the page knows it by; 0 until the diff gives one.
    pub id: u32,
    pub kind: Kind,
    /// Attributes by DOM name, after lowering and landing.
    pub attrs: BTreeMap<String, String>,
    /// Properties the browser keeps apart from attributes (`value`, `checked`).
    pub props: BTreeMap<String, String>,
    /// The `schema::event` kinds the page forwards from this node, sorted.
    pub listens: Vec<u32>,
    /// Pointer events report their point in this node's box, and its size is reported (`op::MARK_BOX`).
    pub mark_box: bool,
    /// `key`: how the diff matches this node among its siblings.
    pub key: Option<String>,
    pub gestures: Option<Gestures>,
    /// The element of the rendered tree this node is, numbered in document order; 0 for a node the kit made.
    pub src: u32,
    /// A node the kit made to hold a lifted element in what held it: the `src` whose gestures it stands for (`[land.at]`).
    pub holds: Option<u32>,
    /// A surface's canvas: what the GPU draws into it (`surface::Surfaces`).
    pub canvas: Option<Canvas>,
    /// An image node's canvas: the pixels the page draws into it (`[image.node]`), shared with the run's value.
    pub pixels: Option<crate::image::Pixels>,
    pub kids: Vec<DomNode>,
}

impl DomNode {
    pub fn element(tag: &str, svg: bool) -> DomNode {
        DomNode {
            id: 0,
            kind: Kind::Element {
                tag: tag.to_owned(),
                svg,
            },
            attrs: BTreeMap::new(),
            props: BTreeMap::new(),
            listens: Vec::new(),
            mark_box: false,
            key: None,
            gestures: None,
            src: 0,
            holds: None,
            canvas: None,
            pixels: None,
            kids: Vec::new(),
        }
    }

    pub fn text(s: &str) -> DomNode {
        DomNode {
            kind: Kind::Text(s.to_owned()),
            ..DomNode::element("", false)
        }
    }

    /// The tag, for an element.
    pub fn tag(&self) -> Option<&str> {
        match &self.kind {
            Kind::Element { tag, .. } => Some(tag),
            Kind::Text(_) => None,
        }
    }

    /// Builder: an attribute.
    pub fn with_attr(mut self, name: &str, value: &str) -> DomNode {
        self.attrs.insert(name.to_owned(), value.to_owned());
        self
    }

    /// Builder: children.
    pub fn with_kids(mut self, kids: Vec<DomNode>) -> DomNode {
        self.kids = kids;
        self
    }

    /// The tree as markup: attributes sorted, text escaped. What a test compares the page's DOM to.
    pub fn markup(&self) -> String {
        let mut out = String::new();
        self.write_markup(&mut out);
        out
    }

    fn write_markup(&self, out: &mut String) {
        match &self.kind {
            Kind::Text(t) => escape(t, out),
            Kind::Element { tag, .. } => {
                out.push('<');
                out.push_str(tag);
                for (k, v) in &self.attrs {
                    out.push(' ');
                    out.push_str(k);
                    out.push_str("=\"");
                    escape(v, out);
                    out.push('"');
                }
                out.push('>');
                for k in &self.kids {
                    k.write_markup(out);
                }
                out.push_str("</");
                out.push_str(tag);
                out.push('>');
            }
        }
    }
}

fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}
