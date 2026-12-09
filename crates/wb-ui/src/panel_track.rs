//! A gesture in flight on a panel keeps to the element it began on (gO9SUj's ruling, session 78; option b ruling,
//! session 79). An unkeyed element's identity is its place among the unkeyed of its kind (`panel_draw`'s identities),
//! so one appearing or vanishing above it moves identities, and the diff would give its element to another box. So a
//! press or a slider's drag records the element's content signature at its start: its kind, its label, and what it
//! sends (a slider's target, any other box's whole gesture). At each redraw while the gesture lasts the element is
//! found again: when a redraw moved identities on its path (a box appearing or vanishing beside it or beside a box
//! around it), by signature; otherwise the box at its place is checked against the stored signature, and when they
//! match it is the box (a record may carry run state), when they differ and the stored signature is found alone
//! elsewhere (boxes traded places) the gesture follows it there, and when the stored signature is found nowhere the
//! record just changed and the box stays. Found again by signature exactly once, and alone with it from the start,
//! it keeps the identities it began with (the press or drag goes on on it, whatever its place now); found no time or
//! more than once, the gesture ends and sends nothing. A keyed element is not tracked: its key is its identity.

use crate::node::GestureKind;
use crate::panel_read::{PanelGesture, gesture_index};
use bench_rt::{Val, val_eq};
use std::collections::HashMap;
use wb_panel::{NodeType, SolvedBox, stringify};

/// What an element is, for finding it again across a redraw.
#[derive(Clone, Debug)]
pub struct Signature {
    kind: NodeType,
    label: Option<String>,
    gesture: GestureKind,
    sends: Sends,
}

#[derive(Clone, Debug)]
enum Sends {
    /// A slider's target (a `bind`'s address, a `play`'s Control): its value moves with every frame of the drag.
    To(String),
    /// Any other box's gesture, record and all.
    Value(Val),
}

impl Signature {
    /// The signature of a box that sends; `None` for one that sends nothing.
    pub fn of(b: &SolvedBox, gestures: &[PanelGesture]) -> Option<Signature> {
        let g = gestures.get(gesture_index(b.props.get("send")?)?)?;
        let sends = match g.gesture.kind {
            GestureKind::Bind | GestureKind::Play => Sends::To(g.target.clone()),
            _ => Sends::Value(g.gesture.val.clone()),
        };
        Some(Signature {
            kind: b.kind,
            label: b.text.clone(),
            gesture: g.gesture.kind,
            sends,
        })
    }

    fn same(&self, other: &Signature) -> bool {
        self.kind == other.kind
            && self.label == other.label
            && self.gesture == other.gesture
            && match (&self.sends, &other.sends) {
                (Sends::To(a), Sends::To(b)) => a == b,
                (Sends::Value(a), Sends::Value(b)) => val_eq(a, b),
                _ => false,
            }
    }
}

/// A gesture's element: its signature at the last redraw, whether it was alone with it at the start (and since), the
/// identities (`DomNode::key`) of it and the boxes around it when the gesture began, from the panel's root down, and
/// its place at the last redraw.
#[derive(Clone, Debug)]
pub struct Track {
    sig: Signature,
    alone: bool,
    keys: Vec<String>,
    place: Vec<Level>,
}

/// A box's place under the one around it: its index, and what each of its siblings and it are to identity (a kind,
/// and a key or column if it has one). A box gone from its own place is a change too, though none before it moved.
#[derive(Clone, Debug, PartialEq)]
struct Level {
    index: usize,
    siblings: Vec<(NodeType, Option<String>)>,
}

impl Track {
    /// The track of the box at solver path `path` in `root`, whose element and those around it have `keys`; `None` for
    /// a keyed box (its key is its identity) or one that sends nothing.
    pub fn of(root: &SolvedBox, gestures: &[PanelGesture], path: &str, keys: Vec<String>) -> Option<Track> {
        let chain = chain_to(root, &|b| b.path == path)?;
        let b = *chain.last()?;
        if b.props.get("key").is_some() {
            return None;
        }
        let sig = Signature::of(b, gestures)?;
        let alone = matches(root, gestures, &sig).len() == 1;
        Some(Track {
            sig,
            alone,
            keys,
            place: places(&chain),
        })
    }

    /// The element found again in a new solve: the solver path of its box, and the identities (by solver path) that
    /// keep its element and those around it; `None` when the gesture must end. When its siblings and those of each
    /// box around it are what they were at the last redraw, the box at its place is compared against the stored
    /// signature: when they match, it is the box (a record may carry run state); when they differ, the stored
    /// signature is searched for elsewhere (unkeyed boxes traded places) or kept at this place (the record just
    /// changed). Otherwise it is the one box with its signature, if it was alone with it.
    pub fn refind(&mut self, root: &SolvedBox, gestures: &[PanelGesture]) -> Option<(String, HashMap<String, String>)> {
        let chain = match self.by_place(root) {
            Some(chain) => {
                let b = *chain.last()?;
                let found_sig = Signature::of(b, gestures)?;
                if found_sig.same(&self.sig) {
                    // Same signature at this place: keep going (a record may carry run state that changed the
                    // value, but the kind/label/target are the same).
                    self.sig = found_sig;
                    self.alone &= matches(root, gestures, &self.sig).len() == 1;
                    chain
                } else {
                    // Signature differs at this place. Two possibilities:
                    // (1) Boxes traded places: the stored signature exists elsewhere in the tree.
                    // (2) The box's record changed (run state): no box has the stored signature.
                    // Fall to the signature search. If it finds the stored signature uniquely, use it (case 1).
                    // If it finds nothing, the record just changed: keep this place (case 2).
                    // If ambiguous, end the gesture.
                    let found = matches(root, gestures, &self.sig);
                    match found.len() {
                        1 if self.alone => found.into_iter().next().unwrap(),
                        0 | 1 => {
                            // No box has the stored signature (the record changed), or the gesture began beside a
                            // box with the same one, so the single match is that other box: keep this place.
                            self.sig = found_sig;
                            self.alone &= matches(root, gestures, &self.sig).len() == 1;
                            chain
                        }
                        _ => return None, // ambiguous: end the gesture
                    }
                }
            }
            None if self.alone => self.by_signature(root, gestures)?,
            None => return None,
        };
        let mut pins = HashMap::new();
        let same_depth = chain.len() == self.keys.len();
        for (depth, b) in chain.iter().enumerate().skip(1) {
            let last = depth == chain.len() - 1;
            let key = if last {
                self.keys.last()
            } else if same_depth {
                self.keys.get(depth)
            } else {
                None
            };
            // only a place among the unkeyed of its kind is kept, and only for a box of that kind; a slider's target
            // is added again by `identities`, so one that sends elsewhere is still another element
            let place = key.map(|k| k.split_once('>').map_or(k.as_str(), |(p, _)| p));
            if let Some(place) = place
                && b.props.get("key").is_none()
                && b.col.is_none()
                && place
                    .strip_prefix(b.kind.as_str())
                    .is_some_and(|rest| rest.starts_with('#'))
            {
                pins.insert(b.path.clone(), place.to_owned());
            }
        }
        self.place = places(&chain);
        Some((chain.last()?.path.clone(), pins))
    }

    /// The boxes down to the element's place, if its siblings and those of each box around it are unchanged.
    fn by_place<'a>(&self, root: &'a SolvedBox) -> Option<Vec<&'a SolvedBox>> {
        let mut chain = vec![root];
        for level in &self.place {
            let parent = *chain.last()?;
            if shapes(parent) != level.siblings {
                return None;
            }
            chain.push(parent.children.get(level.index)?);
        }
        Some(chain)
    }

    /// The one box with the stored signature, found by walking the tree. Returns `None` when not alone.
    fn by_signature<'a>(&self, root: &'a SolvedBox, gestures: &[PanelGesture]) -> Option<Vec<&'a SolvedBox>> {
        let found = matches(root, gestures, &self.sig);
        let [chain] = &found[..] else { return None };
        Some(chain.clone())
    }
}

/// What the children of `parent` are to identity.
fn shapes(parent: &SolvedBox) -> Vec<(NodeType, Option<String>)> {
    parent
        .children
        .iter()
        .map(|c| {
            let own = c.props.get("key").map(stringify).or(c.col.map(|n| format!("@{n}")));
            (c.kind, own)
        })
        .collect()
}

/// The place of each box of `chain` under the one before it.
fn places(chain: &[&SolvedBox]) -> Vec<Level> {
    chain
        .windows(2)
        .filter_map(|w| {
            let index = w[0].children.iter().position(|c| std::ptr::eq(c, w[1]))?;
            Some(Level {
                index,
                siblings: shapes(w[0]),
            })
        })
        .collect()
}

/// The boxes from `root` down to the first that `hit` takes.
fn chain_to<'a>(root: &'a SolvedBox, hit: &dyn Fn(&SolvedBox) -> bool) -> Option<Vec<&'a SolvedBox>> {
    fn walk<'a>(b: &'a SolvedBox, hit: &dyn Fn(&SolvedBox) -> bool, path: &mut Vec<&'a SolvedBox>) -> bool {
        path.push(b);
        if hit(b) || b.children.iter().any(|c| walk(c, hit, path)) {
            return true;
        }
        path.pop();
        false
    }
    let mut path = Vec::new();
    walk(root, hit, &mut path).then_some(path)
}

/// The chain from the root to each box with the signature `sig`, keyed or not.
fn matches<'a>(root: &'a SolvedBox, gestures: &[PanelGesture], sig: &Signature) -> Vec<Vec<&'a SolvedBox>> {
    fn walk<'a>(
        b: &'a SolvedBox,
        gestures: &[PanelGesture],
        sig: &Signature,
        path: &mut Vec<&'a SolvedBox>,
        out: &mut Vec<Vec<&'a SolvedBox>>,
    ) {
        path.push(b);
        if b.kind == sig.kind && Signature::of(b, gestures).is_some_and(|s| s.same(sig)) {
            out.push(path.clone());
        }
        for c in &b.children {
            walk(c, gestures, sig, path, out);
        }
        path.pop();
    }
    let mut out = Vec::new();
    walk(root, gestures, sig, &mut Vec::new(), &mut out);
    out
}
