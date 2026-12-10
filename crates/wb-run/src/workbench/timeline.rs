//! The composed run's timeline (the retired JS run module's "Checkpoints" and "The later history", over a composition):
//! checkpoints of the composed run between instants, a rewind to an instant from the nearest, and
//! the later history a keeping rewind holds out of the log.
//!
//! A part's own run keeps its log and its checkpoints; the composed run keeps the outside inputs
//! (its log) and what the wires hold between parts. A rewind puts each part back to the instant of
//! the checkpoint (`Run::rewind` dropping, `Run::rewind_to_start` for the start's), restores what
//! the composed run holds, and logs the outside inputs stamped after it into the parts again; the
//! wires' deliveries are made again as the instants run, so a rewind followed by the same inputs
//! reaches the same hashes.

use super::plan::Plan;
use super::{Delivery, WorkbenchRun};
use crate::log::Input;
use crate::run::{Later, Pacing, RunError};
use crate::seconds::Seconds;
use std::rc::Rc;
use wb_base::Value;

/// The composed run just after an instant (or at the start, `at` none).
pub(super) struct Checkpoint {
    at: Option<Seconds>,
    plan: Rc<Plan>,
    pending: Vec<Vec<Delivery>>,
    last_sent: Vec<Option<Value>>,
    param_sent: Vec<Option<f64>>,
    emitted_seen: Vec<usize>,
    overflowed: Vec<u64>,
    hashes: usize,
    notes: usize,
    stops: Vec<Option<RunError>>,
    last_instant: Option<Seconds>,
}

impl Checkpoint {
    pub(super) fn stands_on(&self, plan: &Rc<Plan>) -> bool {
        Rc::ptr_eq(&self.plan, plan)
    }
}

/// The later history: held inputs in stamp order (log order within a stamp) and the T it lasts to.
#[derive(Default)]
pub(super) struct History {
    held: Vec<Input>,
    top: Option<Seconds>,
}

impl History {
    pub(super) fn inputs(&self) -> impl Iterator<Item = &Input> {
        self.held.iter()
    }

    /// The stamp of the first held input.
    pub(super) fn first(&self) -> Option<Seconds> {
        self.held.first().map(|i| i.t)
    }
}

impl<'a> WorkbenchRun<'a> {
    pub(super) fn snapshot(&self, at: Option<Seconds>) -> Checkpoint {
        Checkpoint {
            at,
            plan: self.plan.clone(),
            pending: self.pending.clone(),
            last_sent: self.last_sent.clone(),
            param_sent: self.param_sent.clone(),
            emitted_seen: self.emitted_seen.clone(),
            overflowed: self.overflowed.clone(),
            hashes: self.hashes.len(),
            notes: self.notes.len(),
            stops: self.stops.clone(),
            last_instant: self.last_instant,
        }
    }

    /// Takes a checkpoint after the instant `t` when it is `checkpoint_every` past the last one. A
    /// run with no clock keeps only the start's.
    pub(super) fn checkpoint_at(&mut self, t: Seconds) {
        if self.pacing == Pacing::None {
            return;
        }
        let due = match self.checkpoints.last().and_then(|c| c.at) {
            None => true,
            Some(last) => last.plus(self.checkpoint_every).is_none_or(|next| next <= t),
        };
        if due {
            let cp = self.snapshot(Some(t));
            self.checkpoints.push(cp);
        }
    }

    /// The instant each checkpoint stands at, in order; `None` for the one at the start.
    pub fn checkpoints(&self) -> Vec<Option<Seconds>> {
        self.checkpoints.iter().map(|c| c.at).collect()
    }

    /// The T the later history reaches while it is ahead of where the run stands, else `None`.
    pub fn later(&self) -> Option<Seconds> {
        self.later.top.filter(|&top| self.t < top)
    }

    /// Whether any later history is held, reached or not.
    pub(super) fn holds_later_history(&self) -> bool {
        self.later.top.is_some()
    }

    /// Discards the later history. A host calls it before it logs an input made from an earlier
    /// point; an input logged without it joins the history, which goes on playing around it.
    pub fn drop_later(&mut self) {
        let held = self.holds_later_history();
        self.later = History::default();
        if held {
            self.branched();
        }
        self.prune_plans();
    }

    /// Puts what the later history holds up to `t` in the log (and, when `forward`, in the parts'),
    /// and all of it once `t` reaches the T it lasts to.
    pub(super) fn release(&mut self, t: Seconds, forward: bool) {
        let Some(top) = self.later.top else {
            return;
        };
        let all = t >= top;
        let n = match all {
            true => self.later.held.len(),
            false => self.later.held.partition_point(|i| i.t <= t),
        };
        let out: Vec<Input> = self.later.held.drain(..n).collect();
        for i in out {
            self.log_push(i.clone());
            if forward {
                self.forward(&i);
            }
        }
        if all {
            self.later.top = None;
        }
    }

    /// Back to `t`: the nearest checkpoint at or before it restored, then the run forward to `t`,
    /// where it then stands. The outside inputs stamped after `t` leave the log: `Later::Drop`
    /// drops them (and the later history), `Later::Keep` holds them as the later history, to be
    /// played again as the run passes each stamp. A rebuild after `t` is undone with them.
    pub fn rewind(&mut self, t: Seconds, later: Later) {
        let from = self.t;
        let reached = self.later().unwrap_or(self.t);
        let end = (later == Later::Keep && reached > t).then_some(reached);
        self.release(t, false);
        if later == Later::Drop {
            self.later = History::default();
        }
        let i = self
            .checkpoints
            .iter()
            .rposition(|c| c.at.is_none_or(|at| at <= t))
            .unwrap_or(0);
        self.restore(i);
        // A keeping rewind with nothing to go back over leaves what waits ahead in the log.
        if end.is_some() || later == Later::Drop {
            let tail = self.take_after(t);
            if let Some(end) = end {
                let mut held = tail;
                held.append(&mut self.later.held);
                held.sort_by_key(|i| i.t);
                self.later = History { held, top: Some(end) };
            }
        }
        // What the log holds after the checkpoint goes into the parts again, in log order.
        let at = self.checkpoints[i].at;
        for input in self.log.clone().into_iter().filter(|x| at.is_none_or(|at| x.t > at)) {
            self.forward(&input);
        }
        self.prune_plans();
        self.run_until(t);
        if later == Later::Drop {
            self.branched();
        }
        // a scrub writes nothing (`[host.persist-rewind]`)
        for part in &mut self.parts {
            part.forget_stepped();
        }
        self.moved(from);
    }

    /// Puts the run back as checkpoint `i` had it: its parts at its instant, its plan, the wires'
    /// deliveries, and the records and notes it had made.
    fn restore(&mut self, i: usize) {
        self.checkpoints.truncate(i + 1);
        let cp = &self.checkpoints[i];
        for part in &mut self.parts {
            match cp.at {
                Some(at) => {
                    let _ = part.rewind(at, Later::Drop);
                }
                None => {
                    let _ = part.rewind_to_start();
                }
            }
            // What the part dropped again on its way to the checkpoint is in the notes the checkpoint keeps.
            part.take_forwarded_drops();
        }
        self.edited_text = cp.plan.edited_text();
        self.plan = cp.plan.clone();
        self.pending = cp.pending.clone();
        self.last_sent = cp.last_sent.clone();
        self.param_sent = cp.param_sent.clone();
        self.emitted_seen = cp.emitted_seen.clone();
        self.overflowed = cp.overflowed.clone();
        self.hashes.truncate(cp.hashes);
        self.hash_steps.truncate(cp.hashes);
        self.notes.truncate(cp.notes);
        self.stops = cp.stops.clone();
        self.last_instant = cp.last_instant;
        self.t = cp.at.unwrap_or(Seconds::ZERO);
        self.switches.clear();
    }

    /// Takes the inputs stamped after `t` off the log, in log order.
    fn take_after(&mut self, t: Seconds) -> Vec<Input> {
        let (tail, kept): (Vec<Input>, Vec<Input>) = std::mem::take(&mut self.log).into_iter().partition(|i| i.t > t);
        self.log = kept;
        self.frames.retain(|f| *f <= t);
        tail
    }
}
