//! The run of one Program: kit/run's scheduler for a single part (its README, "Invariants"),
//! through bench-eval's hooks. A run is a pure function of the checked program, the Program's
//! name, the seed and the input log.

use crate::codes::*;
use crate::log::{Input, InputKind, RunLog, RunRecord, StepHash};
use crate::ports::{Language, ParamInfo, Port, PortKind, core_record, language_of};
use crate::seconds::Seconds;
use bench_check::{Checked, DeclInfo, TyId, TyKind};
use bench_eval::{Budget, BuildError, Outcome, Program, Rec, RunError as EvalError, val_eq};
use bench_rt::Val;
use std::collections::VecDeque;
use std::rc::Rc;
use wb_base::Value;

mod timeline;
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
}

impl Default for RunOptions {
    /// Seed 0, the default budget, a checkpoint every second (kit/run's default).
    fn default() -> RunOptions {
        RunOptions {
            seed: 0,
            budget: Budget::default(),
            checkpoint_every: Seconds::new(1, 1).unwrap_or(Seconds::MILLI),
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

fn refuse(code: &'static str, message: impl Into<String>) -> RunError {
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

/// A logged input, converted once as it is logged.
#[derive(Clone)]
struct Logged {
    input: Input,
    /// The port or param it goes to, by index.
    target: usize,
    value: Val,
}

/// A running Program.
pub struct Run<'a> {
    ck: &'a Checked,
    program: Program<'a>,
    lang: Language,
    name: String,
    p: Val,
    clock: Clock,
    seed: u32,
    /// The `Rng`'s mulberry32 state: one stream per run (`[decide.rng]`).
    rng: u32,
    state: Val,
    state_ty: TyId,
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
    dropped: Vec<u64>,
    last_instant: Option<Seconds>,
    /// The next tick's index, for a tick or frame clock.
    tick: i64,
    /// On a demand clock, the instant made for records that waited past a max.
    carry_at: Option<Seconds>,
    t: Seconds,
    hashes: Vec<StepHash>,
    emitted: Vec<Emitted>,
    stopped: Option<RunError>,
    checkpoint_every: Seconds,
    /// The first at the start; then one at an instant at least `checkpoint_every` after the last.
    checkpoints: Vec<Checkpoint>,
    /// The later history a keeping rewind holds out of the log.
    later: History,
}

fn eval_error(e: EvalError, t: Option<Seconds>, what: &str) -> RunError {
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
    /// `init` (N015).
    pub fn start(ck: &'a Checked, name: &str, options: RunOptions) -> Result<Run<'a>, RunError> {
        let built = Program::build(ck, options.budget).map_err(|e| match e {
            BuildError::Run(e) => {
                let mut r = eval_error(e, None, "the build");
                r.code = N022;
                r
            }
            BuildError::Problems(ps) => refuse(
                N022,
                format!(
                    "the Program does not build: {}",
                    ps.iter()
                        .map(|p| format!("{} ({})", p.message, p.code))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            ),
        })?;
        let mut program = built.program;
        let Some(p) = program.program_value(name).cloned() else {
            let names = program.programs().join(", ");
            return Err(refuse(
                N009,
                format!("no Program `{name}` in the checked files (they hold: {names})"),
            ));
        };
        if ck.languages.len() > 1 {
            return Err(refuse(
                N022,
                "the checked files hold more than one language; a run plays one",
            ));
        }
        let lang = language_of(ck, &mut program, name)
            .ok_or_else(|| refuse(N009, format!("`{name}` is not a Program of a language")))?;
        let (Some(state_ty), true) = (lang.state_ty, lang.has_init) else {
            return Err(refuse(
                N022,
                format!("`{name}`'s language has no `init`: a Program of data, with nothing to run"),
            ));
        };
        let clock = if lang.has_clock {
            let v = hook_value(&mut program, "clock", vec![p.clone()], None, "`clock`")?;
            clock_of(ck, &v)?
        } else {
            Clock::Demand
        };
        let state = hook_value(&mut program, "init", vec![p.clone()], None, "`init`")?;
        let init_hash = hash(ck, state_ty, &state)?;
        let n = lang.ports.len();
        let mut run = Run {
            ck,
            program,
            name: name.to_string(),
            p,
            clock,
            seed: options.seed,
            rng: options.seed,
            state,
            state_ty,
            init_hash,
            log: Vec::new(),
            pending: Vec::new(),
            queues: vec![VecDeque::new(); n],
            values: vec![None; n],
            read: vec![None; n],
            params_changed: false,
            dropped: vec![0; n],
            last_instant: None,
            tick: 0,
            carry_at: None,
            t: Seconds::ZERO,
            hashes: Vec::new(),
            emitted: Vec::new(),
            stopped: None,
            lang,
            checkpoint_every: options.checkpoint_every,
            checkpoints: Vec::new(),
            later: History::default(),
        };
        run.checkpoints.push(run.snapshot(None));
        Ok(run)
    }

    pub fn clock(&self) -> Clock {
        self.clock
    }

    /// The `step` parameters after the state and the Program, in order.
    pub fn ports(&self) -> &[Port] {
        &self.lang.ports
    }

    /// The top-level params, in file order.
    pub fn params(&self) -> &[ParamInfo] {
        &self.lang.params
    }

    /// Logs an outside input. Refused, the run unchanged: a stamp at or before the last instant
    /// run (N021); a name that is no input of the kind (N011); a value that does not read as the
    /// input's type (N012); a param value that does not fit (N008).
    pub fn input(&mut self, input: Input) -> Result<(), RunError> {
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
        let (target, value) = match input.kind {
            InputKind::Event => self.event_input(&input)?,
            InputKind::Value => self.value_input(&input)?,
            InputKind::Param => self.param_input(&input)?,
        };
        self.log_entry(Logged { input, target, value });
        Ok(())
    }

    /// Appends an accepted input to the log and to what waits, after every input of its stamp.
    fn log_entry(&mut self, logged: Logged) {
        let index = self.log.len();
        let t = logged.input.t;
        self.log.push(logged);
        let at = self.pending.partition_point(|&i| self.log[i].input.t <= t);
        self.pending.insert(at, index);
    }

    fn event_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let by_port = self.lang.ports.iter().position(|p| p.name == input.name);
        let (i, j) = match by_port {
            Some(i)
                if matches!(
                    self.lang.ports[i].kind,
                    PortKind::EventIn { .. } | PortKind::EventLast { .. }
                ) =>
            {
                (i, input.value.clone())
            }
            Some(_) => return Err(self.no_input(input, "event")),
            None => {
                let i = self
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
            .program
            .json_to_val(&self.name, self.lang.ports[i].item, &j)
            .map_err(|e| refuse(N012, format!("the event `{}` does not read: {e}", input.name)))?;
        Ok((i, v))
    }

    fn value_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let i = self
            .lang
            .ports
            .iter()
            .position(|p| p.name == input.name && matches!(p.kind, PortKind::Value { .. }))
            .ok_or_else(|| self.no_input(input, "value"))?;
        let v = self
            .program
            .json_to_val(&self.name, self.lang.ports[i].ty, &input.value)
            .map_err(|e| refuse(N012, format!("the value of `{}` does not read: {e}", input.name)))?;
        Ok((i, v))
    }

    fn param_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let i = self
            .lang
            .params
            .iter()
            .position(|p| p.name == input.name)
            .ok_or_else(|| self.no_input(input, "param"))?;
        let param = &self.lang.params[i];
        let misfit = |why: String| refuse(N008, format!("the param `{}` cannot take {why}", input.name));
        let x = input
            .value
            .as_f64()
            .ok_or_else(|| misfit(format!("{}: it takes a number", wb_base::canonical(&input.value))))?;
        if !x.is_finite() || (param.int && x.fract() != 0.0) {
            return Err(misfit(format!("{x}: it takes a whole number")));
        }
        if let Some((lo, hi)) = param.range
            && !(lo..=hi).contains(&x)
        {
            return Err(misfit(format!("{x}: its range is {lo}...{hi}")));
        }
        let Some(Val::Record(old)) = self.program.constant_value(param.decl) else {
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
            InputKind::Param => self.lang.params.iter().map(|p| p.name.clone()).collect(),
            InputKind::Value => self
                .lang
                .ports
                .iter()
                .filter(|p| matches!(p.kind, PortKind::Value { .. }))
                .map(|p| p.name.clone())
                .collect(),
            InputKind::Event => self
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

    /// The next instant the Program is due at, not run; `None` when none is: a stopped run, a
    /// language with no `step`, or a demand clock with nothing waiting.
    pub fn next_instant(&self) -> Option<Seconds> {
        if self.stopped.is_some() || self.lang.step.is_none() {
            return None;
        }
        match self.clock {
            Clock::Tick(period) => period.times(self.tick),
            Clock::Frame => nominal_frame().times(self.tick),
            Clock::Demand => {
                let input = self.pending.first().map(|&i| self.log[i].input.t);
                match (input, self.carry_at) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                }
            }
        }
    }

    /// Runs the next instant, however far ahead: its stamp, or `None` when no instant is due. An
    /// input the later history holds makes an instant on a demand clock, as it did before.
    pub fn step(&mut self) -> Result<Option<Seconds>, RunError> {
        let held = match self.clock {
            Clock::Demand if self.stopped.is_none() && self.lang.step.is_some() => self.later.first(),
            _ => None,
        };
        let next = match (self.next_instant(), held) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let Some(t) = next else {
            return Ok(None);
        };
        self.release(t);
        self.instant(t)?;
        Ok(Some(t))
    }

    /// Runs every instant at or before `t`, and stands at `t`. However a run is chunked into
    /// calls, it runs the same instants with the same inputs.
    pub fn run_until(&mut self, t: Seconds) -> Result<(), RunError> {
        self.release(t);
        while let Some(next) = self.next_instant()
            && next <= t
        {
            self.instant(next)?;
        }
        self.t = self.t.max(t);
        Ok(())
    }

    fn instant(&mut self, t: Seconds) -> Result<(), RunError> {
        // The inputs stamped by `t` apply first, in stamp order, then log order.
        let due = self.pending.partition_point(|&i| self.log[i].input.t <= t);
        let applied: Vec<usize> = self.pending.drain(..due).collect();
        for &i in &applied {
            let (target, value, kind, stamp) = {
                let l = &self.log[i];
                (l.target, l.value.clone(), l.input.kind, l.input.t)
            };
            match kind {
                InputKind::Event => self.queues[target].push_back((stamp, value)),
                InputKind::Value => self.values[target] = Some(value),
                InputKind::Param => {
                    let decl = self.lang.params[target].decl;
                    self.program.set_param(decl, value);
                    self.params_changed = true;
                }
            }
        }
        self.t = self.t.max(t);
        self.last_instant = Some(t);
        if matches!(self.clock, Clock::Tick(_) | Clock::Frame) {
            self.tick += 1;
        }
        if self.carry_at.is_some_and(|c| c <= t) {
            self.carry_at = None;
        }
        if self.clock != Clock::Demand || self.woken(t) {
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
        let mut args = vec![self.state.clone(), self.p.clone()];
        for (i, port) in self.lang.ports.iter().enumerate() {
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
                    (None, Some(d)) => match self.program.default_value(d.decl, d.expr) {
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
                PortKind::Time => record_of(self.ck, port.ty, vec![Val::F64(t.as_f64()), Val::F64(dt)]),
                PortKind::Rng => record_of(self.ck, port.ty, vec![Val::Int(i64::from(self.rng))]),
            };
            args.push(arg);
        }
        self.read = self.values.clone();
        self.params_changed = false;
        let run = match self.program.hook("step", args) {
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
        for port in &self.lang.ports {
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
        let h = hash(self.ck, self.state_ty, &self.state).map_err(|mut e| {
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
        let waiting = self.lang.ports.iter().enumerate().any(|(i, p)| {
            // A `max 0` port takes nothing, so a later step would not help it.
            matches!(p.kind, PortKind::EventIn { max, .. } if max > 0)
                && self.queues[i].front().is_some_and(|(s, _)| *s <= t)
        });
        if self.clock == Clock::Demand && waiting {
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
        bench_eval::json::val_to_json(self.ck, self.state_ty, &self.state).unwrap_or(Value::Null)
    }

    /// The `text` hook on the state now (`[lang.text]`); empty when the language has none.
    pub fn text(&mut self) -> Result<String, RunError> {
        if !self.lang.has_text {
            return Ok(String::new());
        }
        let v = hook_value(
            &mut self.program,
            "text",
            vec![self.state.clone(), self.p.clone()],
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
        self.lang
            .outputs
            .iter()
            .map(|(n, i)| (n.clone(), r.field(self.ck, *i)))
            .collect()
    }

    /// One value output as JSON.
    pub fn output_json(&self, name: &str) -> Option<Value> {
        let (_, i) = self.lang.outputs.iter().find(|(n, _)| n == name)?;
        let Val::Record(r) = &self.state else {
            return None;
        };
        let TyKind::Record(d) = self.ck.types.kind(self.state_ty) else {
            return None;
        };
        let Some(DeclInfo::Record { fields }) = self.ck.decl(*d) else {
            return None;
        };
        bench_eval::json::val_to_json(self.ck, fields[*i].ty, &r.field(self.ck, *i)).ok()
    }

    /// Every record the event outputs sent, with the instant that sent it, in order.
    pub fn emitted(&self) -> &[Emitted] {
        &self.emitted
    }

    /// A param's value now.
    pub fn param_value(&self, name: &str) -> Option<Val> {
        let p = self.lang.params.iter().find(|p| p.name == name)?;
        self.program.constant_value(p.decl).cloned()
    }

    /// The records a `last <n>` input dropped (`[port.last]`).
    pub fn dropped(&self, port: &str) -> u64 {
        self.lang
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
            init: self.init_hash,
            hashes: self.hashes.clone(),
            t: self.t,
            stopped: self.stopped.as_ref().and_then(|e| e.t),
        }
    }
}

fn hook_value(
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
fn clock_of(ck: &Checked, v: &Val) -> Result<Clock, RunError> {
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
fn hash(ck: &Checked, ty: TyId, v: &Val) -> Result<[u8; 32], RunError> {
    bench_rt::binary::state_hash(ck, ty, v).map_err(|e| refuse(N004, format!("the state does not encode: {e}")))
}
