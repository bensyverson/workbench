//! One view's record drag, one at a time (`[drag.record]`, `[gesture.release]`; the retired JS view module's drag.js's
//! `createDragger`): the page hands it the pointer and it says what to send. A drag begins after
//! `DRAG_SLOP` px and no click follows it. With a phase field it previews at each change of the record,
//! at most once a frame (`flush`), says `outside` once on leaving every target, commits at the release
//! and cancels after a preview that will have no commit; with none it sends one record, at the release.
//! A drag that needs a target and has seen none sends nothing, however it ends.
//!
//! No run and no DOM: what is to be sent comes back as [`Sent`] for the caller to play through
//! [`crate::play::Player`], which judges it (N012) as it does every record.

use crate::controls::Record;
use crate::drag::{DRAG_SLOP, DragPhase, DragSpec, framed_point, target_under};
use crate::events::PointerEvent;
use crate::node::Extent;
use crate::play::Phase;
use crate::view::View;
use bench_check::Checked;
use wb_abi::Event;

/// The pointer at one event.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointer {
    /// In CSS pixels from the top left of the marked box.
    pub px: [f64; 2],
    /// In the view's frame, not held inside it; `None` for a view with no frame to point in.
    pub frame: Option<[f64; 2]>,
    /// The node ids painted under it, top first.
    pub under: Vec<u32>,
}

impl Pointer {
    /// A pointer event as the page forwarded it: its box point, its place in `extent` (the one the view was
    /// pressed in, `ExtentHold`) and the ids under it, which the event lists.
    pub fn of(ev: &Event, extent: Option<&Extent>) -> Option<Pointer> {
        let p = PointerEvent::from_abi(ev)?;
        Some(Pointer {
            px: p.at,
            frame: extent.and_then(|e| p.frame_point(e)),
            under: ev.under.clone(),
        })
    }
}

/// A record to play for a Control.
#[derive(Clone, Debug, PartialEq)]
pub struct Sent {
    pub control: String,
    pub record: Record,
    pub phase: Phase,
}

/// What a drag looks at: the checked program (to read the targets), the tree the page holds and the
/// extent the view is shown in.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub ck: &'a Checked,
    pub view: &'a View,
    pub extent: Option<&'a Extent>,
}

struct Held {
    spec: DragSpec,
    press: [f64; 2],
    /// The pointer in the frame at the press, for a drag with a point.
    from: Option<[f64; 2]>,
    began: bool,
    to: Pointer,
    /// A preview is due at the next frame.
    due: bool,
    /// The last record previewed, and whether `outside` was the last thing said.
    last: Option<Record>,
    outside: bool,
}

/// One view's drags.
#[derive(Default)]
pub struct Dragger {
    held: Option<Held>,
    /// Whether the click that follows is the drag's, and so no click.
    swallow: bool,
}

impl Dragger {
    pub fn new() -> Dragger {
        Dragger::default()
    }

    /// The pointer went down on a handle. False while another drag is held.
    pub fn press(&mut self, spec: DragSpec, at: Pointer) -> bool {
        if self.held.is_some() {
            return false;
        }
        self.swallow = false;
        let from = if spec.schema.point().is_some() { at.frame } else { None };
        self.held = Some(Held {
            spec,
            press: at.px,
            from,
            began: false,
            to: at,
            due: false,
            last: None,
            outside: false,
        });
        true
    }

    /// The pointer moved. True on the move that begins the drag.
    pub fn moved(&mut self, at: Pointer) -> bool {
        let Some(d) = &mut self.held else { return false };
        let began = !d.began && (at.px[0] - d.press[0]).hypot(at.px[1] - d.press[1]) >= DRAG_SLOP;
        d.to = at;
        if began {
            d.began = true;
            self.swallow = true;
        }
        if d.began && d.spec.schema.phase().is_some() {
            d.due = true;
        }
        began
    }

    /// The record for the pointer where it is, or `None` when the drag sends nothing there.
    fn record_now(d: &Held, scene: &Scene, phase: DragPhase) -> Option<Record> {
        let over = target_under(scene.ck, scene.view, &d.to.under, &d.spec);
        if over.is_none() && d.spec.needs_target() {
            return None;
        }
        let point = if d.spec.schema.point().is_some() {
            Some(framed_point(
                d.spec.start,
                d.from?,
                d.to.frame?,
                scene.extent.filter(|e| e.is_box())?,
            ))
        } else {
            None
        };
        Some(d.spec.record(over.as_ref().map(|t| &t.over), point, phase))
    }

    fn sent(d: &Held, record: Record, phase: DragPhase) -> Sent {
        Sent {
            control: d.spec.control.clone(),
            record,
            phase: phase.play(),
        }
    }

    /// Called once a frame: a preview if the record changed, or one `outside` as the pointer leaves
    /// every target.
    pub fn flush(&mut self, scene: &Scene) -> Vec<Sent> {
        let Some(d) = &mut self.held else { return Vec::new() };
        if !d.due {
            return Vec::new();
        }
        d.due = false;
        let Some(record) = Self::record_now(d, scene, DragPhase::Preview) else {
            let Some(last) = d.last.clone().filter(|_| !d.outside) else {
                return Vec::new();
            };
            d.outside = true;
            let said = d.spec.rephased(&last, DragPhase::Outside);
            return vec![Self::sent(d, said, DragPhase::Outside)];
        };
        if !d.outside && d.last.as_ref() == Some(&record) {
            return Vec::new();
        }
        d.last = Some(record.clone());
        d.outside = false;
        vec![Self::sent(d, record, DragPhase::Preview)]
    }

    /// The pointer was let go: the commit, or, over no target for a drag that needs one, the cancel
    /// of what was previewed. A press that never became a drag sends nothing.
    pub fn release(&mut self, scene: &Scene, at: Pointer) -> Vec<Sent> {
        let Some(mut d) = self.held.take() else {
            return Vec::new();
        };
        if !d.began {
            return Vec::new();
        }
        d.to = at;
        if let Some(record) = Self::record_now(&d, scene, DragPhase::Commit) {
            return vec![Self::sent(&d, record, DragPhase::Commit)];
        }
        Self::cancelled(&d)
    }

    /// A release off the page, Escape, a lost pointer, a scrub, a new text or any other rebuild of
    /// the run under the drag: a cancel follows every preview, once. No click follows a cancel, so the
    /// next click is nobody's to swallow.
    pub fn cancel(&mut self) -> Vec<Sent> {
        self.swallow = false;
        match self.held.take() {
            Some(d) => Self::cancelled(&d),
            None => Vec::new(),
        }
    }

    fn cancelled(d: &Held) -> Vec<Sent> {
        match &d.last {
            Some(last) => vec![Self::sent(
                d,
                d.spec.rephased(last, DragPhase::Cancel),
                DragPhase::Cancel,
            )],
            None => Vec::new(),
        }
    }

    /// Whether a press or a drag is held.
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Whether a click is the end of a drag that began, and so no click. A key's click (no pointer:
    /// `detail` 0) never is.
    pub fn swallows(&self, detail: u32) -> bool {
        self.swallow && detail != 0
    }

    /// A new press anywhere in the view: the last drag's click has come or never will.
    pub fn reset(&mut self) {
        if self.held.is_none() {
            self.swallow = false;
        }
    }
}
