//! Run control (the retired JS run module's `driver.js`). The driver advances a display run's time by each display
//! frame's wall time, capped: no logged frame covers more than the run's `catch_up` since the frame
//! before it, so a machine that cannot keep up runs in slow motion and drops nothing. Each frame it
//! runs is logged (a capped one with its wall time), so a replay steps the frame Programs at the
//! same T. It has no clock: the host passes each frame's wall seconds (`requestAnimationFrame`'s delta)
//! and the driver does the arithmetic. Headless runs need no driver; `Run::run_until` runs as fast as
//! it can.

use crate::codes::N011;
use crate::log::Input;
use crate::run::{AudioBlock, AudioFormat, Pacing, Run, RunError};
use crate::seconds::Seconds;

/// The pace of a headless frame clock, and of one `step` on a display run.
fn nominal() -> Seconds {
    Seconds::new(1, 60).unwrap_or(Seconds::MILLI)
}

/// The nearest millisecond to `t` seconds.
fn round_ms(t: f64) -> Seconds {
    Seconds::new((t * 1000.0).round() as i64, 1000).unwrap_or(Seconds::ZERO)
}

/// What the driver moves: a `Run`, or a `WorkbenchRun` over a composition.
pub trait Driven {
    fn t(&self) -> Seconds;
    fn jumps(&self) -> u64;
    fn pacing(&self) -> Pacing;
    fn catch_up(&self) -> Seconds;
    fn last_frame(&self) -> Seconds;
    fn later(&self) -> Option<Seconds>;
    fn next_instant(&self) -> Option<Seconds>;
    /// Whether something in the run steps on display frames.
    fn framed(&self) -> bool;
    /// Whether nothing that steps on frames can: every one of them trapped.
    fn halted(&self) -> bool;
    fn rebuild_waits(&self) -> bool;
    fn input(&mut self, input: Input) -> Result<(), RunError>;
    fn run_until(&mut self, t: Seconds) -> Result<(), RunError>;
    fn step(&mut self) -> Result<Option<Seconds>, RunError>;
    /// What the sound plays (`[audio.output]`): `None` for a run with no audio output.
    fn audio_format(&self) -> Option<AudioFormat>;
    /// The blocks made since the last call, oldest first.
    fn take_audio(&mut self) -> Vec<AudioBlock>;
    /// Gives blocks back, ahead of any the run holds.
    fn put_back_audio(&mut self, blocks: Vec<AudioBlock>);
}

impl Driven for Run<'_> {
    fn t(&self) -> Seconds {
        Run::t(self)
    }
    fn jumps(&self) -> u64 {
        Run::jumps(self)
    }
    fn pacing(&self) -> Pacing {
        Run::pacing(self)
    }
    fn catch_up(&self) -> Seconds {
        Run::catch_up(self)
    }
    fn last_frame(&self) -> Seconds {
        Run::last_frame(self)
    }
    fn later(&self) -> Option<Seconds> {
        Run::later(self)
    }
    fn next_instant(&self) -> Option<Seconds> {
        Run::next_instant(self)
    }
    fn framed(&self) -> bool {
        Run::framed(self)
    }
    fn halted(&self) -> bool {
        self.stopped().is_some()
    }
    fn rebuild_waits(&self) -> bool {
        Run::rebuild_waits(self)
    }
    fn input(&mut self, input: Input) -> Result<(), RunError> {
        Run::input(self, input)
    }
    fn run_until(&mut self, t: Seconds) -> Result<(), RunError> {
        Run::run_until(self, t)
    }
    fn step(&mut self) -> Result<Option<Seconds>, RunError> {
        Run::step(self)
    }
    fn audio_format(&self) -> Option<AudioFormat> {
        Run::audio_format(self)
    }
    fn take_audio(&mut self) -> Vec<AudioBlock> {
        Run::take_audio(self)
    }
    fn put_back_audio(&mut self, blocks: Vec<AudioBlock>) {
        Run::put_back_audio(self, blocks);
    }
}

/// A real-time driver. It holds no run: every call takes the run, so one driver serves one run at a
/// time and the host owns both. A move of the run's place by anything but the driver (a rewind, a
/// `run_until`, a `step`: `Run::jumps` changed) resets the display to the run's T at the next frame;
/// an input's move does not, so a host that previews each frame keeps the frames' cadence.
#[derive(Clone, Debug, Default)]
pub struct Driver {
    paused: bool,
    /// Where the display is in workbench time, unrounded.
    ideal: f64,
    /// The wall time (and whether any was capped) of frames merged into the next.
    pending_wall: f64,
    pending_capped: bool,
    /// The run's jump count after the driver last moved it; none before its first call.
    mark: Option<u64>,
}

impl Driver {
    pub fn new() -> Driver {
        Driver::default()
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resumes from the run's T: the next frame counts from there.
    pub fn resume(&mut self, run: &impl Driven) {
        self.paused = false;
        self.reset(run);
    }

    fn reset(&mut self, run: &impl Driven) {
        self.ideal = run.t().as_f64();
        self.pending_wall = 0.0;
        self.pending_capped = false;
        self.mark = Some(run.jumps());
    }

    fn sync(&mut self, run: &impl Driven) {
        if self.mark != Some(run.jumps()) {
            self.reset(run);
        }
    }

    /// Whether the window from the last frame still reaches past the run's T (T moved without
    /// frames when not).
    fn open(run: &impl Driven) -> bool {
        run.last_frame().plus(run.catch_up()).is_some_and(|end| end > run.t())
    }

    /// The latest frame stamp the window allows: the cap past the last frame, or, when T has run a
    /// whole cap past it without frames, the cap past T, so no frame is capped that wall time did not
    /// slow.
    fn limit(run: &impl Driven) -> Seconds {
        let base = if Driver::open(run) { run.last_frame() } else { run.t() };
        base.plus(run.catch_up()).unwrap_or(base)
    }

    /// Runs the next instant, paused or not. A Program that steps on frames steps at most one
    /// nominal frame (1/60 s) after the last frame (when T already stands that far past it, the cap
    /// after it, or a millisecond past T), and the frame is logged when it gets there, so frame
    /// Programs advance while paused. Inside a later history a step plays it and logs no frame.
    pub fn step(&mut self, run: &mut impl Driven) -> Result<Option<Seconds>, RunError> {
        self.sync(run);
        if run.later().is_some() {
            let played = run.step();
            self.after(run);
            if let Some(t) = played? {
                return Ok(Some(t));
            }
        }
        // A stopped run makes no instant of its own, so a frame logged for it is never run and the
        // log would grow on every call; only a rebuild waiting at its stamp can restart it.
        if run.framed() && (!run.halted() || run.rebuild_waits()) {
            let mut frame = run.last_frame().plus(nominal()).unwrap_or(Seconds::ZERO);
            if frame <= run.t() {
                frame = if Driver::open(run) {
                    Driver::limit(run)
                } else {
                    run.t().plus(Seconds::MILLI).unwrap_or(run.t())
                };
            }
            if run.next_instant().is_none_or(|next| next >= frame) {
                run.input(Input::frame(frame, None))?;
            }
        }
        let stepped = run.step();
        self.after(run);
        stepped
    }

    /// An audio run's pacing (`[audio.pull]`): the device asks for `blocks` blocks and the run makes the next that many
    /// on its grid, returning them. T moves by blocks, never by wall time, and nothing is logged for a pull: a replay
    /// of the log is the same run. Paused, a stopped run or a run with no audio makes none (the ring drains to silence).
    /// A rebuild waiting in the log lands on the way, and a step of a later history plays it. A pull stops where a
    /// rebuild changes the audio format (its blocks come with the next pull), and on a trap it returns the error with
    /// the blocks made before it kept in the run (`take_audio`). The run must collect.
    pub fn pull(&mut self, run: &mut impl Driven, blocks: usize) -> Result<Vec<AudioBlock>, RunError> {
        self.sync(run);
        // blocks made some other way (a Step) and not yet taken play first
        let mut out = run.take_audio();
        if self.paused || run.audio_format().is_none() {
            return Ok(out);
        }
        // an instant that makes no block (a rebuild's) does not count, but a run with nothing due stops the loop
        let mut spent = 0;
        while out.len() < blocks && spent < blocks + 8 {
            spent += 1;
            let before = run.audio_format();
            let stepped = run.step();
            let made = run.take_audio();
            self.after(run);
            if run.audio_format() != before {
                // a rebuild changed the rate, the block or the channels: the blocks of the new format go in a later
                // pull, after the host has been told, so one pull's blocks are all of one format
                run.put_back_audio(made);
                break;
            }
            out.extend(made);
            match stepped {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(e) => {
                    // the blocks made before a trap still play: they wait in the run for `take_audio`
                    run.put_back_audio(out);
                    return Err(e);
                }
            }
        }
        Ok(out)
    }

    fn after(&mut self, run: &impl Driven) {
        self.ideal = run.t().as_f64();
        self.mark = Some(run.jumps());
    }

    /// One display frame of `wall` seconds: T advances by it, at most to the catch-up cap past the
    /// last frame. Returns the frame's T, or `None` when paused, when the frame was merged into the
    /// next, or when the run has no clock (`Pacing::None`: a frame is no time, so it logs nothing,
    /// T stands, and what is already due at T runs). A headless run takes no frames (N011).
    pub fn frame(&mut self, run: &mut impl Driven, wall: f64) -> Result<Option<Seconds>, RunError> {
        if run.pacing() == Pacing::Nominal {
            return Err(RunError {
                code: N011,
                message: "a headless run (`Pacing::Nominal`) has no display frames to drive".to_string(),
                t: None,
                at: None,
            });
        }
        if self.paused || wall.is_nan() || wall <= 0.0 {
            return Ok(None);
        }
        if run.pacing() == Pacing::None {
            if let Some(end) = run.later() {
                run.run_until(end)?;
            }
            run.run_until(run.t())?;
            return Ok(None);
        }
        self.sync(run);
        self.ideal += wall;
        if let Some(end) = run.later() {
            // A later history plays at the display's pace from its own frames; none is logged until it ends.
            let mut to = round_ms(self.ideal);
            let most = run.t().plus(run.catch_up()).unwrap_or(run.t());
            if to > most {
                to = most;
                self.ideal = to.as_f64();
            }
            let ran = run.run_until(to.min(end));
            self.mark = Some(run.jumps());
            ran?;
            if to <= end {
                return Ok(None);
            }
        }
        self.pending_wall += wall;
        let mut target = round_ms(self.ideal);
        let most = Driver::limit(run);
        if target > most {
            target = most;
            self.pending_capped = true;
            self.ideal = target.as_f64();
        }
        let gap = target.minus(run.last_frame());
        if target <= run.t() || gap.is_none_or(|g| g < crate::run::min_frame()) {
            return Ok(None);
        }
        let capped = self
            .pending_capped
            .then(|| (self.pending_wall * 1000.0).round() / 1000.0);
        run.input(Input::frame(target, capped))?;
        let ran = run.run_until(target);
        self.mark = Some(run.jumps());
        self.pending_wall = 0.0;
        self.pending_capped = false;
        ran?;
        Ok(Some(target))
    }
}
