//! The run of one Program: the retired JS run module's scheduler for a single part (its README, "Invariants"),
//! with its hooks on an engine (`crate::engine`). A run is a pure function of the checked
//! program, the Program's name, the seed and the input log, whichever engine runs it.

use crate::build_event::BuildEvent;
use crate::codes::*;
use crate::engine::{EngineKind, Fault};
use crate::log::{HashEvery, Input, InputKind, StepHash};
use crate::ports::{ParamInfo, Port, core_record};
use crate::seconds::Seconds;
use crate::source::Source;
use bench_check::{Checked, DeclInfo, TyId, TyKind};
use bench_eval::{Budget, Rec, RunError as EvalError};
use bench_rt::{Trap, Val};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::rc::Rc;
use wb_base::OffsetMap;

mod audio;
mod debug;
mod display;
mod effects;
pub(crate) use effects::Pushed;
mod epoch;
mod input;
mod instant;
mod kept;
mod param;
mod part;
mod ports;
mod read;
mod rebuild;
mod redo;
mod seal;
mod start;
mod target;
#[cfg(test)]
mod tests;
pub(crate) mod timeline;
mod wall;
pub use audio::{AudioBlock, AudioFormat};
pub use debug::{HookCall, HookName};
pub use display::Pacing;
use display::Slowdown;
pub(crate) use display::{grid_frames, min_frame};
use epoch::{Epoch, Fresh, Given, build_epoch};
use kept::Keeping;
pub use kept::STORE_INPUT;
pub(crate) use kept::store_entry;
pub use rebuild::Note;
pub(crate) use rebuild::SharedCheck;
use redo::Redo;
pub use target::{Liveness, NotLive, target_liveness};
pub(crate) use timeline::CHECKPOINT_BUDGET;
pub use timeline::Later;
use timeline::{Checkpoint, History};
pub use wall::{WALL_INPUT, WallReading};

/// How the run is set up beside the Program: the seed of its `Rng` (`[decide.rng]`), the
/// interpreter's budget per hook call, and how far apart in T the run keeps checkpoints for a
/// rewind (the retired JS run module's `checkpointEvery`; 0 keeps one at every instant).
/// The page's compiled-code engine, for a run asked to play its hooks compiled (`EngineKind::Wasm`).
#[derive(Clone, Copy)]
pub struct CompilerRef<'a>(pub &'a std::cell::RefCell<bench_wasm::engine::Compiler>);

impl std::fmt::Debug for CompilerRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Compiler")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RunOptions<'a> {
    pub seed: u32,
    pub budget: Budget,
    pub checkpoint_every: Seconds,
    /// How time passes (`Pacing`): headless by default.
    pub pacing: Pacing,
    /// The catch-up cap of a display run (the retired JS run module's `catchUp`, default 1/15 s).
    pub catch_up: Seconds,
    /// The engine that runs the hooks (`EngineKind`); a build it cannot run falls back along the
    /// chain, and `run.engine()` says which ran and why.
    pub engine: EngineKind,
    /// The compiler a run on `EngineKind::Wasm` plays its hooks with; a host that has none leaves
    /// it out, and the build falls back along the chain with that as the reason.
    pub compiler: Option<CompilerRef<'a>>,
    /// The backend a run on `EngineKind::C` opens its sessions on; a host that has none leaves
    /// it out, as with `compiler`.
    pub c: Option<&'a dyn bench_lir::session::Backend>,
    /// Keep the audio blocks the steps make for `Run::take_audio` (a host that plays them); off, a run keeps none.
    pub collect_audio: bool,
    /// How often the state is hashed (`HashEvery`): every step by default, which the parity suite and the goldens
    /// rely on; the page hashes at checkpoints.
    pub hash_every: HashEvery,
    /// What the place offers the host's capabilities (`[host.refuse-up-front]`): a Program that makes a call it lacks is
    /// refused (N026) at the start. `None` is a place that offers everything.
    pub offers: Option<&'a wb_host::Offers<'a>>,
}

impl Default for RunOptions<'_> {
    /// Seed 0, the default budget, a checkpoint every second (the retired JS run module's default).
    fn default() -> Self {
        RunOptions {
            seed: 0,
            budget: Budget::default(),
            checkpoint_every: Seconds::new(1, 1).unwrap_or(Seconds::MILLI),
            pacing: Pacing::Nominal,
            catch_up: Seconds::new(1, 15).unwrap_or(Seconds::MILLI),
            engine: EngineKind::Tree,
            compiler: None,
            c: None,
            collect_audio: false,
            hash_every: HashEvery::Step,
            offers: None,
        }
    }
}

/// What moves the Program's time (`[lang.clock]`, `[decide.default-clock]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Steps at every multiple of the period, from 0.
    Tick(Seconds),
    /// Steps once per screen frame; headless, at every multiple of 1/60 s.
    Frame,
    /// Steps only when an input arrives or a param changes.
    Demand,
    /// One step per block of `block` samples at `rate` a second (`[audio.clock]`): a tick of `block / rate`
    /// seconds that a device paces in a page.
    Audio { rate: u32, block: u32 },
}

impl Clock {
    /// The period of a clock that steps on a grid: a tick's, or an audio block's.
    pub fn period(self) -> Option<Seconds> {
        match self {
            Clock::Tick(p) => Some(p),
            Clock::Audio { rate, block } => Seconds::new(i64::from(block), i64::from(rate)),
            Clock::Frame | Clock::Demand => None,
        }
    }
}

/// A headless frame clock's period (the retired JS run module: "frame parts at a nominal 60 Hz").
fn nominal_frame() -> Seconds {
    Seconds::new(1, 60).unwrap_or(Seconds::MILLI)
}

/// Where a run's trap is in the source: the file it is in — an entry file by its path, a package
/// file as `<package>/<path>`, the way the run's own file table names it — and the 1-based line
/// and column of the trap's span.
#[derive(Clone, Debug, PartialEq)]
pub struct TrapAt {
    pub path: String,
    pub line: u32,
    pub column: u32,
}

impl TrapAt {
    /// The place as it reads: `<path>:<line>:<column>`.
    pub fn text(&self) -> String {
        format!("{}:{}:{}", self.path, self.line, self.column)
    }
}

/// Why the run refused something or stopped: a code of [`crate::CODES`], what happened, and the
/// instant it happened at, when it happened while running.
#[derive(Clone, Debug, PartialEq)]
pub struct RunError {
    pub code: &'static str,
    pub message: String,
    pub t: Option<Seconds>,
    /// Where a trap is in the source (`TrapAt`), when the stop is a trap with a place in a text
    /// the run checked it from; `None` for any other refusal, and for a trap whose span is not in
    /// the text (its message then names no line, as it always did).
    pub at: Option<TrapAt>,
}

/// The up-front decision of `[host.refuse-up-front]`: N026 when the Program makes a call the place does not offer. A
/// missing input or effect is not a refusal here: the page lists it with Run anyway, and the run goes on.
pub(super) fn refuse_unoffered(
    ck: &Checked,
    lang: &crate::ports::Language,
    offers: Option<&wb_host::Offers>,
) -> Result<(), RunError> {
    let Some(offers) = offers else {
        return Ok(());
    };
    match offers
        .decide(&wb_host::uses_with(offers.defs(), ck, &lang.info))
        .refusal
    {
        Some(why) => Err(refuse(N026, why)),
        None => Ok(()),
    }
}

pub(super) fn refuse(code: &'static str, message: impl Into<String>) -> RunError {
    RunError {
        code,
        message: message.into(),
        t: None,
        at: None,
    }
}

/// One record a step pushed onto an event output (`[port.event-out]`).
#[derive(Clone, Debug)]
pub struct Emitted {
    pub t: Seconds,
    pub port: String,
    pub record: Val,
}

/// A logged input. It is converted as it is applied, under the build in force then, so a rebuild
/// between its logging and its stamp reads it as the Program it reaches.
#[derive(Clone)]
struct Logged {
    input: Input,
    via: Via,
}

/// Which run judged a logged input as it was logged, and so what judges it again as it applies.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Via {
    /// This run's own `input` (a wire's delivery to a part included), or a frame or rebuild it logged.
    Own,
    /// A composed run's outside input, or a replay's input stamped after a rebuild: as it applies it
    /// is judged against the wires that feed this part as well as the build in force.
    Forwarded,
    /// A wire's delivery to a part whose rebuild lands at its instant: judged as it applies, and a
    /// drop is the workbench's note too.
    Delivered,
}

/// A running Program.
pub struct Run<'a> {
    /// The build in force; the others a rewind may bring back are parked.
    cur: Epoch<'a>,
    parked: Vec<Epoch<'a>>,
    next_epoch: usize,
    /// What a rebuild from text needs; none for a run started from a `Checked`.
    source: Option<Source<'a>>,
    budget: Budget,
    name: String,
    seed: u32,
    pacing: Pacing,
    catch_up: Seconds,
    /// The logged frames' stamps, sorted.
    frames: Vec<Seconds>,
    jumps: u64,
    slowdown: Slowdown,
    /// The engine asked for (`RunOptions::engine`); each build says which it runs on.
    engine: EngineKind,
    compiler: Option<CompilerRef<'a>>,
    c: Option<&'a dyn bench_lir::session::Backend>,
    collect_audio: bool,
    /// The blocks made and not yet taken.
    audio: Vec<AudioBlock>,
    audio_nonfinite: u64,
    /// The `Rng`'s mulberry32 state: one stream per run (`[decide.rng]`).
    rng: u32,
    /// What a state a faulted step lost is restored from.
    redo: Redo,
    /// The most each of steps, depth and cells any hook call of the run used.
    peak: bench_rt::Counts,
    init_hash: [u8; 32],
    /// The hash of the state each landed rebuild's `init` made, in order.
    rebuild_inits: Vec<[u8; 32]>,
    /// The params the first build had, by name: before any input, and kept through every rebuild,
    /// rewind and restore.
    start_params: crate::log::Params,
    /// The stamp and the hash of the params each landed rebuild put in force, in order.
    rebuild_params: Vec<(Seconds, [u8; 32])>,
    /// The instants at which `init` made the state again during the run: a rebuild that derived it anew, or a demand
    /// Program's target.
    restarts: Vec<Seconds>,
    log: Vec<Logged>,
    /// Log indexes not yet applied, in stamp order, then log order.
    pending: Vec<usize>,
    /// Per port: the waiting records of an event input, each with its stamp.
    queues: Vec<VecDeque<(Seconds, Val)>>,
    /// Per port: a value input's value now.
    values: Vec<Option<Val>>,
    /// Per port: the value each value input had at the last step (the demand wake test).
    read: Vec<Option<Val>>,
    params_changed: bool,
    /// The params an input set, by name: what a rebuild builds with.
    set_params: BTreeMap<String, f64>,
    /// The targets in force (`run/target.rs`).
    targets: target::Targets,
    /// A target took its place at the instant being run: the state follows once every input of it is in.
    retarget: bool,
    /// The last step's instant: an instant that took a target may have made no step.
    stepped_at: Option<Seconds>,
    dropped: Vec<u64>,
    last_instant: Option<Seconds>,
    /// The next grid instant's index, for a tick or frame clock.
    tick: i64,
    /// Where a tick or audio clock's grid starts: 0, until a rebuild to another audio format starts the new grid at
    /// the instant the old one would have made next (`[audio.time]`: T is samples made over the rate).
    origin: Seconds,
    /// On a demand clock, the instant made for records that waited past a max.
    carry_at: Option<Seconds>,
    /// A workbench part: a demand Program steps once at an instant at 0 (the composed run's,
    /// design doc 2.6). One Program run alone has none (Ben's ruling).
    zero: bool,
    t: Seconds,
    hashes: Vec<StepHash>,
    hash_every: HashEvery,
    /// A replay's: which steps to hash, by their place among the steps, so it hashes exactly where its record has a
    /// hash (and no lazy seal adds one).
    hash_plan: Option<Vec<bool>>,
    emitted: Vec<Emitted>,
    stopped: Option<RunError>,
    build_events: Vec<BuildEvent>,
    notes: Vec<Note>,
    /// A workbench part's: each input address a wire feeds, with the wire's text (a forwarded input
    /// to one is dropped as it applies, N011); `None` for a run that is no part.
    wired: Option<Vec<(String, String)>>,
    /// A part's: the notes of forwarded inputs dropped as they applied, not yet taken by the composed run.
    forwarded_drops: Vec<Note>,
    /// The last build `takes` tried, for the rebuild that follows it.
    trial: RefCell<Option<rebuild::Trial<'a>>>,
    checkpoint_every: Seconds,
    /// The first at the start; then one at an instant at least `checkpoint_every` after the last.
    /// They decimate to `checkpoint_budget` bytes: the kept ones stand at least one spacing of
    /// play apart over the whole run (a leaf `kYkKWX`).
    checkpoints: Vec<Checkpoint>,
    /// The byte budget the checkpoints' states are held to (a leaf `kYkKWX`): when what they hold
    /// between them passes it, they decimate to the smallest spacing of play the budget allows
    /// (the start's and the newest always stay), and a rewind then replays at most about one
    /// spacing.
    checkpoint_budget: usize,
    /// What the checkpoints hold between them: each checkpoint's bytes are what it adds to the
    /// states before it (the [`state_bytes_in`](timeline::state_bytes_in) walk against
    /// [`seen`](Self::seen)), so this sum is that count. Taken over what stays when the
    /// checkpoints decimate or a rewind drops some.
    budget_sum: usize,
    /// The nodes the counted states hold, by address: what the marginals are walked against. It
    /// holds only nodes the kept checkpoints hold alive, so no address is reused under it; it is
    /// rebuilt from what stays when the checkpoints decimate or a rewind drops some.
    seen: HashSet<usize>,
    /// The later history a keeping rewind holds out of the log.
    later: History,
    /// What the host's store holds of the `persist` fields (`kept.rs`).
    keeping: Keeping,
    /// What the host has been asked to do (`effects.rs`).
    effects: crate::effects::Effects,
    /// The destinations of the build the run opened with: the only ones it may call, whatever it is rebuilt into
    /// (`[host.destination]`).
    destinations: Vec<wb_base::Value>,
    /// The destinations of every build the run has had: one among them was made at build time, so a row may show it.
    built: Vec<wb_base::Value>,
}

/// A trap's span as a place in the source: the file's path and the span's line and column (1-based).
/// `None` when the span is not in the text the run checked (a span past its end), so the row names
/// no line rather than a wrong one.
fn trap_place(ck: &Checked, trap: &Trap) -> Option<TrapAt> {
    let f = ck.files.get(trap.file.0 as usize)?;
    let path = match &f.pkg {
        Some(pkg) => format!("{pkg}/{}", f.path),
        None => f.path.clone(),
    };
    let pos = OffsetMap::new(&f.text).position(trap.span.start)?;
    Some(TrapAt {
        path,
        line: pos.line,
        column: pos.column + 1,
    })
}

pub(super) fn eval_error(ck: &Checked, e: EvalError, t: Option<Seconds>, what: &str) -> RunError {
    match e {
        EvalError::Trap(trap) => {
            let at = trap_place(ck, &trap);
            RunError {
                code: N015,
                message: format!(
                    "{what} trapped: {} ({}){}{}",
                    trap.kind.code(),
                    trap.kind.message(),
                    if trap.function.is_empty() {
                        String::new()
                    } else {
                        format!(" in {}", trap.function)
                    },
                    at.as_ref().map_or(String::new(), |a| format!(" at {}", a.text()))
                ),
                t,
                at,
            }
        }
        other => RunError {
            code: N004,
            message: format!("{what} stopped: {other:?}"),
            t,
            at: None,
        },
    }
}

impl<'a> Run<'a> {
    /// Builds the checked program (build time: every `let`, `check` and `describe`), reads the
    /// Program's clock and runs its `init`. Refused: no Program of that name (N009), one that does
    /// not build or has no `init` (N022), a clock that is not one (N006), a trap in `clock` or
    /// `init` (N015). A run started so cannot rebuild from text (N024); see `start_source`.
    pub fn start(ck: &'a Checked, name: &str, options: RunOptions<'a>) -> Result<Run<'a>, RunError> {
        Run::start_from(ck, name, None, options)
    }

    /// `start`, starting on `first` (the state `init` gave on a build of the same files, a composition's) instead of
    /// evaluating `init`, when it was made on the files `ck` checked and under the run's budget; otherwise as `start`.
    pub fn start_from(
        ck: &'a Checked,
        name: &str,
        first: Option<&crate::FirstState>,
        options: RunOptions<'a>,
    ) -> Result<Run<'a>, RunError> {
        let fresh = build_epoch(
            ck.into(),
            name,
            options.budget,
            options.pacing,
            (options.engine, options.compiler, options.c),
            &[],
            Given {
                first,
                ..Given::default()
            },
        )?;
        refuse_unoffered(&fresh.epoch.ck, &fresh.epoch.lang, options.offers)?;
        Ok(Run::from_fresh(fresh, name, options, None))
    }

    fn from_fresh(fresh: Fresh<'a>, name: &str, options: RunOptions<'a>, source: Option<Source<'a>>) -> Run<'a> {
        let n = fresh.epoch.lang.ports.len();
        let start_params = fresh.epoch.param_numbers();
        let destinations = fresh
            .epoch
            .program
            .with(|p| crate::net::destinations(&fresh.epoch.ck, p));
        let mut run = Run {
            cur: fresh.epoch,
            parked: Vec::new(),
            next_epoch: 1,
            source,
            budget: options.budget,
            name: name.to_string(),
            pacing: options.pacing,
            catch_up: options.catch_up,
            frames: Vec::new(),
            jumps: 0,
            slowdown: Slowdown::default(),
            seed: options.seed,
            rng: options.seed,
            engine: options.engine,
            compiler: options.compiler,
            c: options.c,
            collect_audio: options.collect_audio,
            audio: Vec::new(),
            audio_nonfinite: 0,
            redo: Redo::default(),
            peak: bench_rt::Counts::default(),
            init_hash: fresh.hash,
            rebuild_inits: Vec::new(),
            start_params,
            rebuild_params: Vec::new(),
            restarts: Vec::new(),
            log: Vec::new(),
            pending: Vec::new(),
            queues: vec![VecDeque::new(); n],
            values: vec![None; n],
            read: vec![None; n],
            params_changed: false,
            set_params: BTreeMap::new(),
            targets: Vec::new(),
            retarget: false,
            stepped_at: None,
            dropped: vec![0; n],
            last_instant: None,
            tick: 0,
            origin: Seconds::ZERO,
            carry_at: None,
            zero: false,
            t: Seconds::ZERO,
            hashes: Vec::new(),
            hash_every: options.hash_every,
            hash_plan: None,
            emitted: Vec::new(),
            stopped: None,
            build_events: Vec::new(),
            notes: Vec::new(),
            wired: None,
            forwarded_drops: Vec::new(),
            trial: RefCell::new(None),
            checkpoint_every: options.checkpoint_every,
            checkpoints: Vec::new(),
            checkpoint_budget: timeline::CHECKPOINT_BUDGET,
            budget_sum: 0,
            seen: HashSet::new(),
            later: History::default(),
            keeping: Keeping::default(),
            effects: Default::default(),
            built: destinations.clone(),
            destinations,
        };
        let first = run.snapshot(None);
        run.budget_sum = first.bytes;
        run.checkpoints.push(first);
        run.rebase();
        run
    }

    /// The byte budget this run's checkpoints are held to; a composed run divides the workbench's
    /// budget between its parts and itself (leaf `kYkKWX`).
    pub(crate) fn set_checkpoint_budget(&mut self, bytes: usize) {
        self.checkpoint_budget = bytes;
    }

    /// The byte budget this run's checkpoints are held to.
    #[cfg(test)]
    pub(crate) fn checkpoint_budget(&self) -> usize {
        self.checkpoint_budget
    }

    pub fn clock(&self) -> Clock {
        self.cur.clock
    }

    /// The `step` parameters after the state and the Program, in order.
    pub fn ports(&self) -> &[Port] {
        &self.cur.lang.ports
    }

    /// The top-level params, in file order.
    pub fn params(&self) -> &[ParamInfo] {
        &self.cur.lang.params
    }

    /// Logs an outside input. Refused, the run unchanged: a stamp at or before the last instant
    /// run (N021); a name that is no input of the kind (N011); a value that does not read as the
    /// input's type (N012); a param value that does not fit (N008).
    pub fn input(&mut self, input: Input) -> Result<(), RunError> {
        match self.refusal(&input) {
            Some(e) => Err(e),
            None => {
                self.log_entry(Logged { input, via: Via::Own });
                Ok(())
            }
        }
    }

    /// What `input` would be refused for, with no effect: the error it returns, or `None` when it
    /// would be logged. A rebuild that would fail is logged (and fails when it lands), so it is no
    /// refusal; `takes` says that.
    pub fn refusal(&self, input: &Input) -> Option<RunError> {
        self.check_input(input).err()
    }

    fn check_input(&self, input: &Input) -> Result<(), RunError> {
        if let Some(last) = self.last_instant
            && input.t <= last
        {
            return Err(refuse(
                N021,
                format!(
                    "the input `{}` is stamped {}, at or before the last instant run, {}",
                    input.name,
                    input.t.text(),
                    last.text()
                ),
            ));
        }
        if let Some(e) = frame_behind(input, self.t, self.pacing) {
            return Err(e);
        }
        self.resolve(input)?;
        if input.kind == InputKind::Param {
            self.judge_param(input)?;
        }
        Ok(())
    }

    /// An input as the build in force reads it: the port or param it goes to, by index, and its value.
    /// A rebuild goes nowhere; it needs a source to rebuild from (N024).
    fn resolve(&self, input: &Input) -> Result<(usize, Val), RunError> {
        match input.kind {
            InputKind::Event => self.event_input(input),
            InputKind::Value if kept::is_store(input) => self.check_store(input).map(|()| (0, Val::Unit)),
            InputKind::Value => self.value_input(input),
            InputKind::Param => self.param_input(input),
            InputKind::Target => self.check_target(input),
            InputKind::Frame if self.pacing == Pacing::Display => Ok((0, Val::Unit)),
            InputKind::Frame => Err(refuse(
                N011,
                format!(
                    "frames are a display run's inputs; this run's pacing is `{}`",
                    self.pacing.as_str()
                ),
            )),
            InputKind::Rebuild => match (&self.source, input.text()) {
                (None, _) => Err(refuse(
                    N024,
                    "the run has no source to rebuild from: it was started from a checked program, not from text",
                )),
                (_, None) => Err(refuse(N012, "a rebuild input's value is the new entry text, a string")),
                _ => Ok((0, Val::Unit)),
            },
        }
    }

    /// Logs an input a composed run already judged, with no check against the build in force: a
    /// rewind puts the log back before a rebuild, and an input stamped after it may read only under
    /// the build it reaches.
    pub(crate) fn log_forwarded(&mut self, input: Input) {
        self.log_entry(Logged {
            input,
            via: Via::Forwarded,
        });
    }

    /// Logs a wire's delivery with no check against the build in force, which a rebuild due at its
    /// stamp replaces before it applies.
    pub(crate) fn log_delivered(&mut self, input: Input) {
        self.log_entry(Logged {
            input,
            via: Via::Delivered,
        });
    }

    /// Appends an accepted input to the log and to what waits, after every input of its stamp.
    fn log_entry(&mut self, logged: Logged) {
        let index = self.log.len();
        let t = logged.input.t;
        if logged.input.kind == InputKind::Frame {
            let at = self.frames.partition_point(|f| *f <= t);
            self.frames.insert(at, t);
        }
        let store = kept::is_store(&logged.input).then(|| logged.input.clone());
        self.log.push(logged);
        // the kept values are in the state as soon as they are logged: they wait for no instant
        if let Some(input) = store {
            self.apply_kept(&input);
            return;
        }
        let at = self.pending.partition_point(|&i| self.log[i].input.t <= t);
        self.pending.insert(at, index);
    }
}

/// A hook's fault as the run reports it: a trap (N015), or what is not one (N004).
pub(super) fn fault_error(ck: &Checked, f: Fault, t: Option<Seconds>, what: &str) -> RunError {
    match f {
        Fault::Run(e) => eval_error(ck, e, t, what),
        Fault::Engine(why) => RunError {
            code: N004,
            message: format!("{what} did not finish: {why}"),
            t,
            at: None,
        },
        // Hooks cannot fail (`[settle.hook-shapes]`).
        Fault::Failed(v) => RunError {
            code: N004,
            message: format!("{what} failed with {}", v.show()),
            t,
            at: None,
        },
    }
}

/// The `Clock` value `clock` gave (`[settle.kit-types]`: `tick(seconds: f64)`, `frame`, `demand`).
pub fn clock_of(ck: &Checked, v: &Val) -> Result<Clock, RunError> {
    let Val::Case(r) = v else {
        return Err(refuse(N006, format!("`clock` gave {}, which is no Clock", v.show())));
    };
    let Some(DeclInfo::Union { cases }) = ck.decl(r.decl) else {
        return Err(refuse(N006, "`clock` gave no Clock"));
    };
    match cases.get(r.index as usize).map(|c| c.name.as_str()) {
        Some("tick") => {
            let x = r.fields.first().map_or(f64::NAN, Val::as_f64);
            match Seconds::from_f64(x).filter(|s| !s.is_zero()) {
                Some(period) if x > 0.0 => Ok(Clock::Tick(period)),
                _ => Err(refuse(
                    N006,
                    format!(
                        "the Program's clock is `.tick({x})`, which never steps: a tick takes a period above 0 \
                         (at least a microsecond) and finite"
                    ),
                )),
            }
        }
        Some("frame") => Ok(Clock::Frame),
        Some("demand") => Ok(Clock::Demand),
        Some("audio") => {
            let at = |i: usize| r.fields.get(i).map_or(i64::MIN, Val::as_int);
            let (rate, block) = (at(0), at(1));
            if !audio::RATES.contains(&rate) || !audio::BLOCKS.contains(&block) {
                return Err(refuse(
                    N006,
                    format!(
                        "the Program's clock is `.audio(rate: {rate}, block: {block})`: a rate is 8000 to 96000 \
                         and a block 16 to 4096 samples"
                    ),
                ));
            }
            Ok(Clock::Audio {
                rate: rate as u32,
                block: block as u32,
            })
        }
        _ => Err(refuse(N006, format!("`clock` gave {}, which is no Clock", v.show()))),
    }
}

/// A kit record (`Time`, `Rng`) of type `ty` with `fields`.
fn record_of(ck: &Checked, ty: TyId, fields: Vec<Val>) -> Val {
    let TyKind::Record(decl) = ck.types.kind(ty) else {
        return Val::Unit;
    };
    debug_assert!(core_record(ck, ty).is_some());
    Val::Record(Rc::new(Rec {
        decl: *decl,
        index: 0,
        fields,
    }))
}

/// A state that does not encode (N004): the hash the run keeps after `init` and each step.
pub(super) fn hash_error(why: String, t: Option<Seconds>) -> RunError {
    RunError {
        code: N004,
        message: format!("the state does not encode: {why}"),
        t,
        at: None,
    }
}

/// The refusal for a frame at or before `t` in a display run: a replay holds it from the start and steps at it, though
/// the run stood past it with no instant there. One check for a single Program's run and a composed one.
pub(crate) fn frame_behind(input: &Input, t: Seconds, pacing: Pacing) -> Option<RunError> {
    (input.kind == InputKind::Frame && pacing == Pacing::Display && input.t <= t).then(|| {
        refuse(
            N021,
            format!(
                "the frame is stamped {}, at or before where the run stands, {}: no instant can be made there now",
                input.t.text(),
                t.text()
            ),
        )
    })
}
