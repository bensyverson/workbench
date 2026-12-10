//! The diff from the tree the page holds to the next one, as patches by node id (plan question 9):
//! positional, plus children matched by `key`. A matched node keeps its id, its focus, its caret and
//! its scroll; one that is not matched is removed and made again. The patches are applied in order.
//!
//! Children are matched, then the unmatched old ones are removed, then the new list is walked from its
//! end: a node in the longest run that kept its order stays where it is, any other matched node is
//! moved before the one after it, and a new node is made before it. So a list cut in the middle or
//! reordered costs one patch per node that has to move, and a list that only grows or shrinks at its end
//! costs one per node made or removed.

use crate::dom::{DomNode, Kind};
use crate::image::Pixels;
use std::collections::BTreeMap;
use wb_abi::Patch;

/// The ids a view may make: `next..end`.
#[derive(Clone, Copy, Debug)]
pub struct Ids {
    pub next: u32,
    pub end: u32,
}

pub struct Diff<'a> {
    pub ids: &'a mut Ids,
    pub out: Vec<Patch>,
}

impl Diff<'_> {
    fn alloc(&mut self) -> u32 {
        let id = self.ids.next;
        self.ids.next += 1;
        id
    }

    /// The pixels of canvas `id`: a patch that shares the run's bytes (they are copied once, where the frame is encoded).
    fn pixels(&mut self, id: u32, px: &Pixels) {
        self.out.push(Patch::Pixels {
            id,
            width: px.width,
            height: px.height,
            rgba: px.rgba.clone(),
        });
    }

    /// Makes `old`'s children into `new`, under `parent`; the result is `new` with ids.
    pub fn kids(&mut self, parent: u32, old: &[DomNode], new: Vec<DomNode>) -> Vec<DomNode> {
        let matched = match_kids(old, &new);
        let mut taken = vec![false; old.len()];
        for j in matched.iter().flatten() {
            taken[*j] = true;
        }
        for (j, o) in old.iter().enumerate() {
            if !taken[j] {
                self.out.push(Patch::Remove { id: o.id });
            }
        }
        let order: Vec<usize> = matched.iter().flatten().copied().collect();
        let stable_mask = longest_increasing(&order);
        // which matched positions stay: the k-th matched child is stable when the k-th of `order` is
        let mut stable = vec![false; new.len()];
        let mut k = 0;
        for (i, m) in matched.iter().enumerate() {
            if m.is_some() {
                stable[i] = stable_mask[k];
                k += 1;
            }
        }
        let mut anchor = 0;
        let mut out: Vec<DomNode> = Vec::with_capacity(new.len());
        for (i, n) in new.into_iter().enumerate().rev() {
            let done = match matched[i] {
                Some(j) => {
                    if !stable[i] {
                        self.out.push(Patch::Move {
                            id: old[j].id,
                            parent,
                            before: anchor,
                        });
                    }
                    self.update(&old[j], n)
                }
                None => self.create(parent, anchor, n),
            };
            anchor = done.id;
            out.push(done);
        }
        out.reverse();
        out
    }

    /// `new` as the node `old` is: the same id, patched where they differ.
    fn update(&mut self, old: &DomNode, mut new: DomNode) -> DomNode {
        let id = old.id;
        new.id = id;
        match &new.kind {
            Kind::Text(t) => {
                if old.kind != new.kind {
                    self.out.push(Patch::Text { id, text: t.clone() });
                }
            }
            Kind::Element { .. } => {
                for (k, v) in &new.attrs {
                    if old.attrs.get(k) != Some(v) {
                        self.out.push(Patch::Attr {
                            id,
                            name: k.clone(),
                            value: v.clone(),
                        });
                    }
                }
                for k in old.attrs.keys() {
                    if !new.attrs.contains_key(k) {
                        self.out.push(Patch::RemoveAttr { id, name: k.clone() });
                    }
                }
                for (k, v) in &new.props {
                    if old.props.get(k) != Some(v) {
                        self.out.push(Patch::Prop {
                            id,
                            name: k.clone(),
                            value: v.clone(),
                        });
                    }
                }
                // a property cannot be taken off, so a dropped one is written back to its empty state
                for k in old.props.keys() {
                    if !new.props.contains_key(k) {
                        self.out.push(Patch::Prop {
                            id,
                            name: k.clone(),
                            value: if k == "checked" { "false" } else { "" }.to_owned(),
                        });
                    }
                }
                for e in &new.listens {
                    if !old.listens.contains(e) {
                        self.out.push(Patch::Listen { id, event: *e });
                    }
                }
                // a listener is not taken off: the core ignores an event the node no longer asks for
                if new.mark_box && !old.mark_box {
                    self.out.push(Patch::MarkBox { id });
                } else if !new.mark_box && old.mark_box {
                    self.out.push(Patch::UnmarkBox { id });
                }
                // after the attributes: a canvas's `width` or `height` clears it, so its pixels come last. An image that did
                // not change sends nothing: the page's canvas holds what it drew
                if let Some(px) = &new.pixels
                    && old.pixels.as_ref() != Some(px)
                {
                    self.pixels(id, px);
                }
                let kids = std::mem::take(&mut new.kids);
                new.kids = self.kids(id, &old.kids, kids);
            }
        }
        new
    }

    /// Makes `n` and everything in it, placed before `before` (0: last).
    pub fn create(&mut self, parent: u32, before: u32, mut n: DomNode) -> DomNode {
        let id = self.alloc();
        n.id = id;
        match &n.kind {
            Kind::Text(t) => self.out.push(Patch::TextNode {
                id,
                parent,
                before,
                text: t.clone(),
            }),
            Kind::Element { tag, svg } => {
                self.out.push(if before == 0 {
                    Patch::Create {
                        id,
                        parent,
                        svg: *svg,
                        tag: tag.clone(),
                    }
                } else {
                    Patch::CreateBefore {
                        id,
                        parent,
                        before,
                        svg: *svg,
                        tag: tag.clone(),
                    }
                });
                for (k, v) in &n.attrs {
                    self.out.push(Patch::Attr {
                        id,
                        name: k.clone(),
                        value: v.clone(),
                    });
                }
                for (k, v) in &n.props {
                    self.out.push(Patch::Prop {
                        id,
                        name: k.clone(),
                        value: v.clone(),
                    });
                }
                for e in &n.listens {
                    self.out.push(Patch::Listen { id, event: *e });
                }
                if n.mark_box {
                    self.out.push(Patch::MarkBox { id });
                }
                if let Some(px) = &n.pixels {
                    self.pixels(id, px);
                }
                let kids = std::mem::take(&mut n.kids);
                n.kids = kids.into_iter().map(|k| self.create(id, 0, k)).collect();
            }
        }
        n
    }
}

/// Whether a node of the old tree can stand for one of the new: the same kind of node, the same tag.
fn same_kind(a: &DomNode, b: &DomNode) -> bool {
    match (&a.kind, &b.kind) {
        (Kind::Text(_), Kind::Text(_)) => true,
        // a canvas that holds an image is not the same node as one that does not: the page's canvas is drawn into only by
        // the one that made it
        (Kind::Element { tag: ta, svg: sa }, Kind::Element { tag: tb, svg: sb }) => {
            ta == tb && sa == sb && a.pixels.is_some() == b.pixels.is_some()
        }
        _ => false,
    }
}

/// For each new child, the old child it keeps: the one with its key, or else the one at its place among
/// the children with no key.
fn match_kids(old: &[DomNode], new: &[DomNode]) -> Vec<Option<usize>> {
    let mut by_key: BTreeMap<&str, usize> = BTreeMap::new();
    for (j, o) in old.iter().enumerate() {
        if let Some(k) = &o.key {
            by_key.entry(k.as_str()).or_insert(j);
        }
    }
    let unkeyed: Vec<usize> = (0..old.len()).filter(|j| old[*j].key.is_none()).collect();
    let mut taken = vec![false; old.len()];
    let mut out = vec![None; new.len()];
    let mut ordinal = 0;
    for (i, n) in new.iter().enumerate() {
        match &n.key {
            Some(k) => {
                if let Some(&j) = by_key.get(k.as_str())
                    && !taken[j]
                    && same_kind(&old[j], n)
                {
                    taken[j] = true;
                    out[i] = Some(j);
                }
            }
            None => {
                if let Some(&j) = unkeyed.get(ordinal)
                    && same_kind(&old[j], n)
                {
                    taken[j] = true;
                    out[i] = Some(j);
                }
                ordinal += 1;
            }
        }
    }
    out
}

/// Which items of `seq` are in one longest strictly increasing subsequence of it.
fn longest_increasing(seq: &[usize]) -> Vec<bool> {
    let mut tails: Vec<usize> = Vec::new();
    let mut prev = vec![usize::MAX; seq.len()];
    for i in 0..seq.len() {
        let at = tails.partition_point(|&t| seq[t] < seq[i]);
        if at > 0 {
            prev[i] = tails[at - 1];
        }
        if at == tails.len() {
            tails.push(i);
        } else {
            tails[at] = i;
        }
    }
    let mut mask = vec![false; seq.len()];
    let mut at = tails.last().copied();
    while let Some(i) = at {
        mask[i] = true;
        at = (prev[i] != usize::MAX).then_some(prev[i]);
    }
    mask
}

/// How many nodes a tree has, which is the most ids it can need.
pub fn count(n: &DomNode) -> usize {
    1 + n.kids.iter().map(count).sum::<usize>()
}
