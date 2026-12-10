//! A view as the page holds it: the tree last shown, the ids it may make, and what an event on a node
//! means (which gestures the node it hit holds). A render is read, landed, lowered and diffed against the
//! tree last shown; what crosses to the page is patches by node id.

use crate::diff::{Diff, Ids, count};
use crate::dom::{Canvas, DomNode, Gestures};
use crate::findings::{Finding, duplicate_keys};
use crate::hold_marks::Marker;
use crate::land::land;
use crate::lower::Options;
use crate::node::{Extent, GestureKind, Node};
use std::collections::HashMap;
use wb_abi::Patch;
use wb_abi::schema::hold_mark;

/// A tree with more nodes than the view's range of ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooBig {
    pub nodes: usize,
    pub span: u32,
}

/// What a render gives: the patches that make the page show it, and the render check's findings.
#[derive(Debug)]
pub struct Rendered {
    pub patches: Vec<Patch>,
    pub findings: Vec<Finding>,
}

/// A node that holds gestures, for an event on a node it holds (`View::holders`).
pub struct Holder<'a> {
    /// The node whose gestures these are.
    pub id: u32,
    pub gestures: &'a Gestures,
}

/// A canvas the view holds: the id the page knows it by, and what the GPU draws into it.
pub struct CanvasAt<'a> {
    pub id: u32,
    pub canvas: &'a Canvas,
}

pub struct View {
    host: u32,
    /// How many times the ids started over (`reset`): a canvas id kept across one may name another element.
    generation: u32,
    base: u32,
    span: u32,
    ids: Ids,
    shown: Option<DomNode>,
    /// Each node's parent and its place among the parent's children.
    place: HashMap<u32, (u32, usize)>,
    by_src: HashMap<u32, u32>,
    /// Which hold elements are drawn held (`set_held`): what each render marks the tree it shows with.
    held: Option<Marker>,
    /// The version of the places that are on (`Downs::version`) the marks were last made for (`set_held_at`).
    held_at: Option<u64>,
}

/// Sets or takes off `data-held` on each hold element of `n` by `marker`, and says the patches for the ones whose mark changed
/// (none for a node with no id yet: the diff makes it with the mark it has).
fn mark_held(n: &mut DomNode, marker: &Marker, out: Option<&mut Vec<Patch>>) {
    let mut out = out;
    let want = n
        .gestures
        .as_ref()
        .and_then(|g| g.on.as_ref())
        .filter(|g| g.kind == GestureKind::Hold)
        .map(|g| marker(g));
    if let Some(want) = want {
        let has = n.attrs.contains_key(hold_mark::HELD);
        if want && !has {
            n.attrs.insert(hold_mark::HELD.into(), String::new());
            if let (Some(o), true) = (out.as_deref_mut(), n.id != 0) {
                o.push(Patch::Attr {
                    id: n.id,
                    name: hold_mark::HELD.into(),
                    value: String::new(),
                });
            }
        } else if !want && has {
            n.attrs.remove(hold_mark::HELD);
            if let (Some(o), true) = (out.as_deref_mut(), n.id != 0) {
                o.push(Patch::RemoveAttr {
                    id: n.id,
                    name: hold_mark::HELD.into(),
                });
            }
        }
    }
    for k in &mut n.kids {
        mark_held(k, marker, out.as_deref_mut());
    }
}

impl View {
    /// A view that fills the children of node `host` and makes ids from `first`, `span` of them.
    pub fn new(host: u32, first: u32, span: u32) -> View {
        View {
            host,
            generation: 0,
            base: first,
            span,
            ids: Ids {
                next: first,
                end: first + span,
            },
            shown: None,
            place: HashMap::new(),
            by_src: HashMap::new(),
            held: None,
            held_at: None,
        }
    }

    pub fn host(&self) -> u32 {
        self.host
    }

    /// The tree the page holds.
    pub fn dom(&self) -> Option<&DomNode> {
        self.shown.as_ref()
    }

    /// Reads nothing and runs nothing: `node` landed in `extent`, lowered and shown.
    pub fn render(&mut self, node: &Node, extent: Option<&Extent>, opts: &Options) -> Result<Rendered, TooBig> {
        let mut landed = land(node, extent, opts);
        if let Some(controls) = opts.files {
            crate::file_gestures::mark_files(&mut landed.dom, controls);
        }
        let mut findings = landed.findings;
        findings.extend(duplicate_keys(node));
        let patches = self.show(landed.dom)?;
        Ok(Rendered { patches, findings })
    }

    /// Makes the page show `dom`: the patches from the tree it holds. When the range of ids cannot
    /// hold what might be made, the host is cleared and the tree is made again from the first id.
    pub fn show(&mut self, mut dom: DomNode) -> Result<Vec<Patch>, TooBig> {
        if let Some(m) = &self.held {
            mark_held(&mut dom, m, None);
        }
        let need = count(&dom);
        if need > self.span as usize {
            return Err(TooBig {
                nodes: need,
                span: self.span,
            });
        }
        let mut patches = Vec::new();
        if self.ids.end - self.ids.next < need as u32 {
            patches.extend(self.reset());
        }
        let old: Vec<DomNode> = self.shown.take().into_iter().collect();
        let mut d = Diff {
            ids: &mut self.ids,
            out: patches,
        };
        let mut kids = d.kids(self.host, &old, vec![dom]);
        let patches = d.out;
        self.shown = kids.pop();
        self.reindex();
        Ok(patches)
    }

    /// Which hold elements are drawn held (`[gesture.hold]`): `data-held` on each whose place is on by `marker`, in the tree shown
    /// now and in each tree shown after, until another marker is set. The patches for the marks that changed.
    pub fn set_held(&mut self, marker: Marker) -> Vec<Patch> {
        let mut out = Vec::new();
        if let Some(root) = &mut self.shown {
            mark_held(root, &marker, Some(&mut out));
        }
        self.held = Some(marker);
        out
    }

    /// As `set_held`, for the places that are on at `version`: nothing is done, and no marker made, when the view was marked for
    /// that version already.
    pub fn set_held_at(&mut self, version: u64, marker: &dyn Fn() -> Marker) -> Vec<Patch> {
        if self.held_at == Some(version) {
            return Vec::new();
        }
        self.held_at = Some(version);
        self.set_held(marker())
    }

    /// Empties the host and forgets the tree; the next render starts its ids again.
    pub fn reset(&mut self) -> Vec<Patch> {
        self.generation += 1;
        self.shown = None;
        self.place.clear();
        self.by_src.clear();
        self.ids = Ids {
            next: self.base,
            end: self.base + self.span,
        };
        vec![Patch::Clear { id: self.host }]
    }

    fn reindex(&mut self) {
        self.place.clear();
        self.by_src.clear();
        let Some(root) = &self.shown else { return };
        let mut stack = vec![(root, self.host, 0usize)];
        while let Some((n, parent, at)) = stack.pop() {
            self.place.insert(n.id, (parent, at));
            if n.src != 0 {
                self.by_src.insert(n.src, n.id);
            }
            for (i, k) in n.kids.iter().enumerate() {
                stack.push((k, n.id, i));
            }
        }
    }

    /// How many times the view emptied its host and started its ids again.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// The canvases of the tree the page holds, in document order.
    pub fn canvases(&self) -> Vec<CanvasAt<'_>> {
        fn walk<'a>(n: &'a DomNode, out: &mut Vec<CanvasAt<'a>>) {
            if let Some(canvas) = &n.canvas {
                out.push(CanvasAt { id: n.id, canvas });
            }
            for k in &n.kids {
                walk(k, out);
            }
        }
        let mut out = Vec::new();
        if let Some(root) = &self.shown {
            walk(root, &mut out);
        }
        out
    }

    /// The node with this id.
    pub fn node(&self, id: u32) -> Option<&DomNode> {
        let mut path = Vec::new();
        let mut at = id;
        while at != self.host {
            let (parent, i) = *self.place.get(&at)?;
            path.push(i);
            at = parent;
        }
        let mut n = self.shown.as_ref()?;
        // the root is the host's one child, so its own place is not a step
        path.pop();
        for i in path.into_iter().rev() {
            n = n.kids.get(i)?;
        }
        Some(n)
    }

    /// The nodes at and around `target` up to the view's own root, nearest first, each a node the kit
    /// made for a lifted element standing for the element it holds (`[land.at]`). Empty for a node the
    /// view does not hold (the host, the chrome, an id that is gone): what is outside is no part of it.
    pub fn chain(&self, target: u32) -> Vec<&DomNode> {
        let mut out = Vec::new();
        let mut at = target;
        while at != self.host {
            let Some(n) = self.node(at) else { return Vec::new() };
            out.push(
                n.holds
                    .and_then(|s| self.by_src.get(&s))
                    .and_then(|id| self.node(*id))
                    .unwrap_or(n),
            );
            match self.place.get(&at) {
                Some((p, _)) => at = *p,
                None => return Vec::new(),
            }
        }
        out
    }

    /// The gestures an event on `target` is subject to, nearest first: the node itself if it holds any,
    /// then each node above it that does. A node the kit made to hold a lifted element in what held it
    /// stands for that element (`[land.at]`), so a label inside a handle is the handle's.
    pub fn holders(&self, target: u32) -> Vec<Holder<'_>> {
        let mut out = Vec::new();
        let mut at = target;
        while at != self.host {
            let Some(n) = self.node(at) else { break };
            let owner = n
                .holds
                .and_then(|s| self.by_src.get(&s))
                .and_then(|id| self.node(*id))
                .unwrap_or(n);
            if let Some(g) = &owner.gestures {
                out.push(Holder {
                    id: owner.id,
                    gestures: g,
                });
            }
            match self.place.get(&at) {
                Some((p, _)) => at = *p,
                None => break,
            }
        }
        out
    }
}
