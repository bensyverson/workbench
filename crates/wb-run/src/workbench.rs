//! The composed run: a workbench's parts on one time (kit/run's scheduler for a composition, leaf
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
//! - **Held until the consumer runs.** Deliveries wait in the composed run until the consumer is due
//!   (a demand consumer is due at any delivery), so a wire's overflow policy sees what one step takes.

mod carry;
mod flow;
mod input;
mod record;
mod replay;

pub use record::{InstantHash, WORKBENCH_RECORD_FORMAT, WorkbenchRecord};
pub use replay::{WorkbenchReplay, replay_workbench};

use crate::codes::*;
use crate::composed::{Composed, ConvRec, SetRec};
use crate::log::Input;
use crate::ports::PortKind;
use crate::run::{Clock, Note, Pacing, Run, RunError, RunOptions, refuse};
use crate::seconds::Seconds;
use bench_check::{Checked, TyId};
use wb_base::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overflow {
    KeepLast,
    KeepFirst,
}

/// A port wire, read off the record.
struct WirePlan {
    from: usize,
    port: String,
    to: usize,
    /// The consumer input as a log addresses it: `<input>`, a union port's `<case>`, `<port>.<name>`.
    address: String,
    event: bool,
    delay: bool,
    overflow: Option<Overflow>,
    /// What the consumer input takes a step: the bound an overflow policy keeps.
    cap: usize,
    /// The producer's event output record type.
    item: Option<TyId>,
    renames: Vec<(String, String)>,
    conversions: Vec<ConvRec>,
    sets: Vec<SetRec>,
    text: String,
}

/// A param wire: an output into a slider, and the parts that read the slider.
struct ParamPlan {
    from: usize,
    port: String,
    slider: String,
    readers: Vec<usize>,
}

/// What waits for its consumer: the input as the consumer's run takes it, and the wire it came on.
struct Delivery {
    input: Input,
    wire: Option<usize>,
}

/// A workbench, running.
pub struct WorkbenchRun<'a> {
    ck: &'a Checked,
    composed: Composed,
    seed: u32,
    pacing: Pacing,
    parts: Vec<Run<'a>>,
    names: Vec<String>,
    order: Vec<usize>,
    wires: Vec<WirePlan>,
    params: Vec<ParamPlan>,
    log: Vec<Input>,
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
    hashes: Vec<InstantHash>,
    notes: Vec<Note>,
    stops: Vec<Option<RunError>>,
    last_instant: Option<Seconds>,
    t: Seconds,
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
    /// only, `.display` runs headless on the nominal grid. Refused: a part that does not start
    /// (its run's code, the part named), a display-driven run (N022: not built).
    pub fn start(ck: &'a Checked, composed: &Composed, options: RunOptions<'a>) -> Result<WorkbenchRun<'a>, RunError> {
        let pacing = match (composed.clock.as_str(), options.pacing) {
            ("none", _) => Pacing::None,
            (_, Pacing::Display) => {
                return Err(refuse(
                    N022,
                    "a workbench run on display frames is not built: run it headless (`Pacing::Nominal`)",
                ));
            }
            _ => Pacing::Nominal,
        };
        let names: Vec<String> = composed.parts.iter().map(|p| p.name.clone()).collect();
        let mut parts = Vec::new();
        for name in &names {
            let opts = RunOptions {
                seed: part_seed(options.seed, name),
                pacing,
                ..options
            };
            let mut run = Run::start(ck, name, opts).map_err(|e| RunError {
                message: format!("part `{name}`: {}", e.message),
                ..e
            })?;
            run.wake_at_zero();
            parts.push(run);
        }
        let index = |n: &str| names.iter().position(|x| x == n);
        let order = composed.order.iter().filter_map(|n| index(n)).collect();
        let mut wires = Vec::new();
        for w in &composed.wires {
            let (Some((from, port)), Some((to, address))) = (handle(&w.from, "out"), handle(&w.to, "in")) else {
                return Err(refuse(
                    N022,
                    format!("the wire `{} -> {}` names no ports", w.from, w.to),
                ));
            };
            let (Some(from), Some(to)) = (index(from), index(to)) else {
                return Err(refuse(
                    N022,
                    format!("the wire `{} -> {}` names no parts", w.from, w.to),
                ));
            };
            let item = parts[from]
                .ports()
                .iter()
                .find(|p| p.name == port && matches!(p.kind, PortKind::EventOut { .. }))
                .map(|p| p.item);
            wires.push(WirePlan {
                from,
                port: port.to_string(),
                to,
                address: address.to_string(),
                event: w.kind == "event",
                delay: w.delay,
                overflow: match w.overflow.as_deref() {
                    Some("keepLast") => Some(Overflow::KeepLast),
                    Some("keepFirst") => Some(Overflow::KeepFirst),
                    _ => None,
                },
                cap: cap_of(&parts[to], address),
                item,
                renames: w.renames.clone(),
                conversions: w.conversions.clone(),
                sets: w.sets.clone(),
                text: format!("{} -> {}", w.from, w.to),
            });
        }
        let mut params = Vec::new();
        for w in &composed.param_wires {
            let Some((from, port)) = handle(&w.from, "out") else {
                return Err(refuse(
                    N022,
                    format!("the param wire from `{}` names no output", w.from),
                ));
            };
            let readers = composed
                .params
                .iter()
                .find(|p| p.name == w.param)
                .map(|p| p.read_by.iter().filter_map(|n| index(n)).collect())
                .unwrap_or_default();
            params.push(ParamPlan {
                from: index(from).ok_or_else(|| refuse(N022, format!("no part `{from}`")))?,
                port: port.to_string(),
                slider: w.param.clone(),
                readers,
            });
        }
        let n = parts.len();
        let mut run = WorkbenchRun {
            ck,
            composed: composed.clone(),
            seed: options.seed,
            pacing,
            init: parts.iter().map(Run::init_hash).collect(),
            parts,
            names,
            order,
            last_sent: vec![None; wires.len()],
            overflowed: vec![0; wires.len()],
            param_sent: vec![None; params.len()],
            wires,
            params,
            log: Vec::new(),
            pending: (0..n).map(|_| Vec::new()).collect(),
            emitted_seen: vec![0; n],
            hashes: Vec::new(),
            notes: Vec::new(),
            stops: vec![None; n],
            last_instant: None,
            t: Seconds::ZERO,
        };
        // A value wire carries the producer's `init` output from the start: a consumer that steps
        // before its producer at 0 (across a delayed wire) reads it.
        for w in 0..run.wires.len() {
            if !run.wires[w].event {
                run.send_value(w, Seconds::ZERO);
            }
        }
        Ok(run)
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

    /// Runs the next instant, however far ahead: its stamp, or `None` when none is due.
    pub fn step(&mut self) -> Option<Seconds> {
        let t = self.next_instant()?;
        self.instant(t);
        self.t = self.t.max(t);
        Some(t)
    }

    /// Runs every instant at or before `t` and stands at `t`. A part that traps stops (its error is
    /// in `stopped`); the others go on, so this does not fail.
    pub fn run_until(&mut self, t: Seconds) {
        while let Some(next) = self.next_instant()
            && next <= t
        {
            self.instant(next);
        }
        self.t = self.t.max(t);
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

    /// One entry per instant at which a part stepped.
    pub fn hashes(&self) -> &[InstantHash] {
        &self.hashes
    }

    /// What the run noted and went on from: a wire's delivery its consumer refused (N012 for a
    /// name the consumer did not declare).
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

    /// Where the run stands.
    pub fn t(&self) -> Seconds {
        self.t
    }

    /// What a replay compares.
    pub fn record(&self) -> WorkbenchRecord {
        WorkbenchRecord {
            workbench: self.composed.workbench.clone(),
            seed: self.seed,
            pacing: self.pacing,
            inputs: self.log.clone(),
            init: self.init_hashes(),
            instants: self.hashes.clone(),
            stopped: self
                .names
                .iter()
                .zip(&self.stops)
                .filter_map(|(n, e)| e.as_ref().and_then(|e| e.t).map(|t| (n.clone(), t)))
                .collect(),
            t: self.t,
        }
    }
}
