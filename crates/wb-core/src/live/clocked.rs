//! The live run across settles and display frames (leaf uE2G9V). A settled text the run can take in place is an edit of
//! the run (`Run::rebuild_now`, all or none), so its state, its timeline and its Controls carry across; one it cannot is
//! refused here, and the session judges it whole as a new run (`crate::session_run`). The page's display frames drive a
//! clocked run through `wb_run::Driver`; a demand run takes none.

use super::{Derived, Inner, Live, Reply, derive};
use crate::chrome::status_run::RunStatus;
use crate::slider_row::sliders_alike;
use bench_check::check;
use wb_abi::Patch;
use wb_run::{Clock, EngineUse, Input, InputKind, Later, Note, Pacing, Phase, RunError, Seconds, StepHash};

/// Where a run in time stands on its timeline, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub t: f64,
    /// The scrubber's top: the later history's end while there is one, else T.
    pub top: f64,
    pub paused: bool,
}

impl Live {
    /// The run's timeline; `None` for a run with none: the demand clock, or clock none (the retired JS run module's `Pacing::None`).
    pub fn timeline(&self) -> Option<Timeline> {
        let i = &*self.inner;
        i.has_timeline().then(|| Timeline {
            t: i.seeking.unwrap_or(i.run.t()).as_f64(),
            top: i.run.later().unwrap_or(i.run.t()).as_f64(),
            paused: i.driver.paused(),
        })
    }

    /// What the run's half of the status line says: T in seconds for a run in time, else how many inputs the state comes
    /// after (T moves a millisecond per input there).
    pub fn status(&self) -> RunStatus {
        let paused = self.inner.driver.paused();
        if self.inner.run.audio_format().is_some() {
            return RunStatus::Audio {
                ms: (self.inner.seeking.unwrap_or(self.inner.run.t()).as_f64() * 1000.0).round() as i64,
                paused,
                underruns: self.inner.audio_underruns,
            };
        }
        match self.timeline() {
            Some(tl) => RunStatus::Seconds {
                ms: (tl.t * 1000.0).round() as i64,
                paused,
            },
            None => RunStatus::Inputs {
                count: wb_run::committed_through(&self.inner.run.log_from(0), self.inner.run.t()) as i64,
                paused,
            },
        }
    }

    /// The engine the hooks play on: the one asked for, the one that ran, and why they differ.
    pub fn engine(&self) -> &EngineUse {
        self.inner.run.engine()
    }

    /// The state's hash at each step so far (the run's record).
    pub fn hashes(&self) -> &[StepHash] {
        self.inner.run.hashes()
    }

    /// The run's T, exactly.
    pub fn t_exact(&self) -> Seconds {
        self.inner.run.t()
    }

    /// Tells the run what the host's wall clock reads now (`wb_run::Run::observe_wall`); true when it logged it.
    pub fn observe_wall(&mut self, reading: wb_run::WallReading, behind_ms: i64) -> Result<bool, wb_run::RunError> {
        self.inner.run.observe_wall_behind(reading, behind_ms)
    }

    /// The T a seek shows: the target of a seek still owed, else where it stands.
    pub fn t_shown(&self) -> Seconds {
        self.inner.seeking.unwrap_or(self.inner.run.t())
    }

    /// Whether a later history is held: the run was moved back and has not been edited, or played to its end, since.
    pub fn holds_later(&self) -> bool {
        self.inner.run.later().is_some()
    }

    /// The stamps of the rebuilds logged from log index `at` on.
    pub fn rebuild_stamps_from(&self, at: usize) -> Vec<Seconds> {
        self.inner
            .run
            .log_from(at)
            .iter()
            .filter(|l| l.kind == InputKind::Rebuild)
            .map(|l| l.t)
            .collect()
    }

    /// Moves the run to T = `to` (not past the later history's end) and draws the moment: back with the later history
    /// kept, or forward through it. A drag in flight, and the previews no write has taken, are taken out first, through
    /// the log, at the moment they leave. A run with no timeline stays. Both ways the replay it makes is owed and run
    /// a slice at a time (`seek_slice`, a display frame, or this call until the run stands at `to`).
    pub fn seek(&mut self, to: Seconds) -> Vec<Patch> {
        let mut out = self.seek_to(to);
        while self.seeking() {
            out.extend(self.advance_seek(None));
        }
        out
    }

    /// Begins a move to T = `to`: either way the replay it costs is only owed (`seeking`) and `seek_slice` makes it a
    /// piece at a time, so no single call replays a long stretch. A move back restores the nearest checkpoint at or
    /// before the target now, and replays from it to the target as a move forward replays through the later history;
    /// a move forward replays from where the run stands. The timeline and the status line say the target from now on,
    /// and the moment is drawn once the run stands there. A new target replaces one still owed.
    pub fn seek_to(&mut self, to: Seconds) -> Vec<Patch> {
        let i = &mut *self.inner;
        if !i.has_timeline() {
            return Vec::new();
        }
        i.cancel_drag();
        i.drop_previews();
        // the rewind takes inputs off the log
        i.log_holds.stale();
        i.seeking = None;
        let to = to.min(i.run.later().unwrap_or(i.run.t()));
        if to > i.run.t() {
            i.seeking = Some(to);
            return Vec::new();
        }
        if to == i.run.t() {
            // A move to where the run already stands is no move: a rewind restores a checkpoint and replays to the
            // target, which logs the nominal frames between the last logged one and T (frames the run stands past
            // without having logged, as an input's instant may put it) and rewrites the record from the checkpoint.
            // A rewind is free, so nothing happens here at all (leaf DjvI1J).
            return Vec::new();
        }
        // The checkpoints are thinned to a byte budget (wb-run's `CHECKPOINT_BUDGET`), so the stretch
        // a rewind replays can run long -- a 16 MB state replays over a minute -- and the page kills a
        // run worker that goes silent for ten seconds: no one call may replay it all. The nearest
        // checkpoint at or before the target is restored now, and the replay from it to the target is
        // owed, as a move forward's is.
        let from = i
            .run
            .checkpoints()
            .iter()
            .rev()
            .find_map(|at| match at {
                Some(t) if *t <= to => Some(*t),
                None => Some(Seconds::ZERO),
                _ => None,
            })
            .unwrap_or(Seconds::ZERO);
        // a trap on the restore is the run's stop, which `stopped` reads, as one on the replay is
        let _ = i.run.rewind(from, Later::Keep);
        // a scrub plays nothing (`[audio.transport]`)
        i.run.take_audio();
        i.seeking = Some(to);
        Vec::new()
    }

    /// Whether a seek has replay still owed.
    pub fn seeking(&self) -> bool {
        self.inner.seeking.is_some()
    }

    /// Replays at most `span` of T toward the target of a seek; the patches that draw the moment, once the run
    /// stands there (a run that stops on the way stands where it stopped).
    pub fn seek_slice(&mut self, span: Seconds) -> Vec<Patch> {
        self.advance_seek(Some(span))
    }

    fn advance_seek(&mut self, span: Option<Seconds>) -> Vec<Patch> {
        let i = &mut *self.inner;
        let Some(to) = i.seeking else { return Vec::new() };
        let next = span.and_then(|s| i.run.t().plus(s)).map_or(to, |t| t.min(to));
        let had_later = i.run.later().is_some();
        let ran = i.run.run_until(next);
        i.release_at_head(had_later);
        i.run.take_audio();
        if ran.is_err() || i.run.t() >= to {
            i.seeking = None;
            let keep = i.chosen;
            return i.render_all(keep);
        }
        Vec::new()
    }

    /// Takes `text` in place: the run rebuilds on it, keeping its state, and the shown view is drawn again (its patches).
    /// Refused, with nothing moved, when the text offers other views, another Program or other Controls than the run
    /// plays, or when the run's rebuild refuses it (the message says why): the session then judges it as a new run.
    pub fn retext(&mut self, text: &str) -> Result<Vec<Patch>, String> {
        self.inner.retext(text)
    }

    /// One display frame at `wall` seconds since the last: a drag's or a Control's preview is flushed, and a clocked run
    /// that plays advances by it. The view is drawn again when the run moved.
    pub fn frame(&mut self, wall: f64) -> Reply {
        self.inner.frame(wall)
    }

    /// Whether the page should send display frames: a clocked run that plays, a drag, a preview or a device gesture in
    /// flight. A demand run at rest wants none.
    pub fn wants_frames(&self) -> bool {
        let i = &*self.inner;
        i.desk.is_dragging()
            || i.drags.is_held()
            || i.previewing
            || i.player.gestures_open()
            || (i.clocked() && i.plays())
    }

    /// The run's T, in seconds.
    pub fn t(&self) -> f64 {
        self.inner.run.t().as_f64()
    }

    pub fn paused(&self) -> bool {
        self.inner.driver.paused()
    }

    pub fn pause(&mut self) {
        self.inner.driver.pause();
    }

    /// Resumes from the run's T.
    pub fn resume(&mut self) {
        let i = &mut *self.inner;
        i.driver.resume(&i.run);
    }

    /// Runs the next instant, paused or not, and draws the view again.
    pub fn step(&mut self) -> Vec<Patch> {
        let i = &mut *self.inner;
        // a step on a stopped run makes nothing: what it would say is the run's stop, which `stopped` reads
        let had_later = i.run.later().is_some();
        let _ = i.driver.step(&mut i.run);
        i.release_at_head(had_later);
        let keep = i.chosen;
        i.render_all(keep)
    }

    /// What the run noted and went on from (a rebuild that failed, an input it dropped).
    pub fn notes(&self) -> &[Note] {
        self.inner.run.notes()
    }

    /// Why the run stopped, if it did.
    pub fn stopped(&self) -> Option<&RunError> {
        self.inner.run.stopped()
    }

    /// The shown view drawn again on the state in force.
    pub fn redraw(&mut self) -> Vec<Patch> {
        let keep = self.inner.chosen;
        self.inner.render_all(keep)
    }

    /// The text the run opened on (a rebuild's is in its log).
    pub fn opened_text(&self) -> &str {
        &self.inner.owned.text
    }

    /// How many inputs the run's log holds.
    pub fn log_len(&self) -> usize {
        self.inner.run.log_len()
    }

    /// The run's logged inputs from index `at` on.
    pub fn log_from(&self, at: usize) -> Vec<Input> {
        self.inner.run.log_from(at)
    }

    /// Logs `inputs` again, in order, and runs to the last one's stamp: one slice of a recovery's replay. An input the run
    /// refuses ends the replay there (the message).
    pub fn replay(&mut self, inputs: &[Input]) -> Result<(), String> {
        let run = &mut self.inner.run;
        let said = |e: RunError| format!("{} {}", e.code, e.message);
        for input in inputs {
            run.input(input.clone()).map_err(said)?;
        }
        if let Some(last) = inputs.last() {
            // a trap is the run's stop, which `stopped` reads, as it was when the inputs were first played
            let _ = run.run_until(last.t);
            // a recovery's replay made sound that was heard before the loss
            run.take_audio();
        }
        let i = &mut *self.inner;
        i.driver.resume(&i.run);
        Ok(())
    }
}

impl Inner<'_> {
    fn has_timeline(&self) -> bool {
        self.clocked() && self.run.pacing() != Pacing::None
    }

    fn clocked(&self) -> bool {
        matches!(self.run.clock(), Clock::Tick(_) | Clock::Frame | Clock::Audio { .. })
    }

    fn plays(&self) -> bool {
        !self.driver.paused() && self.run.stopped().is_none()
    }

    fn retext(&mut self, text: &str) -> Result<Vec<Patch>, String> {
        if text == self.in_force() {
            return Ok(Vec::new());
        }
        let ck = check(&self.owned.name, text, &self.owned.provider);
        if !ck.ok() {
            return Err("the text does not check".into());
        }
        let Derived {
            part,
            programs,
            views,
            page,
            controls,
            sliders,
            findings,
            slot_refused,
        } = derive(&ck, self.owned.program.as_deref())
            .ok_or("the text holds no Program whose language declares views")?;
        if part != self.part {
            return Err(format!("the Program with views is now `{part}`, not `{}`", self.part));
        }
        if views != self.views {
            return Err("its views are not the ones the run offers".into());
        }
        if page != self.page {
            return Err("its page is not the one the run lays out".into());
        }
        if controls != self.controls {
            return Err("its Controls are not the ones the run plays".into());
        }
        // a slider's range follows the edit; what its row says is drawn once
        if !sliders_alike(&sliders, &self.sliders) {
            return Err("its sliders are not the ones the run draws".into());
        }
        // the run's own refusal comes before anything moves: a refused edit leaves a drag and its previews alone
        self.run
            .prepare_rebuild(text)
            .map_err(|e| format!("{} {}", e.code, e.message))?;
        // what a drag or a Control previews is described against the text it began on, which this replaces
        self.cancel_drag();
        self.drop_previews();
        // an edit that changes the text from a scrubbed moment is a branch; one that lands the text in force is not
        if text != self.in_force() {
            self.branch();
        }
        // a text the run already holds, a gesture's commit landing, logs a rebuild that is no new input
        let landing = self.run.edited() == Some(text);
        self.run
            .rebuild_now(text)
            .map_err(|e| format!("{} {}", e.code, e.message))?;
        if landing {
            self.run.set_last_rebuild_phase(Phase::Preview);
        }
        self.programs = programs;
        self.sliders = sliders;
        self.findings = findings;
        self.slot_refused = slot_refused;
        self.late.clear();
        self.panel_found.clear();
        self.late_told = true;
        // A canvas holds the last picture drawn on it, and a surface the edit refuses (or whose program changes) must
        // not leave it showing: a view with canvases is started afresh in its box, so its canvases are new and stay
        // blank until the page sizes them (gpupage62's invariant, `a_shader_refused_after_an_edit_draws_nothing_on_the_new_view`).
        let keep = self.chosen;
        let mut out = Vec::new();
        for i in 0..self.views.len() {
            self.select(i);
            let host = self.host_node;
            if host != 0 && !self.view.canvases().is_empty() {
                self.enter(host);
                out.push(Patch::Clear { id: host });
            }
        }
        self.select(keep);
        out.extend(self.render_all(keep));
        Ok(out)
    }

    fn frame(&mut self, wall: f64) -> Reply {
        let mut reply = self.tick();
        if self.run.audio_format().is_some() {
            // the device paces an audio run: a display frame only draws where it has got to
            let t = self.run.t();
            if t != self.audio_drawn {
                self.audio_drawn = t;
                let keep = self.chosen;
                reply.patches.extend(self.render_all(keep));
            }
            return reply;
        }
        if self.clocked() && self.plays() && wall > 0.0 {
            let (t, had_later) = (self.run.t(), self.run.later().is_some());
            // an error is the run's stop (a trap in a step), which `stopped` reads and the next frame does not retry
            let _ = self.driver.frame(&mut self.run, wall);
            self.release_at_head(had_later);
            if self.run.t() != t || self.run.stopped().is_some() {
                let keep = self.chosen;
                reply.patches.extend(self.render_all(keep));
            }
        }
        reply
    }
}
