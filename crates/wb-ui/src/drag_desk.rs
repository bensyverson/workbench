//! The pointer events of one page's record drags (`[drag.record]`, `[gesture.release]`): which handle a press is on, the
//! extent it is held in, and the records [`Dragger`] says to play for each event and each frame. The counterpart of
//! [`crate::grip_desk::GripDesk`]: one drag at a time, by one pointer, and no run or DOM.

use crate::control_input::Routed;
use crate::drag::DragSpec;
use crate::dragger::{Dragger, Pointer, Scene, Sent};
use crate::events::{Phase, PointerEvent};
use crate::hold::ExtentHold;
use crate::node::{Extent, GestureKind};
use crate::release::{Rect, released_off_page};
use crate::view::View;
use bench_check::Checked;
use wb_abi::Event;

#[derive(Default)]
pub struct DragDesk {
    dragger: Dragger,
    /// The pointer that holds the press or drag.
    pointer: Option<u32>,
    hold: ExtentHold,
}

impl DragDesk {
    pub fn new() -> DragDesk {
        DragDesk::default()
    }

    /// Whether a press or a drag is held: the host then sends frames and calls [`DragDesk::flush`] on each.
    pub fn is_held(&self) -> bool {
        self.dragger.is_held()
    }

    /// Hears a pointer event on a node of `view`, `extent` being the view's now (read at a press; the drag keeps it) and
    /// `viewport` the page's visible area at a release. `None` when the event is no record drag's, for the host to give to
    /// the other gestures. Otherwise the records to route and whether the event is the desk's: `false` says a press only took
    /// back a drag whose release was lost, so the press itself belongs to the other gestures too (a Grip, a hold, another
    /// handle), and the host routes the records and then handles the press as it does any.
    pub fn pointer(
        &mut self,
        ck: &Checked,
        view: &View,
        ev: &Event,
        extent: Option<Extent>,
        viewport: Option<&Rect>,
    ) -> Option<(Vec<Routed>, bool)> {
        let pe = PointerEvent::from_abi(ev)?;
        if pe.phase == Phase::Down {
            return self.press(ck, view, ev, &pe, extent);
        }
        if self.pointer != Some(pe.pointer) {
            return None;
        }
        let extent = self.hold.extent(extent);
        let at = Pointer::of(ev, extent.as_ref())?;
        let scene = Scene {
            ck,
            view,
            extent: extent.as_ref(),
        };
        let sent = match pe.phase {
            Phase::Down => Vec::new(),
            Phase::Move => {
                self.dragger.moved(at);
                Vec::new()
            }
            Phase::Up => {
                let sent = if released_off_page(viewport, pe.at) {
                    self.dragger.cancel()
                } else {
                    self.dragger.release(&scene, at)
                };
                self.let_go();
                routed(sent)
            }
            Phase::Cancel => self.cancel(),
        };
        Some((sent, true))
    }

    fn press(
        &mut self,
        ck: &Checked,
        view: &View,
        ev: &Event,
        pe: &PointerEvent,
        extent: Option<Extent>,
    ) -> Option<(Vec<Routed>, bool)> {
        // a new press says the last drag's click has come or never will
        self.dragger.reset();
        // by the pointer that holds a drag it also says the release was lost: that drag is taken back
        let lost = if self.pointer == Some(pe.pointer) {
            self.cancel()
        } else {
            Vec::new()
        };
        let spec = (self.pointer.is_none()).then(|| drag_at(ck, view, pe.target)).flatten();
        let held = spec.and_then(|spec| {
            let at = Pointer::of(ev, extent.as_ref())?;
            self.dragger.press(spec, at).then(|| {
                self.pointer = Some(pe.pointer);
                self.hold.press(extent);
            })
        });
        // a press that begins a drag is the desk's; one that only takes back a lost drag's preview is not, and the
        // press itself goes on to the other gestures
        if held.is_some() {
            return Some((lost, true));
        }
        (!lost.is_empty()).then_some((lost, false))
    }

    /// A frame passed: the preview the drag owes, or the `outside` of leaving every target.
    pub fn flush(&mut self, ck: &Checked, view: &View) -> Vec<Routed> {
        let extent = self.hold.extent(None);
        routed(self.dragger.flush(&Scene {
            ck,
            view,
            extent: extent.as_ref(),
        }))
    }

    /// The run moved under the drag (a scrub, a new text), or the pointer was lost: the cancel that follows a preview.
    pub fn cancel(&mut self) -> Vec<Routed> {
        let sent = self.dragger.cancel();
        self.let_go();
        routed(sent)
    }

    /// Whether the click that just came is the end of a drag that began, and so no click; asked once for each click.
    pub fn swallows(&mut self) -> bool {
        // the page's event has no click count, so every click is taken for a pointer's; asked once, then forgotten
        let swallow = self.dragger.swallows(1);
        self.dragger.reset();
        swallow
    }

    fn let_go(&mut self) {
        self.pointer = None;
        self.hold.release();
    }
}

/// The records to play, as the other gestures of a view hand them to the host.
fn routed(sent: Vec<Sent>) -> Vec<Routed> {
    sent.into_iter()
        .map(|s| Routed::Control {
            control: s.control,
            record: s.record,
            phase: s.phase,
        })
        .collect()
}

/// The drag a press on `target` begins: the nearest node at or above it that carries a `drag:`, unless a handle of its own
/// gesture (a Grip, a hold, a bound or played input, a picker) is nearer. A sender inside a drag's handle keeps its click and
/// the handle still drags (`[gesture.one]`).
fn drag_at(ck: &Checked, view: &View, target: u32) -> Option<DragSpec> {
    for holder in view.holders(target) {
        if let Some(drag) = &holder.gestures.drag {
            // a `Drag` a view built by hand that is no record is never sent (N012)
            return DragSpec::read(ck, drag, holder.gestures.start).ok();
        }
        let own = holder
            .gestures
            .on
            .as_ref()
            .is_some_and(|g| !matches!(g.kind, GestureKind::Send | GestureKind::Set));
        if own {
            return None;
        }
    }
    None
}
