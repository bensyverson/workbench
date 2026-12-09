//! The hold (`[land.extent]`; the retired JS page module's host/view-hold.js): while a pointer is held on a view, the
//! view keeps the geometry the pointer went down on. A drag's previews rebuild the part, a rebuild
//! can move a frame's extent, and a view fitted again under a still pointer would turn it into a
//! new value, which moves the extent again. `PointerHold` says when a pointer is held and when its
//! box is let go; `ExtentHold` is what a held view is handed in the extent's place.
//!
//! It goes by the pointer and not by the drag's events, so it covers a Grip, an input dragged inside
//! a view and a record drag alike, and a view that never ends its drag cannot leave the page held.
//! The page forwards the events (the document's, in the capture phase); nothing here keeps a clock:
//! the host calls `settle` once the event being dispatched has reached every listener, so the view
//! has read where the pointer was let go, in the geometry it was held in.

use crate::node::Extent;
use std::collections::{HashMap, HashSet};

/// What kind of pointer, so that a new press of one kind says the last of that kind was let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerType {
    Mouse,
    Pen,
    Touch,
}

/// The boxes a pointer pressed in and still down holds. `B` names a box (a view).
pub struct PointerHold<B: Copy + Eq + std::hash::Hash> {
    /// The pointers held on a view, each with its type and the box it was pressed in.
    held: HashMap<u32, (PointerType, B)>,
    /// Those whose capture was lost and not yet taken over.
    lost: HashSet<u32>,
    /// The boxes held, until each is said to be released.
    holding: Vec<B>,
}

impl<B: Copy + Eq + std::hash::Hash> Default for PointerHold<B> {
    fn default() -> Self {
        PointerHold {
            held: HashMap::new(),
            lost: HashSet::new(),
            holding: Vec::new(),
        }
    }
}

impl<B: Copy + Eq + std::hash::Hash> PointerHold<B> {
    pub fn new() -> PointerHold<B> {
        PointerHold::default()
    }

    /// A pointerdown on a view, with the box the view is fitted in.
    pub fn press(&mut self, pointer: u32, kind: PointerType, in_box: B) {
        self.held.insert(pointer, (kind, in_box));
        if !self.holding.contains(&in_box) {
            self.holding.push(in_box);
        }
    }

    /// True from a press in a box until `settle` has said it is released.
    pub fn holds(&self, in_box: B) -> bool {
        self.holding.contains(&in_box)
    }

    /// A pointerup or pointercancel anywhere.
    pub fn up(&mut self, pointer: u32) {
        self.held.remove(&pointer);
        self.lost.remove(&pointer);
    }

    /// A pointer moved with `buttons` held: with none, it was let go where nothing heard it.
    pub fn moved(&mut self, pointer: u32, buttons: u32) {
        if buttons == 0 {
            self.up(pointer);
        }
    }

    /// A pointerdown anywhere: a new press of a kind of pointer says the last one of that kind was
    /// let go. A press that is not primary says nothing (`isPrimary` is per type).
    pub fn pressed_elsewhere(&mut self, kind: PointerType, primary: bool) {
        if !primary {
            return;
        }
        let gone: Vec<u32> = self
            .held
            .iter()
            .filter(|(_, (k, _))| *k == kind)
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            self.up(id);
        }
    }

    /// A pointer's capture was lost. A touch's capture passes from the handle to the view as its drag
    /// begins, so only a capture nobody takes over ends the hold: `settle` decides.
    pub fn lost_capture(&mut self, pointer: u32) {
        if self.held.contains_key(&pointer) {
            self.lost.insert(pointer);
        }
    }

    /// A pointer's capture was taken over.
    pub fn got_capture(&mut self, pointer: u32) {
        self.lost.remove(&pointer);
    }

    /// Called once the event being dispatched has reached every listener: the capture nobody took
    /// over is gone, and the boxes with no pointer left are released, in the order they were
    /// pressed. Each is said once.
    pub fn settle(&mut self) -> Vec<B> {
        for id in std::mem::take(&mut self.lost) {
            self.held.remove(&id);
        }
        let held = &self.held;
        let (still, released): (Vec<B>, Vec<B>) = std::mem::take(&mut self.holding)
            .into_iter()
            .partition(|b| held.values().any(|(_, held_in)| held_in == b));
        self.holding = still;
        released
    }
}

/// The extent a held view is shown in: the one it had at the press, until the pointer is let go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtentHold {
    held: Option<Option<Extent>>,
}

impl ExtentHold {
    /// A pointer went down on the view, which is shown in `now`: it keeps that. A second press while
    /// held keeps the first (the geometry the hold began on).
    pub fn press(&mut self, now: Option<Extent>) {
        self.held.get_or_insert(now);
    }

    /// The pointer is let go: the view is fitted again.
    pub fn release(&mut self) {
        self.held = None;
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// The extent to show and to map the pointer in: the held one, else `now`.
    pub fn extent(&self, now: Option<Extent>) -> Option<Extent> {
        self.held.unwrap_or(now)
    }
}
