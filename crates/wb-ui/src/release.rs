//! A drag released outside its view is cancelled (`[gesture.release]`; kit/view/release.js): Safari
//! delivers no keys while a button is held, so Escape cannot be the only way out. One rule decides it
//! for every kind of drag. Only the release counts, so previews go on while the pointer is out.
//!
//! By geometry, not hit test: a stacked view takes no hits where it lets the pointer through, and a
//! handle that follows the pointer out would hit itself. The page reports the boxes (`Visible`): what
//! it shows of the view's box, and of the box a host marked as holding it, each less what the
//! scrolling and clipping elements around it and the window cut off, which are browser facts. The
//! points and boxes are in the one space the page reports pointer events in: CSS pixels from the top
//! left of the marked box.

/// How far a press may travel and still be a click, in CSS pixels (kit/view's `DRAG_SLOP`).
pub const DRAG_SLOP: f64 = 3.0;

/// A box in the page's pointer space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn contains(&self, p: [f64; 2]) -> bool {
        p[0] >= self.left && p[0] < self.right && p[1] >= self.top && p[1] < self.bottom
    }
}

/// What shows of a view, as the page reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visible {
    /// The view's own box, or for a view with no frame (whose markup the page lays out as written)
    /// the box of what it draws.
    pub view: Rect,
    /// The nearest box a host marked as holding it (the whole stack for a stacked layer, the whole
    /// cell for a view with no frame), if any.
    pub area: Option<Rect>,
}

/// Whether a release at `to` is outside what a person sees of a view that a press at `from` began
/// on. A release within a click's travel of the press is never outside, so a handle that overhangs
/// its view still clicks.
pub fn released_outside(visible: &Visible, from: [f64; 2], to: [f64; 2]) -> bool {
    if (to[0] - from[0]).hypot(to[1] - from[1]) < DRAG_SLOP {
        return false;
    }
    !(visible.view.contains(to) || visible.area.is_some_and(|a| a.contains(to)))
}
