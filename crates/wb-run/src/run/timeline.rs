//! The timeline (the retired JS run module's README, "Checkpoints" and "The later history"): checkpoints of the
//! run between instants, a rewind to an instant from the nearest one, and the later history a
//! keeping rewind holds out of the log and plays again as the run moves forward.

use super::{Logged, Run, RunError};
use crate::codes::N004;
use crate::seconds::Seconds;
use bench_rt::Val;
use std::collections::VecDeque;

/// Puts the positions `order` in the order of their instants, equal instants by position (what a stable sort by instant
/// gives). One sort for every list, taking the instants through `&dyn`: a stable `sort_by_key` per list type was about
/// 40 KB of the page's wasm.
fn by_time(order: &mut [usize], t: &dyn Fn(usize) -> Seconds) {
    order.sort_unstable_by_key(|&j| (t(j), j));
}

/// What a rewind does with the inputs stamped after its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Later {
    /// Drops them, and any later history held: the rewind is a branch.
    Drop,
    /// Holds them as the later history, up to the furthest T the run had reached, to be played
    /// again as the run passes each stamp (a person scrubbing back is looking, not branching).
    Keep,
}

/// The run just after an instant (or at the start, `at` none): everything an instant changes.
/// The log is not here: after a restore, what waits is every input stamped after `at`.
pub(super) struct Checkpoint {
    at: Option<Seconds>,
    /// The build in force (`Epoch::id`).
    epoch: usize,
    set_params: std::collections::BTreeMap<String, f64>,
    build_events: usize,
    rebuild_inits: usize,
    rebuild_params: usize,
    notes: usize,
    slowdown: super::Slowdown,
    /// The slowdown note as it stood (it is rewritten in place).
    slow_note: Option<super::Note>,
    state: Val,
    rng: u32,
    queues: Vec<VecDeque<(Seconds, Val)>>,
    values: Vec<Option<Val>>,
    /// The demand wake test's: each value input as the last step read it, and whether a param
    /// changed since.
    read: Vec<Option<Val>>,
    params_changed: bool,
    params: Vec<Option<Val>>,
    dropped: Vec<u64>,
    last_instant: Option<Seconds>,
    tick: i64,
    origin: Seconds,
    carry_at: Option<Seconds>,
    hashes: usize,
    emitted: usize,
}

/// The later history: held inputs in stamp order (log order within a stamp) and the T it lasts to.
#[derive(Default)]
pub(super) struct History {
    held: Vec<Logged>,
    top: Option<Seconds>,
}

impl History {
    /// The stamp of the first held input of a kind that makes an instant of its own: a rebuild lands between instants, a frame is a display Program's instant.
    pub(super) fn first_of(&self, is: impl Fn(crate::log::InputKind) -> bool) -> Option<Seconds> {
        self.held.iter().find(|l| is(l.input.kind)).map(|l| l.input.t)
    }

    /// The stamp of the first held input.
    pub(super) fn first(&self) -> Option<Seconds> {
        self.held.first().map(|l| l.input.t)
    }
}

impl<'a> Run<'a> {
    pub(super) fn snapshot(&self, at: Option<Seconds>) -> Checkpoint {
        Checkpoint {
            at,
            epoch: self.cur.id,
            set_params: self.set_params.clone(),
            build_events: self.build_events.len(),
            rebuild_inits: self.rebuild_inits.len(),
            rebuild_params: self.rebuild_params.len(),
            notes: self.notes.len(),
            slowdown: self.slowdown.clone(),
            slow_note: self.slowdown.note_index().and_then(|i| self.notes.get(i).cloned()),
            // A state is never lost between instants: a faulted step restores it at once.
            state: self.state(),
            rng: self.rng,
            queues: self.queues.clone(),
            values: self.values.clone(),
            read: self.read.clone(),
            params_changed: self.params_changed,
            params: self
                .cur
                .lang
                .params
                .iter()
                .map(|p| self.cur.constant_value(p.decl))
                .collect(),
            dropped: self.dropped.clone(),
            last_instant: self.last_instant,
            tick: self.tick,
            origin: self.origin,
            carry_at: self.carry_at,
            hashes: self.hashes.len(),
            emitted: self.emitted.len(),
        }
    }

    /// Takes a checkpoint after the instant `t` when it is `checkpoint_every` past the last one.
    pub(super) fn checkpoint_at(&mut self, t: Seconds) -> Result<(), RunError> {
        if self.pacing == super::Pacing::None {
            return Ok(());
        }
        let due = match self.checkpoints.last().and_then(|c| c.at) {
            None => true,
            Some(last) => last.plus(self.checkpoint_every).is_none_or(|next| next <= t),
        };
        if due {
            // A checkpoint is where a state hash is kept when the run does not hash every step.
            if self.hash_every == super::HashEvery::Checkpoints {
                self.seal_or_stop(t)?;
            }
            let cp = self.snapshot(Some(t));
            self.checkpoints.push(cp);
        }
        Ok(())
    }

    /// Drops the parked builds no checkpoint stands on: a rewind lands on a checkpoint, so only
    /// those can be brought back.
    pub(super) fn prune_parked(&mut self) {
        self.parked.retain(|e| self.checkpoints.iter().any(|c| c.epoch == e.id));
    }

    fn restore(&mut self, i: usize) -> Result<(), RunError> {
        self.checkpoints.truncate(i + 1);
        self.switch_to(self.checkpoints[i].epoch);
        self.prune_parked();
        let cp = &self.checkpoints[i];
        let written = self.cur.engine.set_state(cp.state.clone());
        self.rng = cp.rng;
        self.queues = cp.queues.clone();
        self.values = cp.values.clone();
        self.read = cp.read.clone();
        self.params_changed = cp.params_changed;
        let params: Vec<_> = self
            .cur
            .lang
            .params
            .iter()
            .map(|p| p.decl)
            .zip(cp.params.clone())
            .collect();
        self.dropped = cp.dropped.clone();
        self.last_instant = cp.last_instant;
        self.tick = cp.tick;
        self.origin = cp.origin;
        self.carry_at = cp.carry_at;
        self.hashes.truncate(cp.hashes);
        self.build_events.truncate(cp.build_events);
        self.rebuild_inits.truncate(cp.rebuild_inits);
        self.rebuild_params.truncate(cp.rebuild_params);
        self.notes.truncate(cp.notes);
        self.slowdown = cp.slowdown.clone();
        if let (Some(i), Some(n)) = (cp.slowdown.note_index(), cp.slow_note.clone()) {
            self.notes[i] = n;
        }
        self.set_params = cp.set_params.clone();
        self.emitted.truncate(cp.emitted);
        self.stopped = None;
        self.t = cp.at.unwrap_or(Seconds::ZERO);
        for (decl, v) in params {
            if let Some(v) = v {
                self.set_param_live(decl, v);
            }
        }
        self.rebase();
        if written {
            return Ok(());
        }
        // The engine holds no state now (a compiled session is discarded when a write fails), so
        // nothing may step on: the run stops here, as at any state it cannot go on from.
        let err = RunError {
            code: N004,
            message: "a checkpoint could not be restored: the engine could not write its state back".to_string(),
            t: self.checkpoints[i].at,
        };
        self.stopped = Some(err.clone());
        Err(err)
    }

    /// Back to the start: the first checkpoint restored and the log emptied, T at 0. A composed run
    /// puts back what it logged; its part's own history is its to rebuild.
    pub(crate) fn rewind_to_start(&mut self) -> Result<(), RunError> {
        let from = self.t;
        self.drop_later();
        let ran = self.restore(0);
        self.log.clear();
        self.frames.clear();
        self.pending.clear();
        self.last_instant = None;
        self.branched();
        self.forget_stepped();
        self.moved(from);
        ran
    }

    /// The instant each checkpoint stands at, in order; `None` for the one at the start.
    pub fn checkpoints(&self) -> Vec<Option<Seconds>> {
        self.checkpoints.iter().map(|c| c.at).collect()
    }

    /// Back to `t`: the nearest checkpoint at or before it restored, then the run forward to `t`,
    /// where it then stands. The inputs stamped after `t` leave the log: `Later::Drop` drops them
    /// (and the later history), `Later::Keep` holds them as the later history. A stop after `t` is
    /// taken back; an instant that traps on the way stops the run again, as `run_until` does.
    pub fn rewind(&mut self, t: Seconds, later: Later) -> Result<(), RunError> {
        let from = self.t;
        let ran = self.rewind_to(t, later);
        if later == Later::Drop {
            self.branched();
        }
        // the past plays nothing (`[audio.transport]`): what the replay made is not heard
        self.audio.clear();
        // nor is it kept: a scrub writes nothing (`[host.persist-rewind]`)
        self.forget_stepped();
        self.moved(from);
        ran
    }

    fn rewind_to(&mut self, t: Seconds, later: Later) -> Result<(), RunError> {
        let reached = self.later().unwrap_or(self.t);
        let end = (later == Later::Keep && reached > t).then_some(reached);
        self.release(t);
        if later == Later::Drop {
            self.later = History::default();
        }
        let i = self
            .checkpoints
            .iter()
            .rposition(|c| c.at.is_none_or(|at| at <= t))
            .unwrap_or(0);
        self.restore(i)?;
        // A keeping rewind with nothing to go back over leaves what waits ahead in the log.
        if end.is_some() || later == Later::Drop {
            let tail = self.take_after(t);
            if let Some(end) = end {
                let mut held = tail;
                held.append(&mut self.later.held);
                let mut order: Vec<usize> = (0..held.len()).collect();
                by_time(&mut order, &|j| held[j].input.t);
                let mut slots: Vec<Option<Logged>> = held.into_iter().map(Some).collect();
                let held = order.into_iter().filter_map(|j| slots[j].take()).collect();
                self.later = History { held, top: Some(end) };
            }
        }
        let at = self.checkpoints[i].at;
        // the start's checkpoint is the state `init` made: the kept values go back into it
        if at.is_none() {
            let stored: Vec<_> = self
                .log
                .iter()
                .filter(|l| super::kept::is_store(&l.input))
                .map(|l| l.input.clone())
                .collect();
            for input in &stored {
                self.apply_kept(input);
            }
        }
        let mut pending: Vec<usize> = (0..self.log.len())
            .filter(|&j| at.is_none_or(|at| self.log[j].input.t > at) && !super::kept::is_store(&self.log[j].input))
            .collect();
        by_time(&mut pending, &|j| self.log[j].input.t);
        self.pending = pending;
        self.run_until(t)
    }

    /// Takes the inputs stamped after `t` off the log, in log order, renumbering the rest in the
    /// steps kept (each of which applied only inputs stamped at or before `t`).
    fn take_after(&mut self, t: Seconds) -> Vec<Logged> {
        let mut to = vec![None; self.log.len()];
        let mut kept = Vec::new();
        let mut tail = Vec::new();
        for (j, l) in std::mem::take(&mut self.log).into_iter().enumerate() {
            if l.input.t > t {
                tail.push(l);
            } else {
                to[j] = Some(kept.len());
                kept.push(l);
            }
        }
        self.log = kept;
        self.frames.retain(|f| *f <= t);
        for h in &mut self.hashes {
            h.inputs = h.inputs.iter().filter_map(|&j| to.get(j).copied().flatten()).collect();
        }
        tail
    }

    /// Puts what the later history holds up to `t` in the log, and all of it once `t` reaches the
    /// T it lasts to.
    pub(super) fn release(&mut self, t: Seconds) {
        let Some(top) = self.later.top else {
            return;
        };
        let all = t >= top;
        let n = match all {
            true => self.later.held.len(),
            false => self.later.held.partition_point(|l| l.input.t <= t),
        };
        let out: Vec<Logged> = self.later.held.drain(..n).collect();
        for l in out {
            self.log_entry(l);
        }
        if all {
            self.later.top = None;
        }
    }

    /// The T the later history reaches while it is ahead of where the run stands, else `None`.
    pub fn later(&self) -> Option<Seconds> {
        self.later.top.filter(|&top| self.t < top)
    }

    /// Whether any later history is held, reached or not.
    pub(super) fn holds_later_history(&self) -> bool {
        self.later.top.is_some()
    }

    /// The inputs the later history holds, in order: what a branch from here would discard.
    pub fn later_inputs(&self) -> Vec<crate::log::Input> {
        self.later.held.iter().map(|l| l.input.clone()).collect()
    }

    /// Discards the later history. A host calls it before it logs an input made from an earlier
    /// point; an input logged without it joins the history, which goes on playing around it.
    pub fn drop_later(&mut self) {
        if self.holds_later_history() {
            self.later = History::default();
            self.branched();
        }
    }
}
