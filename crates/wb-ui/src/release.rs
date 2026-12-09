//! A drag cancels only when it is released off the page (`[gesture.release]`; Ben, 2026-12-07): outside the
//! viewport, the document's visible area (the artifact's frame when embedded). A release anywhere in the page
//! commits, wherever the view is, because a drag needs to reach past its view (a Grip's handle follows the pointer
//! out of the image). Safari delivers no keys while a button is held, and a pointer let go off the page is the one
//! way left to say "never mind" with the pointer alone; Escape where keys arrive and a lost pointer cancel too.
//! Only the release counts, so previews go on while the pointer is out.
//!
//! The page reports the viewport (`wb_abi::Seen`), which is a browser fact. The points and the box are in the one
//! space the page reports pointer events in: CSS pixels from the top left of the marked box.

/// How far a press may travel and still be a click, in CSS pixels (the retired JS view module's `DRAG_SLOP`).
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

/// Whether a release at `at` is off the page, given the page's `viewport`. A page that reports none leaves every
/// release inside it: the core commits rather than lose a person's drag for want of a browser fact.
pub fn released_off_page(viewport: Option<&Rect>, at: [f64; 2]) -> bool {
    viewport.is_some_and(|v| !v.contains(at))
}
