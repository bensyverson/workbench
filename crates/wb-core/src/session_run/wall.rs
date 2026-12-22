//! The wall clock the run worker tells a run (bench/HOST.md `[host.date]`). Where the clock comes from depends on the place:
//! the page reads the browser's clock and zone and says so before each frame and event; headless simulates one that starts
//! at 2026-01-01T12:00:00Z (or `--now`) and moves with T; a session told neither runs on the fixed date. The run decides
//! what its log keeps of it (`wb_run::Run::observe_wall`).

use super::SessionRun;
use wb_host::{Capability, WallInstant};
use wb_run::{Seconds, WallReading};

/// A gap between two readings longer than this is not the run's own slowness: the machine slept, the page was hidden or
/// the run was paused or idle.
const LONGEST_SLOW_GAP_MS: i64 = 1000;

/// How far the run's T has fallen behind the host's clock by running slower than it, since the clock was last logged: the
/// sum, over each short gap between frames in which T advanced, of the gap less the advance. A gap that is long, or in
/// which the clock went back, is a jump and is not counted, so it shows as drift. Only the frames of a clocked run that
/// plays are measured: in any other T moves with the inputs, not the clock, so what it lags by is not slowness.
#[derive(Debug, Default)]
pub(super) struct Behind {
    /// The reading and T the next gap is measured from.
    from: Option<(i64, Seconds)>,
    ms: i64,
}

impl Behind {
    fn measure(&mut self, epoch_ms: i64, t: Seconds) -> i64 {
        let Some((from_ms, from_t)) = self.from else {
            self.from = Some((epoch_ms, t));
            return self.ms;
        };
        let gap = epoch_ms - from_ms;
        let advanced = t.floor_div(Seconds::MILLI) - from_t.floor_div(Seconds::MILLI);
        let short = (0..=LONGEST_SLOW_GAP_MS).contains(&gap);
        if advanced < 0 {
            // moved back: the clock is judged afresh
            self.ms = 0;
        } else if short && advanced == 0 {
            // a frame that moved no T (the next tick is not due): the gap is measured to the next advance
            return self.ms;
        } else if short {
            self.ms = (self.ms + gap - advanced).max(0);
        }
        self.from = Some((epoch_ms, t));
        self.ms
    }
}

/// Where a session's wall clock comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallSource {
    /// None told: a run reads the fixed date.
    #[default]
    Unset,
    /// Headless: the clock reads `epoch_at_zero_ms` plus T, in a zone.
    Simulated { epoch_at_zero_ms: i64, offset_minutes: i32 },
    /// The browser's clock and zone as the page last said.
    Browser { epoch_ms: i64, offset_minutes: i32 },
}

impl WallSource {
    /// What the clock reads when the run stands at `t`.
    pub(super) fn reading(self, t: Seconds) -> Option<WallReading> {
        match self {
            WallSource::Unset => None,
            WallSource::Simulated {
                epoch_at_zero_ms,
                offset_minutes,
            } => Some(WallReading {
                epoch_ms: epoch_at_zero_ms + t.floor_div(Seconds::MILLI),
                offset_minutes,
            }),
            WallSource::Browser {
                epoch_ms,
                offset_minutes,
            } => Some(WallReading {
                epoch_ms,
                offset_minutes,
            }),
        }
    }
}

impl SessionRun {
    /// Where the clock comes from: headless `wb run` gives `Simulated`, from `wb_host::Settings` (`--now`).
    pub fn with_wall(mut self, source: WallSource) -> SessionRun {
        self.wall = source;
        self
    }

    /// The page's clock and zone (`live_wall`), read by the host before it sends a frame or an event: milliseconds since
    /// 1970-01-01T00:00Z and the zone's offset from UTC, east positive. A place that denies the clock keeps the fixed date.
    pub fn set_wall_browser(&mut self, epoch_ms: f64, offset_minutes: i32) {
        if epoch_ms.is_finite() {
            self.wall = WallSource::Browser {
                epoch_ms: epoch_ms as i64,
                offset_minutes,
            };
        }
    }

    /// `now at=`: from now on the simulated clock reads `at` where the run stands, and moves with T from there. The clock
    /// of a place that is not simulated, or that denies it, stays as it is. The run logs the move at once.
    pub fn set_now(&mut self, at: WallInstant) -> bool {
        let t = self.run_t();
        let WallSource::Simulated { .. } = self.wall else {
            return false;
        };
        self.wall = WallSource::Simulated {
            epoch_at_zero_ms: at.epoch_ms - t.floor_div(Seconds::MILLI),
            offset_minutes: at.offset_minutes,
        };
        self.sync_wall();
        !self.host.denies(Capability::Date)
    }

    /// The T the run stands at: 0 when there is none.
    pub(super) fn run_t(&self) -> Seconds {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.t_exact(),
            (None, Some(b)) => b.t_exact(),
            (None, None) => Seconds::ZERO,
        }
    }

    /// What the clock reads at T = 0, for a workbench's first instant (it is made as the run opens, before any frame).
    pub(super) fn wall_at_start(&self) -> Option<WallReading> {
        if self.host.denies(Capability::Date) {
            return None;
        }
        self.wall.reading(Seconds::ZERO)
    }

    /// What a frame or an audio pull tells the run: nothing while the run is paused, since T stands still and the browser's
    /// clock does not, so every second of the pause would log a drift. An event still tells it (a step it takes reads the
    /// clock), and so does the first frame after a resume.
    pub(super) fn sync_wall_for_frame(&mut self) {
        let paused = self.live.as_ref().is_some_and(|l| l.paused()) || self.bench.as_ref().is_some_and(|b| b.paused());
        if !paused {
            let paced = self.live.as_ref().is_some_and(|l| l.timeline().is_some())
                || self.bench.as_ref().is_some_and(|b| b.paces());
            self.tell_wall(paced);
        }
    }

    /// Tells the run what the clock reads now (before an event, and a new run's first instant).
    pub(super) fn sync_wall(&mut self) {
        self.tell_wall(false);
    }

    /// `paced`: the reading comes with a frame of a run whose T follows the clock, so it measures the run's slowness.
    fn tell_wall(&mut self, paced: bool) {
        // a recovery replays a log that holds the clock it read: nothing is added to it until the replay is over
        if self.host.denies(Capability::Date) || self.replaying() {
            return;
        }
        let t = self.run_t();
        let Some(reading) = self.wall.reading(t) else {
            return;
        };
        let behind = if paced {
            self.behind.measure(reading.epoch_ms, t)
        } else {
            self.behind.ms
        };
        // a refusal (an input stamp the run took already) leaves the run on the clock the log implies: the next reading logs it
        let logged = match (self.live.as_mut(), self.bench.as_mut()) {
            (Some(l), _) => l.observe_wall(reading, behind),
            (None, Some(b)) => b.observe_wall(reading, behind),
            (None, None) => Ok(false),
        };
        if matches!(logged, Ok(true)) {
            self.behind.ms = 0;
        }
    }
}
