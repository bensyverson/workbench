//! A composed run on display frames: the frames a `Pacing::Display` run logs on its own, and the
//! seam the `Driver` moves it through (the same one a single Program's run has).

use super::WorkbenchRun;
use crate::driver::Driven;
use crate::log::Input;
use crate::run::{AudioBlock, AudioFormat, Pacing, RunError};
use crate::seconds::Seconds;

impl<'a> WorkbenchRun<'a> {
    pub fn pacing(&self) -> Pacing {
        self.pacing
    }

    /// The most T a logged frame may cover since the frame before it (see `Run::catch_up`).
    pub fn catch_up(&self) -> Seconds {
        self.catch_up
    }

    /// The last logged frame at or before `t`; T = 0 when none is.
    pub fn last_frame_at(&self, t: Seconds) -> Seconds {
        let i = self.frames.partition_point(|f| *f <= t);
        if i > 0 { self.frames[i - 1] } else { Seconds::ZERO }
    }

    /// The last logged frame at or before where the run stands.
    pub fn last_frame(&self) -> Seconds {
        self.last_frame_at(self.t)
    }

    /// Whether some part steps on frames (a `.frame` clock in a display run): what the driver reads.
    pub fn framed(&self) -> bool {
        self.parts.iter().any(crate::run::Run::framed)
    }

    /// A count that grows when `run_until`, `step` or `rewind` moves where the run stands, and never
    /// at an input: what the driver reads to tell its own moves from a host's.
    pub fn jumps(&self) -> u64 {
        self.jumps
    }

    /// Whether a rebuild is logged and not yet in force.
    pub fn rebuild_waits(&self) -> bool {
        !self.switches.is_empty() || self.parts.iter().any(crate::run::Run::rebuild_waits)
    }

    /// The part whose sound plays: the first, in `.part` order, with an audio output (`[wb.audio]`). One is heard; a
    /// mix of several is a package of its own, since a wire does not compute.
    fn audio_part(&self) -> Option<usize> {
        self.parts.iter().position(|p| p.audio_format().is_some())
    }

    /// The heard part's name, `None` when no part has an audio output.
    pub fn audio_part_name(&self) -> Option<&str> {
        self.audio_part().map(|i| self.names[i].as_str())
    }

    /// The next instant of the heard part's block grid, not yet made: where an input meant for the next block is stamped
    /// (`[audio.inputs]`), however short a block is.
    pub fn audio_grid_at(&self) -> Option<Seconds> {
        self.audio_part().and_then(|i| self.parts[i].grid_at())
    }

    /// What the sound plays, `None` when no part has an audio output.
    pub fn audio_format(&self) -> Option<AudioFormat> {
        self.audio_part().and_then(|i| self.parts[i].audio_format())
    }

    /// The blocks the heard part made since the last call, oldest first. The blocks of a part nobody plays are taken and
    /// dropped, so they do not pile up. Empty when the run does not collect.
    pub fn take_audio(&mut self) -> Vec<AudioBlock> {
        let heard = self.audio_part();
        let mut out = Vec::new();
        for (i, p) in self.parts.iter_mut().enumerate() {
            let made = p.take_audio();
            if Some(i) == heard {
                out = made;
            }
        }
        out
    }

    /// The frames `run_until` logs on a display run it moves itself, the points of the nominal grid
    /// a single Program's run logs (`Run::run_until`), logged here once for every part.
    pub(super) fn log_frames_to(&mut self, target: Seconds) {
        if self.pacing != Pacing::Display || self.later().is_some() {
            return;
        }
        let out = crate::run::grid_frames(self.t, self.last_frame_at(target), target, self.catch_up);
        for t in out {
            let frame = Input::frame(t, None);
            self.log_push(frame.clone());
            self.forward(&frame);
        }
    }
}

impl Driven for WorkbenchRun<'_> {
    fn t(&self) -> Seconds {
        self.t
    }
    fn jumps(&self) -> u64 {
        WorkbenchRun::jumps(self)
    }
    fn pacing(&self) -> Pacing {
        self.pacing
    }
    fn catch_up(&self) -> Seconds {
        self.catch_up
    }
    fn last_frame(&self) -> Seconds {
        WorkbenchRun::last_frame(self)
    }
    fn later(&self) -> Option<Seconds> {
        WorkbenchRun::later(self)
    }
    fn next_instant(&self) -> Option<Seconds> {
        WorkbenchRun::next_instant(self)
    }
    fn framed(&self) -> bool {
        WorkbenchRun::framed(self)
    }
    fn halted(&self) -> bool {
        self.parts.iter().filter(|p| p.framed()).all(|p| p.stopped().is_some())
    }
    fn rebuild_waits(&self) -> bool {
        WorkbenchRun::rebuild_waits(self)
    }
    fn input(&mut self, input: Input) -> Result<(), RunError> {
        WorkbenchRun::input(self, input)
    }
    fn run_until(&mut self, t: Seconds) -> Result<(), RunError> {
        WorkbenchRun::run_until(self, t);
        Ok(())
    }
    fn step(&mut self) -> Result<Option<Seconds>, RunError> {
        Ok(WorkbenchRun::step(self))
    }
    fn audio_format(&self) -> Option<AudioFormat> {
        WorkbenchRun::audio_format(self)
    }
    fn take_audio(&mut self) -> Vec<AudioBlock> {
        WorkbenchRun::take_audio(self)
    }
    fn put_back_audio(&mut self, blocks: Vec<AudioBlock>) {
        if let Some(i) = self.audio_part() {
            self.parts[i].put_back_audio(blocks);
        }
    }
}
