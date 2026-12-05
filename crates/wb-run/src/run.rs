//! The run of one Program: kit/run's scheduler for a single part (its README, "Invariants"),
//! through bench-eval's hooks. A run is a pure function of the checked program, the Program's
//! name, the seed and the input log.

use crate::build_event::BuildEvent;
use crate::codes::*;
use crate::log::{Input, InputKind, RunLog, RunRecord, StepHash};
use crate::ports::{ParamInfo, Port, PortKind, core_record};
use crate::seconds::Seconds;
use crate::store::Source;
use bench_check::{Checked, DeclInfo, TyId, TyKind};
use bench_eval::{Budget, Outcome, Program, Rec, RunError as EvalError, val_eq};
use bench_rt::Val;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use wb_base::Value;

mod display;
mod epoch;
mod rebuild;
mod timeline;
pub use display::Pacing;
use display::Slowdown;
pub(crate) use display::min_frame;
use epoch::{Epoch, Fresh, build_epoch};
pub use rebuild::Note;
pub use timeline::Later;
use timeline::{Checkpoint, History};

/// How the run is set up beside the Program: the seed of its `Rng` (`[decide.rng]`), the
/// interpreter's budget per hook call, and how far apart in T the run keeps checkpoints for a
/// rewind (kit/run's `checkpointEvery`; 0 keeps one at every instant).
#[derive(Clone, Copy, Debug)]
pub struct RunOptions {
    pub seed: u32,
    pub budget: Budget,
    pub checkpoint_every: Seconds,
    /// How time passes (`Pacing`): headless by default.
    pub pacing: Pacing,
    /// The catch-up cap of a display run (kit/run's `catchUp`, default 1/15 s).
    pub catch_up: Seconds,
}

impl Default for RunOptions {
    /// Seed 0, the default budget, a checkpoint every second (kit/run's default).
    fn default() -> RunOptions {
        RunOptions {
            seed: 0,
            budget: Budget::default(),
            checkpoint_every: Seconds::new(1, 1).unwrap_or(Seconds::MILLI),
            pacing: Pacing::Nominal,
            catch_up: Seconds::new(1, 15).unwrap_or(Seconds::MILLI),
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
}

/// A headless frame clock's period (kit/run: "frame parts at a nominal 60 Hz").
fn nominal_frame() -> Seconds {
    Seconds::new(1, 60).unwrap_or(Seconds::MILLI)
}

/// Why the run refused something or stopped: a code of [`crate::CODES`], what happened, and the
/// instant it happened at, when it happened while running.
#[derive(Clone, Debug, PartialEq)]
pub struct RunError {
    pub code: &'static str,
    pub message: String,
    pub t: Option<Seconds>,
}

pub(super) fn refuse(code: &'static str, message: impl Into<String>) -> RunError {
    RunError {
        code,
        message: message.into(),
        t: None,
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
    /// The `Rng`'s mulberry32 state: one stream per run (`[decide.rng]`).
    rng: u32,
    state: Val,
    init_hash: [u8; 32],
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
    dropped: Vec<u64>,
    last_instant: Option<Seconds>,
    /// The next grid instant's index, for a tick or frame clock.
    tick: i64,
    /// On a demand clock, the instant made for records that waited past a max.
    carry_at: Option<Seconds>,
    t: Seconds,
    hashes: Vec<StepHash>,
    emitted: Vec<Emitted>,
    stopped: Option<RunError>,
    build_events: Vec<BuildEvent>,
    notes: Vec<Note>,
    /// The last build `takes` tried, for the rebuild that follows it.
    trial: RefCell<Option<rebuild::Trial<'a>>>,
    checkpoint_every: Seconds,
    /// The first at the start; then one at an instant at least `checkpoint_every` after the last.
    checkpoints: Vec<Checkpoint>,
    /// The later history a keeping rewind holds out of the log.
    later: History,
}

pub(super) fn eval_error(e: EvalError, t: Option<Seconds>, what: &str) -> RunError {
    match e {
        EvalError::Trap(trap) => RunError {
            code: N015,
            message: format!(
                "{what} trapped: {} ({}){}",
                trap.kind.code(),
                trap.kind.message(),
                if trap.function.is_empty() {
                    String::new()
                } else {
                    format!(" in {}", trap.function)
                }
            ),
            t,
        },
        other => RunError {
            code: N004,
            message: format!("{what} stopped: {other:?}"),
            t,
        },
    }
}

impl<'a> Run<'a> {
    /// Builds the checked program (build time: every `let`, `check` and `describe`), reads the
    /// Program's clock and runs its `init`. Refused: no Program of that name (N009), one that does
    /// not build or has no `init` (N022), a clock that is not one (N006), a trap in `clock` or
    /// `init` (N015). A run started so cannot rebuild from text (N010); see `start_source`.
    pub fn start(ck: &'a Checked, name: &str, options: RunOptions) -> Result<Run<'a>, RunError> {
        let fresh = build_epoch(ck, name, options.budget, options.pacing, &[])?;
        Ok(Run::from_fresh(fresh, name, options, None))
    }

    fn from_fresh(fresh: Fresh<'a>, name: &str, options: RunOptions, source: Option<Source<'a>>) -> Run<'a> {
        let n = fresh.epoch.lang.ports.len();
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
            state: fresh.state,
            init_hash: fresh.hash,
            log: Vec::new(),
            pending: Vec::new(),
            queues: vec![VecDeque::new(); n],
            values: vec![None; n],
            read: vec![None; n],
            params_changed: false,
            set_params: BTreeMap::new(),
            dropped: vec![0; n],
            last_instant: None,
            tick: 0,
            carry_at: None,
            t: Seconds::ZERO,
            hashes: Vec::new(),
            emitted: Vec::new(),
            stopped: None,
            build_events: Vec::new(),
            notes: Vec::new(),
            trial: RefCell::new(None),
            checkpoint_every: options.checkpoint_every,
            checkpoints: Vec::new(),
            later: History::default(),
        };
        run.checkpoints.push(run.snapshot(None));
        run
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
                self.log_entry(Logged { input });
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
        self.resolve(input)?;
        if input.kind == InputKind::Param {
            self.judge_param(input)?;
        }
        Ok(())
    }

    /// An input as the build in force reads it: the port or param it goes to, by index, and its value.
    /// A rebuild goes nowhere; it needs a source to rebuild from (N010).
    fn resolve(&self, input: &Input) -> Result<(usize, Val), RunError> {
        match input.kind {
            InputKind::Event => self.event_input(input),
            InputKind::Value => self.value_input(input),
            InputKind::Param => self.param_input(input),
            InputKind::Frame if self.pacing == Pacing::Display => Ok((0, Val::Unit)),
            InputKind::Frame => Err(refuse(
                N011,
                format!(
                    "frames are a display run's inputs; this run's pacing is `{}`",
                    self.pacing.as_str()
                ),
            )),
            InputKind::Rebuild => match (&self.source, input.value.as_str()) {
                (None, _) => Err(refuse(
                    N010,
                    "the run has no source to rebuild from: it was started from a checked program, not from text",
                )),
                (_, None) => Err(refuse(N012, "a rebuild input's value is the new entry text, a string")),
                _ => Ok((0, Val::Unit)),
            },
        }
    }

    /// Appends an accepted input to the log and to what waits, after every input of its stamp.
    fn log_entry(&mut self, logged: Logged) {
        let index = self.log.len();
        let t = logged.input.t;
        if logged.input.kind == InputKind::Frame {
            let at = self.frames.partition_point(|f| *f <= t);
            self.frames.insert(at, t);
        }
        self.log.push(logged);
        let at = self.pending.partition_point(|&i| self.log[i].input.t <= t);
        self.pending.insert(at, index);
    }

    fn event_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let by_port = self.cur.lang.ports.iter().position(|p| p.name == input.name);
        let (i, j) = match by_port {
            Some(i)
                if matches!(
                    self.cur.lang.ports[i].kind,
                    PortKind::EventIn { .. } | PortKind::EventLast { .. }
                ) =>
            {
                (i, input.value.clone())
            }
            Some(_) => return Err(self.no_input(input, "event")),
            None => {
                let i = self
                    .cur
                    .lang
                    .ports
                    .iter()
                    .position(
                        |p| matches!(&p.kind, PortKind::EventIn { cases: Some(cs), .. } if cs.contains(&input.name)),
                    )
                    .ok_or_else(|| self.no_input(input, "event"))?;
                // A union port's case is an input of its own (`[port.union]`): its value is the
                // case's fields, or nothing for a case with none.
                let fields = match &input.value {
                    Value::Null => None,
                    Value::Object(o) if o.is_empty() => None,
                    v => Some(v.clone()),
                };
                let j = match fields {
                    None => Value::string(input.name.clone()),
                    Some(f) => Value::object([(input.name.clone(), f)]),
                };
                (i, j)
            }
        };
        let v = self
            .cur
            .program
            .json_to_val(&self.name, self.cur.lang.ports[i].item, &j)
            .map_err(|e| refuse(N012, format!("the event `{}` does not read: {e}", input.name)))?;
        Ok((i, v))
    }

    fn value_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let i = self
            .cur
            .lang
            .ports
            .iter()
            .position(|p| p.name == input.name && matches!(p.kind, PortKind::Value { .. }))
            .ok_or_else(|| self.no_input(input, "value"))?;
        let v = self
            .cur
            .program
            .json_to_val(&self.name, self.cur.lang.ports[i].ty, &input.value)
            .map_err(|e| refuse(N012, format!("the value of `{}` does not read: {e}", input.name)))?;
        Ok((i, v))
    }

    fn param_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let i = self
            .cur
            .lang
            .params
            .iter()
            .position(|p| p.name == input.name)
            .ok_or_else(|| self.no_input(input, "param"))?;
        let param = &self.cur.lang.params[i];
        let misfit = |why: String| refuse(N008, format!("the param `{}` cannot take {why}", input.name));
        let x = input
            .value
            .as_f64()
            .ok_or_else(|| misfit(format!("{}: it takes a number", wb_base::canonical(&input.value))))?;
        if let Some(why) = epoch::misfit(param, x) {
            return Err(misfit(why));
        }
        let Some(Val::Record(old)) = self.cur.program.constant_value(param.decl) else {
            return Err(misfit("a value: it holds no param".to_string()));
        };
        let field = if param.int { Val::Int(x as i64) } else { Val::F64(x) };
        let v = Val::Record(Rc::new(Rec {
            decl: old.decl,
            index: 0,
            fields: vec![field],
        }));
        Ok((i, v))
    }

    fn no_input(&self, input: &Input, kind: &str) -> RunError {
        let names: Vec<String> = match input.kind {
            InputKind::Rebuild | InputKind::Frame => Vec::new(),
            InputKind::Param => self.cur.lang.params.iter().map(|p| p.name.clone()).collect(),
            InputKind::Value => self
                .cur
                .lang
                .ports
                .iter()
                .filter(|p| matches!(p.kind, PortKind::Value { .. }))
                .map(|p| p.name.clone())
                .collect(),
            InputKind::Event => self
                .cur
                .lang
                .ports
                .iter()
                .flat_map(|p| match &p.kind {
                    PortKind::EventIn { cases: Some(cs), .. } => cs.clone(),
                    PortKind::EventIn { .. } | PortKind::EventLast { .. } => vec![p.name.clone()],
                    _ => Vec::new(),
                })
                .collect(),
        };
        refuse(
            N011,
            format!(
                "`{}` is no {kind} input of `{}` (its {kind} inputs: {})",
                input.name,
                self.name,
                if names.is_empty() {
                    "none".to_string()
                } else {
                    names.join(", ")
                }
            ),
        )
    }

    /// The stamp of the first input waiting whose kind `is` takes.
    fn next_pending(&self, is: impl Fn(InputKind) -> bool) -> Option<Seconds> {
        let first = self.pending.iter().map(|&i| &self.log[i].input).find(|i| is(i.kind));
        first.map(|i| i.t)
    }

    /// The next instant the Program is due at, not run; `None` when none is: a stopped run, a
    /// language with no `step`, or a demand clock with nothing waiting.
    pub fn next_instant(&self) -> Option<Seconds> {
        // A rebuild lands at its own stamp on any clock, between the instants the clock makes; it
        // restarts a run that stopped.
        let rebuild = self
            .pending
            .iter()
            .map(|&i| &self.log[i].input)
            .find(|i| i.kind == InputKind::Rebuild);
        let rebuild = rebuild.map(|i| i.t);
        let own = if self.stopped.is_some() || self.cur.lang.step.is_none() {
            None
        } else {
            match self.cur.clock {
                Clock::Tick(period) => period.times(self.tick),
                Clock::Frame if self.pacing == Pacing::Display => match self.tick {
                    0 => Some(Seconds::ZERO),
                    _ => self.next_pending(|k| k == InputKind::Frame),
                },
                Clock::Frame => nominal_frame().times(self.tick),
                Clock::Demand => {
                    let input = self.next_pending(|k| k != InputKind::Frame);
                    match (input, self.carry_at) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    }
                }
            }
        };
        match (own, rebuild) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Runs the next instant, however far ahead: its stamp, or `None` when no instant is due. An
    /// input the later history holds makes an instant on a demand clock, as it did before.
    pub fn step(&mut self) -> Result<Option<Seconds>, RunError> {
        let held = match self.cur.clock {
            Clock::Demand if self.stopped.is_none() && self.cur.lang.step.is_some() => self.later.first(),
            Clock::Frame if self.pacing == Pacing::Display => self
                .later
                .first_of(|k| matches!(k, InputKind::Frame | InputKind::Rebuild)),
            _ => self.later.first_of(|k| k == InputKind::Rebuild),
        };
        let next = match (self.next_instant(), held) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let Some(t) = next else {
            return Ok(None);
        };
        let from = self.t;
        self.release(t);
        let ran = self.instant(t);
        self.moved(from);
        ran?;
        Ok(Some(t))
    }

    /// Runs every instant at or before `t`, and stands at `t`. However a run is chunked into
    /// calls, it runs the same instants with the same inputs.
    pub fn run_until(&mut self, t: Seconds) -> Result<(), RunError> {
        let from = self.t;
        self.release(t);
        self.log_frames_to(t);
        let ran = self.run_instants(t);
        if ran.is_ok() {
            self.t = self.t.max(t);
        }
        self.moved(from);
        ran
    }

    fn run_instants(&mut self, t: Seconds) -> Result<(), RunError> {
        while let Some(next) = self.next_instant()
            && next <= t
        {
            self.instant(next)?;
        }
        Ok(())
    }

    fn instant(&mut self, t: Seconds) -> Result<(), RunError> {
        // The inputs stamped by `t` apply first, in stamp order, then log order.
        let due = self.pending.partition_point(|&i| self.log[i].input.t <= t);
        let applied: Vec<usize> = self.pending.drain(..due).collect();
        for &i in &applied {
            self.apply(i, t);
        }
        self.t = self.t.max(t);
        self.last_instant = Some(t);
        // An instant of the clock's own grid steps; a rebuild's, between two of them, does not.
        let on_grid = match self.cur.clock {
            Clock::Tick(period) => period.times(self.tick) == Some(t),
            Clock::Frame if self.pacing == Pacing::Display => {
                (self.tick == 0 && t == Seconds::ZERO)
                    || applied.iter().any(|&i| self.log[i].input.kind == InputKind::Frame)
            }
            Clock::Frame => nominal_frame().times(self.tick) == Some(t),
            Clock::Demand => false,
        };
        if on_grid {
            self.tick += 1;
        }
        if self.carry_at.is_some_and(|c| c <= t) {
            self.carry_at = None;
        }
        if self.stopped.is_none()
            && self.cur.lang.step.is_some()
            && (on_grid || (self.cur.clock == Clock::Demand && self.woken(t)))
        {
            self.run_step(t, applied)?;
        }
        self.checkpoint_at(t);
        Ok(())
    }

    /// A demand Program steps when a record is ready for it, a value input changed since its last
    /// step, or a param changed (`[lang.clock]`'s `.demand`).
    fn woken(&self, t: Seconds) -> bool {
        self.params_changed
            || self.queues.iter().any(|q| q.front().is_some_and(|(s, _)| *s <= t))
            || self.values.iter().zip(&self.read).any(|(now, then)| match (now, then) {
                (Some(a), Some(b)) => !val_eq(a, b),
                (a, b) => a.is_some() != b.is_some(),
            })
    }

    fn run_step(&mut self, t: Seconds, applied: Vec<usize>) -> Result<(), RunError> {
        let dt = match self.hashes.last() {
            Some(prev) => t.as_f64() - prev.t.as_f64(),
            None => 0.0,
        };
        let mut args = vec![self.state.clone(), self.cur.p.clone()];
        for (i, port) in self.cur.lang.ports.iter().enumerate() {
            let arg = match &port.kind {
                PortKind::EventIn { max, case_max, .. } => {
                    let ready = self.queues[i]
                        .iter()
                        .take_while(|(s, _)| *s <= t)
                        .map(|(_, v)| if let Val::Case(r) = v { r.index as usize } else { 0 });
                    let take = crate::ports::deliverable(ready, *max, case_max);
                    Val::list(self.queues[i].drain(..take).map(|(_, v)| v).collect())
                }
                PortKind::EventLast { last } => {
                    let ready = self.queues[i].iter().take_while(|(s, _)| *s <= t).count();
                    let drop = ready.saturating_sub(*last);
                    self.queues[i].drain(..drop);
                    self.dropped[i] += drop as u64;
                    Val::list(self.queues[i].drain(..ready - drop).map(|(_, v)| v).collect())
                }
                PortKind::EventOut { .. } => Val::list(Vec::new()),
                PortKind::Value { default } => match (self.values[i].clone(), default) {
                    (Some(v), _) => v,
                    // Evaluated now, so a default that reads a param reads it live (`[param.id]`).
                    (None, Some(d)) => match self.cur.program.default_value(d.decl, d.expr) {
                        Ok(v) => v,
                        Err(e) => {
                            let e = eval_error(e, Some(t), &format!("the default of the value input `{}`", port.name));
                            self.stopped = Some(e.clone());
                            return Err(e);
                        }
                    },
                    (None, None) => {
                        let e = RunError {
                            code: N023,
                            message: format!(
                                "the value input `{}` has no default and no value at {}",
                                port.name,
                                t.text()
                            ),
                            t: Some(t),
                        };
                        self.stopped = Some(e.clone());
                        return Err(e);
                    }
                },
                PortKind::Time => record_of(self.cur.ck, port.ty, vec![Val::F64(t.as_f64()), Val::F64(dt)]),
                PortKind::Rng => record_of(self.cur.ck, port.ty, vec![Val::Int(i64::from(self.rng))]),
            };
            args.push(arg);
        }
        self.read = self.values.clone();
        self.params_changed = false;
        let run = match self.cur.program.hook("step", args) {
            Ok(run) => run,
            Err(e) => {
                let e = eval_error(e, Some(t), "`step`");
                self.stopped = Some(e.clone());
                return Err(e);
            }
        };
        // The `inout` parameters' final values, in order: the state, then each event output and
        // the `Rng` as they come among the ports.
        let mut inouts = run.inouts.into_iter();
        if let Some(st) = inouts.next() {
            self.state = st;
        }
        for port in &self.cur.lang.ports {
            match &port.kind {
                PortKind::EventOut { .. } => {
                    if let Some(Val::List(xs)) = inouts.next().as_ref() {
                        for x in xs.iter() {
                            self.emitted.push(Emitted {
                                t,
                                port: port.name.clone(),
                                record: x.clone(),
                            });
                        }
                    }
                }
                PortKind::Rng => {
                    if let Some(Val::Record(r)) = inouts.next().as_ref() {
                        self.rng = r.fields.first().map_or(self.rng, |v| v.as_int() as u32);
                    }
                }
                _ => {}
            }
        }
        let h = hash(self.cur.ck, self.cur.state_ty, &self.state).map_err(|mut e| {
            e.t = Some(t);
            e
        })?;
        self.hashes.push(StepHash {
            t,
            hash: h,
            inputs: applied,
        });
        // Records past a max wait for the next step (`[decide.event-overflow]`); on a demand clock
        // that step is a millisecond later, so none waits for an input that may never come.
        let waiting = self.cur.lang.ports.iter().enumerate().any(|(i, p)| {
            // A `max 0` port takes nothing, so a later step would not help it.
            matches!(p.kind, PortKind::EventIn { max, .. } if max > 0)
                && self.queues[i].front().is_some_and(|(s, _)| *s <= t)
        });
        if self.cur.clock == Clock::Demand && waiting {
            self.carry_at = t.plus(Seconds::MILLI);
        }
        Ok(())
    }

    /// Where the run stands: the last `run_until` target or instant, whichever is later.
    pub fn t(&self) -> Seconds {
        self.t
    }

    /// The state now: `init`'s, then each step's.
    pub fn state(&self) -> &Val {
        &self.state
    }

    /// The state as JSON (bench-rt's form).
    pub fn state_json(&self) -> Value {
        bench_eval::json::val_to_json(self.cur.ck, self.cur.state_ty, &self.state).unwrap_or(Value::Null)
    }

    /// The `text` hook on the state now (`[lang.text]`); empty when the language has none.
    pub fn text(&mut self) -> Result<String, RunError> {
        if !self.cur.lang.has_text {
            return Ok(String::new());
        }
        let v = hook_value(
            &mut self.cur.program,
            "text",
            vec![self.state.clone(), self.cur.p.clone()],
            Some(self.t),
            "`text`",
        )?;
        Ok(v.as_str().to_string())
    }

    /// The value outputs (`[port.out]`, `[port.out-path]`), by name, in field order.
    pub fn outputs(&self) -> Vec<(String, Val)> {
        let Val::Record(r) = &self.state else {
            return Vec::new();
        };
        self.cur
            .lang
            .outputs
            .iter()
            .map(|(n, i)| (n.clone(), r.field(self.cur.ck, *i)))
            .collect()
    }

    /// One value output as JSON.
    pub fn output_json(&self, name: &str) -> Option<Value> {
        let (_, i) = self.cur.lang.outputs.iter().find(|(n, _)| n == name)?;
        let Val::Record(r) = &self.state else {
            return None;
        };
        let TyKind::Record(d) = self.cur.ck.types.kind(self.cur.state_ty) else {
            return None;
        };
        let Some(DeclInfo::Record { fields }) = self.cur.ck.decl(*d) else {
            return None;
        };
        bench_eval::json::val_to_json(self.cur.ck, fields[*i].ty, &r.field(self.cur.ck, *i)).ok()
    }

    /// Every record the event outputs sent, with the instant that sent it, in order.
    pub fn emitted(&self) -> &[Emitted] {
        &self.emitted
    }

    /// A param's value now.
    pub fn param_value(&self, name: &str) -> Option<Val> {
        let p = self.cur.lang.params.iter().find(|p| p.name == name)?;
        self.cur.program.constant_value(p.decl).cloned()
    }

    /// The records a `last <n>` input dropped (`[port.last]`).
    pub fn dropped(&self, port: &str) -> u64 {
        self.cur
            .lang
            .ports
            .iter()
            .position(|p| p.name == port)
            .map_or(0, |i| self.dropped[i])
    }

    /// What stopped the run (a trap, N015), if anything did.
    pub fn stopped(&self) -> Option<&RunError> {
        self.stopped.as_ref()
    }

    /// The input log as data.
    pub fn log(&self) -> RunLog {
        RunLog {
            program: self.name.clone(),
            seed: self.seed,
            inputs: self.log.iter().map(|l| l.input.clone()).collect(),
        }
    }

    /// One hash per instant that stepped.
    pub fn hashes(&self) -> &[StepHash] {
        &self.hashes
    }

    /// The hash of `init`'s state.
    pub fn init_hash(&self) -> [u8; 32] {
        self.init_hash
    }

    /// What a replay compares.
    pub fn record(&self) -> RunRecord {
        RunRecord {
            log: self.log(),
            pacing: self.pacing,
            catch_up: self.catch_up,
            init: self.init_hash,
            hashes: self.hashes.clone(),
            t: self.t,
            stopped: self.stopped.as_ref().and_then(|e| e.t),
        }
    }
}

pub(super) fn hook_value(
    program: &mut Program,
    hook: &str,
    args: Vec<Val>,
    t: Option<Seconds>,
    what: &str,
) -> Result<Val, RunError> {
    match program.hook(hook, args) {
        Ok(run) => match run.outcome {
            Outcome::Value(v) => Ok(v),
            // Hooks cannot fail (`[settle.hook-shapes]`).
            Outcome::Failed(v) => Err(RunError {
                code: N004,
                message: format!("{what} failed with {}", v.show()),
                t,
            }),
        },
        Err(e) => Err(eval_error(e, t, what)),
    }
}

/// The `Clock` value `clock` gave (`[settle.kit-types]`: `tick(seconds: f64)`, `frame`, `demand`).
pub(super) fn clock_of(ck: &Checked, v: &Val) -> Result<Clock, RunError> {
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

/// sha256 over the state's canonical binary form (bench-rt's `state_hash`).
pub(super) fn hash(ck: &Checked, ty: TyId, v: &Val) -> Result<[u8; 32], RunError> {
    bench_rt::binary::state_hash(ck, ty, v).map_err(|e| refuse(N004, format!("the state does not encode: {e}")))
}
