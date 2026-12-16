//! The composed run: a workbench's parts on one time (the retired JS run module's scheduler for a composition, leaf
//! `8PaaPx`). It reads the composed record wb-workbench's check planned (`crate::composed`), runs each
//! part as a `Run` of its own `let` (`[wb.part-let]`), and carries what crosses each wire between
//! them. A run is a pure function of the checked files, the record, the seed and the log.
//!
//! - **One time.** The next instant is the earliest any part is due at; within it the parts step in
//!   the record's wire order (`[wb.order]`). There is an instant at 0 at which every part steps once
//!   (`[wb.instant-zero]`); a part's own run alone keeps none.
//! - **What crosses a wire** is the producer's JSON (bench-rt's form) renamed, converted along its
//!   frames and given the wire's constants (`carry`), then logged into the consumer's run, whose own
//!   reader checks it, a name field against the consumer's declared names included
//!   (`[wb.name-on-arrival]`). One the consumer refuses is dropped with a note.
//! - **When it crosses.** An undelayed wire delivers at the instant that sent it, to a consumer that
//!   steps after its producer. A delayed wire, and a param wire, deliver after the instant: at a
//!   millisecond later, or at a clocked part's next instant when that comes sooner.
//! - **A rebuild's outputs cross as an input's do.** A part an edit or a param built again sends what
//!   changed, stepped or not, so its readers do not wait for the next input.
//! - **Held until the consumer runs.** Deliveries wait in the composed run until the consumer is due
//!   (a demand consumer is due at any delivery), so a wire's overflow policy sees what one step takes.

mod carry;
mod drive;
mod effects;
mod flow;
mod input;
mod plan;
mod rebuild;
mod record;
mod replay;
mod timeline;

pub use rebuild::Taken;
pub use record::{InstantHash, RecordVersion, WORKBENCH_RECORD_FORMAT, WorkbenchRecord};
pub use replay::{
    Compose, PartStepDifference, WorkbenchInterval, WorkbenchReplay, bisect_workbench, replay_workbench,
    replay_workbench_source, replay_workbench_start, replay_workbench_start_source,
};

use crate::codes::*;
use crate::composed::{Composed, ConvRec, SetRec};
use crate::first::FirstStates;
use crate::log::Input;
use crate::ports::PortKind;
use crate::run::{Clock, Note, Pacing, Run, RunError, RunOptions, refuse};
use crate::seconds::Seconds;
use crate::source::Source;
use bench_check::{Checked, TyId};
use plan::Plan;
use std::rc::Rc;
use timeline::{Checkpoint, History};
use wb_base::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overflow {
    KeepLast,
    KeepFirst,
}

/// A port wire, read off the record.
#[derive(Clone)]
struct WirePlan {
    from: usize,
    port: String,
    to: usize,
    /// The consumer input as a log addresses it: `<input>`, a union port's `<case>`, `<port>.<name>`.
    address: String,
    event: bool,
    delay: bool,
    overflow: Option<Overflow>,
    renames: Vec<(String, String)>,
    conversions: Vec<ConvRec>,
    sets: Vec<SetRec>,
    text: String,
}

/// A param wire: an output into a slider, and the parts that read the slider.
#[derive(Clone)]
struct ParamPlan {
    from: usize,
    port: String,
    slider: String,
    readers: Vec<usize>,
}

/// What waits for its consumer: the input as the consumer's run takes it, and the wire it came on.
#[derive(Clone)]
struct Delivery {
    input: Input,
    wire: Option<usize>,
}

/// A workbench, running.
pub struct WorkbenchRun<'a> {
    /// The plan in force: the composed record and what a run reads off it. A rebuild in place puts
    /// another in force at its stamp.
    plan: Rc<Plan>,
    /// The text of `plan`, made whole for `edited` to lend (a plan holds it shared, perhaps as a patch).
    edited_text: Option<String>,
    /// Every plan a rebuild in the log, the later history or a checkpoint stands on.
    plans: Vec<Rc<Plan>>,
    /// Rebuilds logged and not yet in force: their stamp and plan, in stamp order.
    switches: Vec<(Seconds, Rc<Plan>)>,
    seed: u32,
    pacing: Pacing,
    catch_up: Seconds,
    checkpoint_every: Seconds,
    parts: Vec<Run<'a>>,
    names: Vec<String>,
    log: Vec<Input>,
    /// The logged frames' stamps, sorted.
    frames: Vec<Seconds>,
    jumps: u64,
    /// The run's own checkpoints, and each part's: the workbench's one byte budget
    /// (`CHECKPOINT_BUDGET`) divided between them, so what the whole workbench holds stays
    /// under it (a leaf `kYkKWX`).
    checkpoints: Vec<Checkpoint>,
    checkpoint_budget: usize,
    /// The checkpoints' states' sizes added up, the estimate the budget is checked against.
    budget_sum: usize,
    later: History,
    /// Per part: what the wires deliver to it, in the order sent.
    pending: Vec<Vec<Delivery>>,
    /// Per wire: the last value a value wire sent.
    last_sent: Vec<Option<Value>>,
    /// Per param wire: the last value it set.
    param_sent: Vec<Option<f64>>,
    /// Per part: how many of its emitted records the wires have read.
    emitted_seen: Vec<usize>,
    /// Per wire: records its overflow policy dropped.
    overflowed: Vec<u64>,
    init: Vec<[u8; 32]>,
    hash_every: crate::log::HashEvery,
    hashes: Vec<InstantHash>,
    /// Parallel to `hashes`: for each part that stepped in the instant, which of its own steps it was. An instant's
    /// hash that was not kept when it was made is read from the part later (`record`), once the part has kept it.
    hash_steps: Vec<Vec<usize>>,
    notes: Vec<Note>,
    stops: Vec<Option<RunError>>,
    last_instant: Option<Seconds>,
    t: Seconds,
    /// Whether a rebuilt part's outputs cross at its rebuild. False only in the replay of a record made
    /// without it, whose readers stepped at the next input.
    crosses_rebuilds: bool,
    /// What the host has been asked to do (`effects.rs`).
    effects: crate::effects::Effects,
}

/// Splits `<part>.<word>.<rest>`.
fn handle<'s>(text: &'s str, word: &str) -> Option<(&'s str, &'s str)> {
    let (part, rest) = text.split_once('.')?;
    let rest = rest.strip_prefix(word)?.strip_prefix('.')?;
    Some((part, rest))
}

/// Each part's own `Rng` stream: the run's seed mixed with the part's name (FNV-1a), so two parts of
/// one Program draw apart and a part keeps its stream whatever the order of `.part`.
fn part_seed(seed: u32, name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    seed ^ h
}

/// What the input `address` of `run` takes a step.
fn cap_of(run: &Run, address: &str) -> usize {
    for p in run.ports() {
        match &p.kind {
            PortKind::EventIn { max, cases, case_max } => {
                if p.name == address {
                    return *max;
                }
                if let Some(c) = cases.as_ref().and_then(|cs| cs.iter().position(|c| c == address)) {
                    return case_max.get(c).copied().flatten().unwrap_or(*max).min(*max);
                }
            }
            PortKind::EventLast { last } if p.name == address => return *last,
            PortKind::EventEach { limit, .. } if address.split_once('.').is_some_and(|(port, _)| port == p.name) => {
                return *limit;
            }
            _ => {}
        }
    }
    usize::MAX
}

impl<'a> WorkbenchRun<'a> {
    /// Starts every part of `composed` (each built from `ck` by its `let`, its clock read, its `init`
    /// run) and plans its wires. The record's clock decides the pacing: `.none` plays demand parts
    /// only (T is no time), `.display` runs headless on the nominal grid, or on the display's frames
    /// when `options.pacing` is `Display` (the `Driver` gives them). Refused: a part that does not
    /// start (its run's code, the part named). A run started so cannot rebuild from text (N024); see
    /// `start_source`.
    pub fn start(ck: &'a Checked, composed: &Composed, options: RunOptions<'a>) -> Result<WorkbenchRun<'a>, RunError> {
        WorkbenchRun::start_from(ck, composed, &FirstStates::default(), options)
    }

    /// `start`, each part starting on its state in `first` (the composition's of `ck`, wb-workbench's
    /// `Composition::first`) instead of evaluating its `init` again, as `start_source_from` does.
    pub fn start_from(
        ck: &'a Checked,
        composed: &Composed,
        first: &FirstStates,
        options: RunOptions<'a>,
    ) -> Result<WorkbenchRun<'a>, RunError> {
        WorkbenchRun::begin(composed, options, |name, opts| {
            Run::start_from(ck, name, first.get(name), opts)
        })
    }

    /// Starts a run that can rebuild from text: each part is started from `source`'s entry text (the
    /// workbench file) through its provider, so each checks the text itself. `composed` is that
    /// text's record, which the caller checked and composed (wb-workbench's `compose`).
    pub fn start_source(
        source: &Source<'a>,
        composed: &Composed,
        options: RunOptions<'a>,
    ) -> Result<WorkbenchRun<'a>, RunError> {
        WorkbenchRun::start_source_from(source, composed, &FirstStates::default(), options)
    }

    /// `start_source`, each part starting on its state in `first` (the composition's, wb-workbench's
    /// `Composition::first`, made on the same text) instead of evaluating its `init` again: an open evaluates
    /// each `init` once. A part with none there, or one made on other files or under another budget, evaluates
    /// its own.
    pub fn start_source_from(
        source: &Source<'a>,
        composed: &Composed,
        first: &FirstStates,
        options: RunOptions<'a>,
    ) -> Result<WorkbenchRun<'a>, RunError> {
        // every part is built from the whole text: one check serves them all
        let shared = crate::run::SharedCheck::default();
        let parts: Vec<String> = composed.parts.iter().map(|p| p.name.clone()).collect();
        WorkbenchRun::begin(composed, options, |name, opts| {
            // each part's build keys on its own package's files, so an edit of another package leaves it be
            let scoped = composed
                .parts
                .iter()
                .find(|p| p.name == name)
                .map_or_else(|| source.clone(), |p| source.part_of(&p.package, &parts));
            Run::start_shared(&scoped, name, first.get(name), &shared, opts)
        })
    }

    fn begin(
        composed: &Composed,
        options: RunOptions<'a>,
        start_part: impl Fn(&str, RunOptions<'a>) -> Result<Run<'a>, RunError>,
    ) -> Result<WorkbenchRun<'a>, RunError> {
        let pacing = match (composed.clock.as_str(), options.pacing) {
            ("none", _) => Pacing::None,
            (_, Pacing::Display) => Pacing::Display,
            _ => Pacing::Nominal,
        };
        let names: Vec<String> = composed.parts.iter().map(|p| p.name.clone()).collect();
        // one budget for the whole workbench: the parts and the run itself each get an equal share
        let share = crate::run::CHECKPOINT_BUDGET / (names.len() + 1);
        let mut parts = Vec::new();
        for name in &names {
            let opts = RunOptions {
                seed: part_seed(options.seed, name),
                pacing,
                ..options
            };
            let mut run = start_part(name, opts).map_err(|e| RunError {
                message: format!("part `{name}`: {}", e.message),
                ..e
            })?;
            run.wake_at_zero();
            run.set_checkpoint_budget(share);
            parts.push(run);
        }
        // [wb.audio]: a run with sound is paced by the device's pulls, and no display frame is logged for a
        // pull, so a frame-clocked part steps at the nominal grid's points as T passes instead of waiting
        // for frame inputs a paced run never sends.
        if parts.iter().any(|p| p.audio_format().is_some()) {
            for part in &mut parts {
                if part.clock() == Clock::Frame {
                    part.pace_frames_nominal();
                }
            }
        }
        let plan = Rc::new(Plan::build(composed, None, &names, None)?);
        for (p, part) in parts.iter_mut().enumerate() {
            let wired = plan.wires.iter().filter(|w| w.to == p);
            part.set_wired(wired.map(|w| (w.address.clone(), w.text.clone())).collect());
        }
        let n = parts.len();
        let mut run = WorkbenchRun {
            plans: vec![plan.clone()],
            switches: Vec::new(),
            seed: options.seed,
            pacing,
            catch_up: options.catch_up,
            checkpoint_every: options.checkpoint_every,
            init: parts.iter().map(Run::init_hash).collect(),
            parts,
            names,
            last_sent: vec![None; plan.wires.len()],
            overflowed: vec![0; plan.wires.len()],
            param_sent: vec![None; plan.params.len()],
            plan,
            edited_text: None,
            log: Vec::new(),
            frames: Vec::new(),
            jumps: 0,
            checkpoints: Vec::new(),
            checkpoint_budget: share,
            budget_sum: 0,
            later: History::default(),
            pending: (0..n).map(|_| Vec::new()).collect(),
            emitted_seen: vec![0; n],
            hash_every: options.hash_every,
            hashes: Vec::new(),
            hash_steps: Vec::new(),
            notes: Vec::new(),
            stops: vec![None; n],
            last_instant: None,
            t: Seconds::ZERO,
            crosses_rebuilds: true,
            effects: Default::default(),
        };
        // A value wire carries the producer's `init` output from the start: a consumer that steps
        // before its producer at 0 (across a delayed wire) reads it.
        for w in 0..run.plan.wires.len() {
            if !run.plan.wires[w].event {
                run.send_value(w, Seconds::ZERO);
            }
        }
        let first = run.snapshot(None);
        run.budget_sum = first.bytes;
        run.checkpoints.push(first);
        Ok(run)
    }

    /// The output port `port` of part `from`'s event record type, in the build in force.
    fn item_of(&self, from: usize, port: &str) -> Option<TyId> {
        self.parts[from]
            .ports()
            .iter()
            .find(|p| p.name == port && matches!(p.kind, PortKind::EventOut { .. }))
            .map(|p| p.item)
    }

    /// The next instant some part is due at, not run; `None` when none is.
    pub fn next_instant(&self) -> Option<Seconds> {
        let mut next: Option<Seconds> = None;
        let mut at = |t: Seconds| next = Some(next.map_or(t, |n: Seconds| n.min(t)));
        for (i, run) in self.parts.iter().enumerate() {
            if let Some(t) = run.next_instant() {
                at(t);
            }
            if run.clock() == Clock::Demand
                && run.stopped().is_none()
                && let Some(t) = self.pending[i].iter().map(|d| d.input.t).min()
            {
                at(t);
            }
        }
        next
    }

    /// Runs the next instant, however far ahead: its stamp, or `None` when none is due. An input the
    /// later history holds makes an instant too.
    pub fn step(&mut self) -> Option<Seconds> {
        let held = self.later.first();
        let next = match (self.next_instant(), held) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let t = next?;
        let from = self.t;
        self.release(t, true);
        self.instant(t);
        self.t = self.t.max(t);
        self.moved(from);
        Some(t)
    }

    /// Runs every instant at or before `t` and stands at `t`. A part that traps stops (its error is
    /// in `stopped`); the others go on, so this does not fail. However a run is chunked into calls,
    /// it runs the same instants with the same inputs.
    pub fn run_until(&mut self, t: Seconds) {
        self.release(t, true);
        self.log_frames_to(t);
        self.run_logged_until(t);
    }

    /// Runs every instant at or before `t` that the log gives, logging no frame of its own: what a
    /// replay plays, since the record holds the frames the run logged.
    pub(super) fn run_logged_until(&mut self, t: Seconds) {
        let from = self.t;
        while let Some(next) = self.next_instant()
            && next <= t
        {
            self.instant(next);
        }
        self.t = self.t.max(t);
        self.moved(from);
    }

    pub(super) fn moved(&mut self, from: Seconds) {
        if self.t != from {
            self.jumps += 1;
        }
    }

    /// The parts, in the order `.part` lists them.
    pub fn part_names(&self) -> &[String] {
        &self.names
    }

    /// A part's own run: its state, outputs, params, emitted records and hashes.
    pub fn part(&self, name: &str) -> Option<&Run<'a>> {
        self.names.iter().position(|n| n == name).map(|i| &self.parts[i])
    }

    /// A part's state as JSON.
    pub fn state_json(&self, part: &str) -> Option<Value> {
        self.part(part).map(Run::state_json)
    }

    /// A part's `text` hook on its state now.
    pub fn text(&mut self, part: &str) -> Result<String, RunError> {
        let i = self
            .names
            .iter()
            .position(|n| n == part)
            .ok_or_else(|| refuse(N009, format!("no part `{part}`")))?;
        self.parts[i].text()
    }

    /// A slider's value as part `part` reads it now.
    pub fn param_value(&self, part: &str, slider: &str) -> Option<f64> {
        let v = self.part(part)?.param_value(slider)?;
        match &v {
            bench_rt::Val::Record(r) => r.fields.first().map(bench_rt::Val::as_f64),
            _ => None,
        }
    }

    /// Records the overflow policy of the wire at `wire` (its index in the record) dropped.
    pub fn overflowed(&self, wire: usize) -> u64 {
        self.overflowed.get(wire).copied().unwrap_or(0)
    }

    /// Each part's `init` hash, in `.part` order.
    pub fn init_hashes(&self) -> Vec<(String, [u8; 32])> {
        self.names.iter().cloned().zip(self.init.iter().copied()).collect()
    }

    /// One entry per instant at which a part stepped, with the hashes known as it ran (a part's hash that a checkpoint,
    /// a rebuild or a stop keeps later is in `record()`'s).
    pub fn hashes(&self) -> &[InstantHash] {
        &self.hashes
    }

    /// How the parts hash (`HashEvery`).
    pub fn hash_every(&self) -> crate::log::HashEvery {
        self.hash_every
    }

    /// Makes each part hash exactly the steps `instants` marks for it (a replay's, from a record that kept hashes at
    /// some steps only).
    pub(crate) fn set_hash_plan_from(&mut self, instants: &[InstantHash]) {
        for (i, name) in self.names.iter().enumerate() {
            let plan = instants
                .iter()
                .flat_map(|x| x.parts.iter())
                .filter(|(p, _)| p == name)
                .map(|(_, h)| h.is_some())
                .collect();
            self.parts[i].set_hash_plan(plan);
        }
    }

    /// The instants with every hash a part has kept by now filled in, the last step of each part hashed from its state.
    fn sealed_instants(&self) -> Vec<InstantHash> {
        let mut out = self.hashes.clone();
        if out.iter().all(|x| x.parts.iter().all(|(_, h)| h.is_some())) {
            return out;
        }
        let sealed: Vec<_> = self.parts.iter().map(Run::sealed_hashes).collect();
        for (x, steps) in out.iter_mut().zip(&self.hash_steps) {
            for ((name, h), &k) in x.parts.iter_mut().zip(steps) {
                if h.is_none()
                    && let Some(i) = self.names.iter().position(|n| n == name)
                {
                    *h = sealed[i].get(k).and_then(|s| s.hash);
                }
            }
        }
        out
    }

    /// What the run noted and went on from: a wire's delivery its consumer refused (N012 for a
    /// name the consumer did not declare), and an outside input a part dropped as it applied (a
    /// build that no longer reads it, a wire that feeds it: the part's code, the part named).
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The parts a trap stopped, with what stopped each.
    pub fn stopped(&self) -> Vec<(String, RunError)> {
        self.names
            .iter()
            .zip(&self.stops)
            .filter_map(|(n, e)| e.clone().map(|e| (n.clone(), e)))
            .collect()
    }

    /// The outside inputs, in the order logged.
    pub fn log(&self) -> &[Input] {
        &self.log
    }

    /// Puts the logged input at `at` in `phase` (the host that logged it knows whether it was a gesture's
    /// preview); false when the log has no such entry. The parts' own copies are not read for it.
    pub fn set_phase(&mut self, at: usize, phase: crate::log::Phase) -> bool {
        self.log.get_mut(at).map(|i| i.phase = phase).is_some()
    }

    /// Puts the last rebuild in the log in `phase`, whatever was logged after it (a frame); false when there is none.
    pub fn set_last_rebuild_phase(&mut self, phase: crate::log::Phase) -> bool {
        match self.log.iter().rposition(|i| i.kind == crate::log::InputKind::Rebuild) {
            Some(at) => self.set_phase(at, phase),
            None => false,
        }
    }

    /// Where the run stands.
    pub fn t(&self) -> Seconds {
        self.t
    }

    /// What a replay compares.
    pub fn record(&self) -> WorkbenchRecord {
        WorkbenchRecord {
            workbench: self.plan.composed.workbench.clone(),
            seed: self.seed,
            pacing: self.pacing,
            inputs: self.log.clone(),
            init: self.init_hashes(),
            hash_every: self.hash_every,
            instants: self.sealed_instants(),
            stopped: self
                .names
                .iter()
                .zip(&self.stops)
                .filter_map(|(n, e)| e.as_ref().and_then(|e| e.t).map(|t| (n.clone(), t)))
                .collect(),
            t: self.t,
            params: Some(
                self.names
                    .iter()
                    .zip(&self.parts)
                    .map(|(n, p)| (n.clone(), p.start_params().clone()))
                    .collect(),
            ),
            // the run holds its versions' sources, not their texts: the host that made them fills these
            versions: Vec::new(),
            // a run that never rebuilt ran the same either way, and writes the record it always did
            rebuild_crossing: self.crosses_rebuilds
                && (self.log.iter().any(|i| i.kind == crate::log::InputKind::Rebuild)
                    || self.parts.iter().any(|p| !p.rebuild_inits().is_empty())),
        }
    }
}
