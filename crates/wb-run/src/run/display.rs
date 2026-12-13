//! Display frames (the retired JS run module's `frames.js`): the frames a display run steps its `.frame` Program at,
//! the nominal-grid frames `run_until` logs when it moves such a run itself, and the one N001 note
//! a run of capped frames writes. The real-time driver is `crate::driver`.

use super::{Logged, Run, Via};
use crate::codes::N001;
use crate::log::{Input, InputKind};
use crate::run::rebuild::Note;
use crate::seconds::Seconds;

/// How a run's time passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pacing {
    /// Headless: a `.frame` Program steps at every multiple of 1/60 s (the retired JS run module's `frames: "nominal"`).
    Nominal,
    /// A display: a `.frame` Program steps at the frames logged as inputs, one at T = 0 first (the retired JS run module's
    /// `frames: "display"`); `run_until` logs the nominal grid's frames up to its target.
    Display,
    /// No clock (the retired JS run module's clock source `"none"`): T is no time. Only a `.demand` Program plays (a tick
    /// or frame clock is N016), it steps at inputs, the run keeps no checkpoint after its start (a
    /// rewind replays from the start), and the driver moves nothing.
    None,
}

impl Pacing {
    pub fn as_str(self) -> &'static str {
        match self {
            Pacing::Nominal => "nominal",
            Pacing::Display => "display",
            Pacing::None => "none",
        }
    }

    pub fn parse(s: &str) -> Option<Pacing> {
        Some(match s {
            "nominal" => Pacing::Nominal,
            "display" => Pacing::Display,
            "none" => Pacing::None,
            _ => return None,
        })
    }
}

/// A frame no nearer than this to the last is merged into the next (the retired JS workbench module's `MIN_FRAME`).
pub(crate) fn min_frame() -> Seconds {
    Seconds::new(1, 240).unwrap_or(Seconds::MILLI)
}

/// The frames a display run logs on its own to reach `target` from where it stands, `now`: the points
/// of the nominal grid after `from`, the last logged frame at or before `target` (see `log_frames_to`).
pub(crate) fn grid_frames(now: Seconds, from: Seconds, target: Seconds, catch_up: Seconds) -> Vec<Seconds> {
    if target <= now {
        return Vec::new();
    }
    let nominal = super::nominal_frame();
    let mut from = from;
    let mut k = 1i64;
    let mut out = Vec::new();
    if now > from {
        k = now.minus(from).map_or(0, |d| d.floor_div(nominal)) + 1;
        let cap = from.plus(catch_up);
        let grid = from.plus(nominal.times(k).unwrap_or(Seconds::ZERO));
        if let (Some(cap), Some(grid)) = (cap, grid)
            && grid > cap
            && cap > now
        {
            if cap > target {
                return out;
            }
            out.push(cap);
            from = cap;
            k = 1;
        }
    }
    while let Some(t) = nominal.times(k).and_then(|d| from.plus(d))
        && t <= target
    {
        out.push(t);
        k += 1;
    }
    out
}

/// A run of capped frames: where it began, where it is and the wall time it took.
#[derive(Clone, Debug)]
pub(super) struct Slow {
    from: Seconds,
    to: Seconds,
    wall: f64,
}

/// What the N001 note keeps: the slowdown under way, the note's place in `notes`, how many slowdowns
/// closed and their wall time, and the last frame applied.
#[derive(Clone, Debug, Default)]
pub(super) struct Slowdown {
    slow: Option<Slow>,
    note: Option<(usize, u32, f64)>,
    last_seen: Seconds,
}

fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// The N001 for the slowdown `sp`, open (still behind) or closed, after `count` that closed in `wall`.
fn slow_report(sp: &Slow, open: bool, count: u32, wall: f64) -> Note {
    let (w, work) = (r3(sp.wall), r3(sp.to.as_f64() - sp.from.as_f64()));
    let ratio = r3(work / sp.wall);
    let span = format!(
        "for {w} s of wall time (T advanced {work} s, from {} to {})",
        sp.from.text(),
        sp.to.text()
    );
    let message = if open {
        let times = if count > 0 {
            format!(", {} times so far:", count + 1)
        } else {
            ":".to_string()
        };
        format!(
            "the run is behind wall time{times} it has run at {ratio:.2}x {span}, and has not caught up; no record was dropped"
        )
    } else {
        let times = if count > 0 {
            format!(
                " {} times, {} s of wall time in all; the last time",
                count + 1,
                r3(wall + sp.wall)
            )
        } else {
            ":".to_string()
        };
        format!("the run fell behind wall time{times} it ran at {ratio:.2}x {span}; no record was dropped")
    };
    Note {
        code: N001,
        t: sp.to,
        message,
        param: None,
    }
}

impl Slowdown {
    /// Where the note stands in the run's notes, once a slowdown has written it.
    pub(super) fn note_index(&self) -> Option<usize> {
        self.note.map(|n| n.0)
    }
}

impl<'a> Run<'a> {
    pub fn pacing(&self) -> Pacing {
        self.pacing
    }

    /// The most T a logged frame may cover since the frame before it: the window the queues are sized
    /// for. Real time slows past it instead of dropping.
    pub fn catch_up(&self) -> Seconds {
        self.catch_up
    }

    /// The last logged frame at or before `t`; T = 0 when none is (a display run starts at one).
    pub fn last_frame_at(&self, t: Seconds) -> Seconds {
        let i = self.frames.partition_point(|f| *f <= t);
        if i > 0 { self.frames[i - 1] } else { Seconds::ZERO }
    }

    /// The last logged frame at or before where the run stands.
    pub fn last_frame(&self) -> Seconds {
        self.last_frame_at(self.t)
    }

    /// Whether the Program steps on frames (a `.frame` clock in a display run): what the driver reads.
    pub fn framed(&self) -> bool {
        self.pacing == Pacing::Display && self.cur.clock == super::Clock::Frame
    }

    /// Steps a frame clock at the nominal grid's points instead of at logged display frames. A composed run
    /// with sound is paced by the device's pulls, which log no frame (`[wb.audio]`), so a frame-clocked part
    /// would otherwise wait for frame inputs that never come.
    pub(crate) fn pace_frames_nominal(&mut self) {
        self.pacing = Pacing::Nominal;
    }

    /// A count that grows when `run_until`, `step` or `rewind` moves where the run stands, and never
    /// at an input or a call that leaves the place where it was: what the driver reads to tell its own
    /// moves from a host's.
    pub fn jumps(&self) -> u64 {
        self.jumps
    }

    pub(super) fn moved(&mut self, from: Seconds) {
        if self.t != from {
            self.jumps += 1;
        }
    }

    /// The frames `run_until` logs on a display run it moves itself: the points of the nominal grid from
    /// the last frame at or before `target`, after where the run stands and at or before `target`,
    /// never one at `target` off the grid, so where `run_until` is cut changes nothing. When T has run
    /// past the last frame without frames, the grid resumes at its first point after T, but never past
    /// the cap from the last frame: the first frame is the cap when the grid's is past it.
    pub(super) fn log_frames_to(&mut self, target: Seconds) {
        if self.pacing != Pacing::Display || self.later().is_some() || self.zero {
            // A workbench part's frames are its composed run's, logged once for all of them.
            return;
        }
        let out = grid_frames(self.t, self.last_frame_at(target), target, self.catch_up);
        for t in out {
            self.log_entry(Logged {
                input: Input::frame(t, None),
                via: Via::Own,
            });
        }
    }

    /// A frame applied: the slowdown's note is written or rewritten at a capped one, closed by the
    /// first that is not.
    pub(super) fn apply_frame(&mut self, input: &Input) {
        debug_assert_eq!(input.kind, InputKind::Frame);
        let capped = input.json_value().get("wall").and_then(wb_base::Value::as_f64);
        let sd = &mut self.slowdown;
        match capped {
            None => {
                if let (Some(slow), Some((idx, count, wall))) = (sd.slow.take(), sd.note) {
                    self.notes[idx] = slow_report(&slow, false, count, wall);
                    sd.note = Some((idx, count + 1, wall + slow.wall));
                }
                sd.last_seen = input.t;
            }
            Some(w) => {
                let (idx, count, wall) = sd.note.unwrap_or_else(|| {
                    self.notes.push(Note {
                        code: N001,
                        t: input.t,
                        message: String::new(),
                        param: None,
                    });
                    (self.notes.len() - 1, 0, 0.0)
                });
                let slow = Slow {
                    from: sd.slow.as_ref().map_or(sd.last_seen, |s| s.from),
                    to: input.t,
                    wall: sd.slow.as_ref().map_or(0.0, |s| s.wall) + w,
                };
                self.notes[idx] = slow_report(&slow, true, count, wall);
                sd.note = Some((idx, count, wall));
                sd.slow = Some(slow);
                sd.last_seen = input.t;
            }
        }
    }
}
