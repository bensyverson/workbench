//! The pointer events of one view's Grips: which Grip a press is on, the drag it begins, the frame
//! point of each event in the extent the view was pressed in, and how the drag ends (a release in the
//! view commits; one outside, a cancelled pointer or a scrub cancels; a new record drops it). One
//! drag at a time, by one pointer. The page forwards pointer events and boxes, nothing else.

use crate::dom::DomNode;
use crate::events::{Phase, PointerEvent};
use crate::grip_target::GripMove;
use crate::grips::{Flushed, GripDrag, GripHost, Refusal, Released};
use crate::hold::ExtentHold;
use crate::node::{Extent, Gesture, GestureKind};
use crate::release::{Visible, released_outside};
use crate::view::View;

/// What a pointer event did to the Grips.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Not a Grip's, or the event of another pointer, or a point with no frame.
    Ignored,
    /// A press took hold of a Grip.
    Pressed,
    /// A press on a Grip drawn disabled (its H011): nothing is held.
    Disabled(Refusal),
    /// The hand moved: the value waits for the frame's `flush`.
    Moved,
    /// A release in the view: the drag's commit (or nothing, or a refusal).
    Released(Released),
    /// A release outside the view, or a lost pointer: the preview was taken back through the log.
    Cancelled,
}

struct Active {
    drag: GripDrag,
    pointer: u32,
    /// The press, in the box's pixels, for the release-outside rule.
    from: [f64; 2],
}

/// The Grips of one view.
#[derive(Default)]
pub struct GripDesk {
    active: Option<Active>,
    hold: ExtentHold,
}

impl GripDesk {
    pub fn new() -> GripDesk {
        GripDesk::default()
    }

    /// Whether a drag is in flight.
    pub fn is_dragging(&self) -> bool {
        self.active.is_some()
    }

    /// The extent the view is shown in: the one it was pressed in while a pointer is held, else `now`.
    pub fn extent(&self, now: Option<Extent>) -> Option<Extent> {
        self.hold.extent(now)
    }

    /// Hears a pointer event. `grip` is the move of the Grip the event's target is subject to (from
    /// `grip_at`), `extent` the view's extent now, `visible` what the page reports of the view's box
    /// (when it reports none, the box the event names is all there is).
    pub fn pointer(
        &mut self,
        host: &mut dyn GripHost,
        ev: &PointerEvent,
        grip: Option<&GripMove>,
        extent: Option<Extent>,
        visible: Option<&Visible>,
    ) -> Outcome {
        match ev.phase {
            Phase::Down => {
                let Some(mv) = grip else {
                    return Outcome::Ignored;
                };
                match &self.active {
                    // a new press by the pointer that holds a drag says the last was let go
                    // (view-hold.js): its release was lost, so it is taken back
                    Some(a) if a.pointer == ev.pointer => self.cancel(host),
                    Some(_) => return Outcome::Ignored,
                    None => {}
                }
                self.hold.press(extent);
                let Some(p0) = self.hold.extent(extent).and_then(|e| ev.frame_point(&e)) else {
                    self.hold.release();
                    return Outcome::Ignored;
                };
                match GripDrag::press(host, mv, p0) {
                    Ok(drag) => {
                        self.active = Some(Active {
                            drag,
                            pointer: ev.pointer,
                            from: ev.at,
                        });
                        Outcome::Pressed
                    }
                    Err(r) => {
                        self.hold.release();
                        Outcome::Disabled(r)
                    }
                }
            }
            Phase::Move => {
                let Some(point) = self.point(ev) else {
                    return Outcome::Ignored;
                };
                let a = self.active.as_mut().expect("point found it");
                a.drag.move_to(point, ev.alt);
                Outcome::Moved
            }
            Phase::Up => {
                let Some(point) = self.point(ev) else {
                    return Outcome::Ignored;
                };
                let mut a = self.active.take().expect("point found it");
                self.hold.release();
                a.drag.move_to(point, ev.alt);
                let own = Visible {
                    view: crate::release::Rect {
                        left: 0.0,
                        top: 0.0,
                        right: ev.size[0],
                        bottom: ev.size[1],
                    },
                    area: None,
                };
                if released_outside(visible.unwrap_or(&own), a.from, ev.at) {
                    a.drag.cancel(host);
                    return Outcome::Cancelled;
                }
                Outcome::Released(a.drag.release(host))
            }
            Phase::Cancel => {
                if self.active.as_ref().is_none_or(|a| a.pointer != ev.pointer) {
                    return Outcome::Ignored;
                }
                let mut a = self.active.take().expect("checked");
                self.hold.release();
                a.drag.cancel(host);
                Outcome::Cancelled
            }
        }
    }

    /// The frame point of an event of the pointer that holds the drag, in the held extent.
    fn point(&self, ev: &PointerEvent) -> Option<[f64; 2]> {
        self.active.as_ref().filter(|a| a.pointer == ev.pointer)?;
        self.hold.extent(None).and_then(|e| ev.frame_point(&e))
    }

    /// Previews what the hand left waiting: the host calls it once a frame, so a preview is at most
    /// one rebuild a frame whatever the pointer's rate.
    pub fn flush(&mut self, host: &mut dyn GripHost) -> Flushed {
        let Some(a) = self.active.as_mut() else {
            return Flushed::Nothing;
        };
        let out = a.drag.flush(host);
        if !a.drag.is_live() {
            self.active = None;
            self.hold.release();
        }
        out
    }

    /// Cancels the drag in flight, its preview taken back through the log: before the host moves the
    /// run (a scrub).
    pub fn cancel(&mut self, host: &mut dyn GripHost) {
        if let Some(mut a) = self.active.take() {
            a.drag.cancel(host);
        }
        self.hold.release();
    }

    /// Drops the drag in flight, logging nothing: the run moved under it (a new text).
    pub fn drop_drag(&mut self) {
        self.active = None;
        self.hold.release();
    }
}

/// The move of the Grip an event on `target` is subject to: the nearest node above it that holds an
/// `on:` gesture, if that is a Grip (a handle nested in a sender is a sender's, and the reverse).
pub fn grip_at(view: &View, target: u32, read: &dyn Fn(&Gesture) -> Option<GripMove>) -> Option<(u32, GripMove)> {
    let holder = view.holders(target).into_iter().find(|h| h.gestures.on.is_some())?;
    let g = holder.gestures.on.as_ref().filter(|g| g.kind == GestureKind::Grip)?;
    read(g).map(|m| (holder.id, m))
}

/// Draws each Grip handle of `dom` whose target cannot be written disabled (`[grip.disabled]`): the
/// attribute `wb-disabled` names its code, for the paper's style to dim. Gives each refusal with the
/// node's `src` (the element of the render, numbered in document order) for the page's H011 list.
pub fn mark_disabled(dom: &mut DomNode, why: &mut dyn FnMut(&Gesture) -> Option<Refusal>) -> Vec<(u32, Refusal)> {
    let mut out = Vec::new();
    if let Some(g) = dom
        .gestures
        .as_ref()
        .and_then(|g| g.on.as_ref())
        .filter(|g| g.kind == GestureKind::Grip)
        && let Some(r) = why(g)
    {
        dom.attrs.insert("wb-disabled".into(), r.code.into());
        out.push((dom.src, r));
    }
    for k in &mut dom.kids {
        out.extend(mark_disabled(k, why));
    }
    out
}
