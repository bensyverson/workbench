//! A pointer event on a node, as the Grips and the other gestures read it: which phase, which
//! pointer, whether Alt is held, and its point in the view's frame. The page reports the point in
//! CSS pixels from the top left of the marked box and the box's size (`wb_abi::Event`); the frame's
//! extent turns it into the frame's own units (`[land.extent]`, `[land.y]`).

use crate::node::{Extent, Fit};
use wb_abi::Event;
use wb_abi::schema::{event, mods};

/// What the pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    /// The browser lost the pointer.
    Cancel,
}

/// A pointer event the page forwarded from a node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    /// The node whose listener heard it, and the element that was hit.
    pub node: u32,
    pub target: u32,
    pub phase: Phase,
    pub pointer: u32,
    /// The point in CSS pixels from the top left of the marked box, and that box's size.
    pub at: [f64; 2],
    pub size: [f64; 2],
    pub alt: bool,
}

impl PointerEvent {
    /// The pointer event an encoded `Event` is, or `None` for another kind.
    pub fn from_abi(e: &Event) -> Option<PointerEvent> {
        let phase = match e.kind {
            event::POINTER_DOWN => Phase::Down,
            event::POINTER_MOVE => Phase::Move,
            event::POINTER_UP => Phase::Up,
            event::POINTER_CANCEL => Phase::Cancel,
            _ => return None,
        };
        Some(PointerEvent {
            node: e.node,
            target: e.target,
            phase,
            pointer: e.pointer,
            at: [f64::from(e.x), f64::from(e.y)],
            size: [f64::from(e.box_w), f64::from(e.box_h)],
            alt: e.mods & mods::ALT != 0,
        })
    }

    /// Where the pointer is in the frame `extent` fills the box with.
    pub fn frame_point(&self, extent: &Extent) -> Option<[f64; 2]> {
        frame_point(self.at, self.size, extent)
    }
}

/// Where the extent's drawing sits in a box of `size`: its left and top pixel and pixels per frame unit on each axis.
/// A stretched frame fills the box; a uniform one takes one scale for both axes (`[land.units]`), centered.
fn placed(size: [f64; 2], extent: &Extent) -> ([f64; 2], [f64; 2]) {
    let (w, h) = (extent.max[0] - extent.min[0], extent.max[1] - extent.min[1]);
    match extent.fit {
        Fit::Stretch => ([0.0, 0.0], [size[0] / w, size[1] / h]),
        Fit::Uniform => {
            let s = (size[0] / w).min(size[1] / h);
            ([(size[0] - w * s) / 2.0, (size[1] - h * s) / 2.0], [s, s])
        }
    }
}

fn boxed(size: [f64; 2], extent: &Extent) -> bool {
    extent.is_box() && size[0] > 0.0 && size[1] > 0.0 && size[0].is_finite() && size[1].is_finite()
}

/// The frame point under `at`, a point in a box of `size` pixels that the frame's `extent` fills as its `fit` says
/// (`[land.units]`; spare space of a uniform fit is frame points outside the extent). y runs down the box unless
/// the extent says `y: .up` (`[land.y]`), where the box's top is the extent's greatest y. `None` for a box with no
/// area or an extent that is no box (nothing lands there, so there is no frame to point into).
pub fn frame_point(at: [f64; 2], size: [f64; 2], extent: &Extent) -> Option<[f64; 2]> {
    if !boxed(size, extent) {
        return None;
    }
    let (o, k) = placed(size, extent);
    let (u, v) = ((at[0] - o[0]) / k[0], (at[1] - o[1]) / k[1]);
    let y = if extent.y_up {
        extent.max[1] - v
    } else {
        extent.min[1] + v
    };
    Some([extent.min[0] + u, y])
}

/// The point of the box where frame point `p` is drawn: the inverse of `frame_point`.
pub fn box_point(p: [f64; 2], size: [f64; 2], extent: &Extent) -> Option<[f64; 2]> {
    if !boxed(size, extent) {
        return None;
    }
    let (o, k) = placed(size, extent);
    let v = if extent.y_up {
        extent.max[1] - p[1]
    } else {
        p[1] - extent.min[1]
    };
    Some([o[0] + (p[0] - extent.min[0]) * k[0], o[1] + v * k[1]])
}
