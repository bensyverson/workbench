//! A Grip's drag and its life (`[grip.drag]`, `[grip.disabled]`; kit/page/grip-desk.js): it previews
//! at the press and at each move, at most one rebuild a frame, with the literal replaced; the release
//! writes the literals into the text as one edit; a cancel puts the text it began on back through the
//! log; and the drag is dropped, logging nothing, when the record in force changes under it.
//!
//! The run and paths' write-back are the host's (`GripHost`), so this holds no run of its own: a
//! preview is the text with the literal replaced, put in force by a rebuild input (wb-run's
//! `rebuild_now`), and the write-back is bench-eval's `Program::write_back` against the text the
//! drag began on. The records in force are told apart by the text in force, which a rebuild changes.

use crate::grip_math::{Bounds, Drag, GripValue, Kind, grip_value};
use crate::grip_target::GripMove;
use crate::lower::InputRange;
use crate::panel_read::SliderState;
use wb_base::Edit;

/// Why a target cannot be written: the kit's code (`H011`: no literal one call reaches; `H012`: the
/// text changed under the address or the value is not finite) and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
}

/// What a drag needs of the page's Program: its text, paths' write-back, a target's range and a
/// rebuild through the log.
pub trait GripHost {
    /// The entry text in force now, which a rebuild changes.
    fn in_force(&self) -> String;
    /// The edit that writes `value` at `address` into `base`, the text the addresses were built from
    /// (paths' write-back), or why it cannot. `whole`: an integer literal.
    fn write(&mut self, base: &str, address: &str, value: f64, whole: bool) -> Result<Edit, Refusal>;
    /// The target's own range: the checker's type for a field, and for a param the `in:` range of its
    /// `param(…)` call (`bench_eval::Program::param_range`), never read from the text.
    fn bounds(&mut self, base: &str, address: &str) -> Bounds;
    /// Puts `text` in force, through the run's log (a rebuild input), all or none: the message when
    /// the text does not build.
    fn rebuild(&mut self, text: &str) -> Result<(), String>;
    /// The number the Program holds at `address` of `base`: what a field its step left out holds (its default), which
    /// the text has no literal of (`[path.literal]`). `None` where the host cannot say.
    fn held(&mut self, _base: &str, _address: &str) -> Option<f64> {
        None
    }
}

/// `base` with `edits` applied (each is a span of `base`; they do not overlap).
pub fn apply_edits(base: &str, edits: &[Edit]) -> String {
    let mut out = base.to_owned();
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    for e in sorted {
        out.replace_range(e.range.start..e.range.end, &e.text);
    }
    out
}

/// What a flush did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Flushed {
    /// Nothing waited, or the drag is not live, or the hand has not moved the value off where it began.
    Nothing,
    /// One rebuild, with the text it put in force.
    Previewed,
    /// The value did not build or could not be written: skipped, the last value that built stands.
    Skipped(Refusal),
}

/// What a release gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Released {
    /// The hand never moved the value off where it began (or the drag was dropped): nothing is
    /// logged, nothing is written.
    Nothing,
    /// The literals written as one edit, and the text they make, already in force.
    Committed {
        edits: Vec<Edit>,
        text: String,
        values: Vec<f64>,
    },
    /// The final text would not build; the run was put back on the text the drag began on.
    Refused(Refusal),
}

/// A Grip held at a point of its view's frame.
pub struct GripDrag {
    mv: GripMove,
    base: String,
    v0: [f64; 2],
    bounds: [Bounds; 2],
    p0: [f64; 2],
    /// The text in force as this drag last left it.
    mine: String,
    shown: bool,
    moved: bool,
    live: bool,
    pending: Option<GripValue>,
    last: GripValue,
}

fn literal_of(text: &str, edit: &Edit) -> Option<f64> {
    text.get(edit.range.start..edit.range.end)?.trim().parse().ok()
}

/// The literal the text holds at `address`, found by writing a value the place can hold (as a write refuses one it
/// cannot) and reading what the edit would replace.
fn probe_literal(host: &mut dyn GripHost, base: &str, address: &str, bounds: &Bounds) -> Result<f64, Refusal> {
    let at = 0.0_f64
        .max(bounds.min.unwrap_or(f64::NEG_INFINITY))
        .min(bounds.max.unwrap_or(f64::INFINITY));
    let probe = host.write(base, address, at, bounds.whole)?;
    // an insertion writes a field its step left out: the value now is the default the Program holds
    let now = if probe.range.start == probe.range.end {
        host.held(base, address)
    } else {
        literal_of(base, &probe)
    };
    now.ok_or_else(|| Refusal {
        code: "H011",
        message: format!("the literal at {address} is not a number"),
    })
}

/// The literal the text holds at `address`, what a native input bound to it shows (`[gesture.bind]`), whether or not
/// its type has a range (a number target with none takes `min` and `max` from the element, `[gesture.range]`). `None`
/// for a target that cannot be written.
pub fn bound_value(host: &mut dyn GripHost, address: &str) -> Option<f64> {
    let base = host.in_force();
    let bounds = host.bounds(&base, address);
    probe_literal(host, &base, address, &bounds).ok()
}

/// The range a native input bound to `address` takes where its element writes none (`[gesture.range]`): the target's
/// bounds as the Grip host gives them (the type's range, a param's `in:`), and `step` 1 for an `int` target.
pub fn bound_range(host: &mut dyn GripHost, address: &str) -> InputRange {
    let base = host.in_force();
    let bounds = host.bounds(&base, address);
    InputRange {
        min: bounds.min,
        max: bounds.max,
        step: bounds.whole.then_some(1.0),
    }
}

/// What a panel's `bind` slider shows of the target at `address`: the bounds the Grip host gives (the type's range,
/// a param's `in:` range through `Program::param_range`) and the literal the text holds. `None` for a target with no
/// range at both ends or that cannot be written, which the slider then draws over 0 to 1.
pub fn slider_state(host: &mut dyn GripHost, address: &str) -> Option<SliderState> {
    let base = host.in_force();
    let bounds = host.bounds(&base, address);
    let (min, max) = (bounds.min?, bounds.max?);
    let value = probe_literal(host, &base, address, &bounds).ok()?;
    Some(SliderState {
        min,
        max,
        value,
        step: bounds.whole.then_some(1.0),
    })
}

impl GripDrag {
    /// Takes hold of a Grip at `p0`. The target's value is the literal the text holds (a writable
    /// target is one literal at one call); one that cannot be written is disabled, and cannot be taken.
    pub fn press(host: &mut dyn GripHost, mv: &GripMove, p0: [f64; 2]) -> Result<GripDrag, Refusal> {
        let base = host.in_force();
        let mut v0 = [0.0; 2];
        let mut bounds = [Bounds::default(); 2];
        for (i, address) in mv.targets.iter().enumerate() {
            bounds[i] = host.bounds(&base, address);
            v0[i] = probe_literal(host, &base, address, &bounds[i])?;
        }
        let last = match mv.kind {
            Kind::Translate => GripValue::Point(v0),
            _ => GripValue::One(v0[0]),
        };
        let mut drag = GripDrag {
            mv: mv.clone(),
            mine: base.clone(),
            base,
            v0,
            bounds,
            p0,
            shown: false,
            moved: false,
            live: true,
            pending: None,
            last,
        };
        drag.move_to(p0, false);
        Ok(drag)
    }

    /// Why the Grip is drawn disabled, if it is: its targets cannot all be written (`[grip.disabled]`).
    pub fn disabled(host: &mut dyn GripHost, mv: &GripMove) -> Option<Refusal> {
        GripDrag::press(host, mv, [0.0, 0.0]).err()
    }

    /// The hand is at `p`: the value waits for the frame's flush.
    pub fn move_to(&mut self, p: [f64; 2], alt: bool) {
        if !self.live {
            return;
        }
        self.pending = Some(grip_value(&Drag {
            kind: self.mv.kind,
            v0: self.v0,
            p0: self.p0,
            p,
            step: self.mv.step,
            bounds: self.bounds,
            alt,
        }));
    }

    /// Whether the drag still holds: the text in force is the one it left there.
    pub fn holds(&mut self, host: &dyn GripHost) -> bool {
        if self.live && host.in_force() != self.mine {
            self.drop_it();
        }
        self.live
    }

    /// Ends the drag with nothing logged: its addresses, ranges and starting value were another
    /// record's (a new text, another rebuild, a scrub).
    pub fn drop_it(&mut self) {
        self.live = false;
        self.pending = None;
    }

    fn values(v: GripValue) -> Vec<f64> {
        match v {
            GripValue::One(x) => vec![x],
            GripValue::Point([x, y]) => vec![x, y],
        }
    }

    /// The edits that write `value`, or why not.
    fn edits(&self, host: &mut dyn GripHost, value: GripValue) -> Result<Vec<Edit>, Refusal> {
        Self::values(value)
            .into_iter()
            .zip(&self.mv.targets)
            .enumerate()
            .map(|(i, (v, address))| host.write(&self.base, address, v, self.bounds[i].whole))
            .collect()
    }

    /// Previews what the hand left waiting: one rebuild, called once a frame. A hand that has not
    /// moved the value off where the drag began has put in nothing.
    pub fn flush(&mut self, host: &mut dyn GripHost) -> Flushed {
        if !self.holds(host) {
            return Flushed::Nothing;
        }
        let Some(value) = self.pending.take() else {
            return Flushed::Nothing;
        };
        if !self.shown && value == self.last {
            return Flushed::Nothing;
        }
        self.moved = true;
        let text = match self.edits(host, value) {
            Ok(edits) => apply_edits(&self.base, &edits),
            Err(r) => return Flushed::Skipped(r),
        };
        match host.rebuild(&text) {
            Ok(()) => {
                self.last = value;
                self.shown = true;
                self.mine = host.in_force();
                Flushed::Previewed
            }
            Err(message) => Flushed::Skipped(Refusal { code: "H012", message }),
        }
    }

    /// Lets go: the last value is in force at once, and the literals are written as one edit.
    pub fn release(&mut self, host: &mut dyn GripHost) -> Released {
        if !self.holds(host) {
            return Released::Nothing;
        }
        self.flush(host);
        self.live = false;
        if !self.moved {
            return Released::Nothing;
        }
        // the last value that built: when none did, nothing was shown and nothing is written
        if !self.shown {
            return Released::Nothing;
        }
        let edits = match self.edits(host, self.last) {
            Ok(e) => e,
            Err(r) => return self.put_back(host, r),
        };
        let text = apply_edits(&self.base, &edits);
        if host.in_force() != text
            && let Err(message) = host.rebuild(&text)
        {
            return self.put_back(host, Refusal { code: "H012", message });
        }
        Released::Committed {
            edits,
            text,
            values: Self::values(self.last),
        }
    }

    fn put_back(&mut self, host: &mut dyn GripHost, why: Refusal) -> Released {
        let _ = host.rebuild(&self.base);
        Released::Refused(why)
    }

    /// Drops the drag and its preview: when a preview of it was logged, the text it began on is put
    /// in force again through the log, so a replay reaches the same state; nothing is written.
    pub fn cancel(&mut self, host: &mut dyn GripHost) {
        if !self.holds(host) {
            return;
        }
        self.drop_it();
        if self.shown {
            let _ = host.rebuild(&self.base);
        }
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    /// The text the drag began on.
    pub fn base(&self) -> &str {
        &self.base
    }
}
