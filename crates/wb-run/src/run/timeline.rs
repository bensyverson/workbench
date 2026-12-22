//! The timeline (the retired JS run module's README, "Checkpoints" and "The later history"): checkpoints of the
//! run between instants, a rewind to an instant from the nearest one, and the later history a
//! keeping rewind holds out of the log and plays again as the run moves forward. Checkpoints hold a
//! copy of the whole state each, so what they hold between them is kept to a byte budget
//! (`CHECKPOINT_BUDGET`): when the checkpoints' states pass it they decimate, spread over the whole
//! run, the start's and the newest always staying (leaf `kYkKWX`: cap the checkpoints by size, keep
//! the input log; a rewind replays from the nearest checkpoint that stays).

use super::{Logged, Run, RunError};
use crate::codes::N004;
use crate::seconds::Seconds;
use bench_rt::Val;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

/// The byte budget the checkpoints' states are held to (leaf `kYkKWX`).
/// 64 MiB: a run whose state is 1 MB keeps a few dozen checkpoints spread over its whole run, a
/// run whose state is small keeps as many as its play makes. Nodes the checkpoints share (a
/// `Bytes` a step never writes) count once between them: each checkpoint's bytes are what it adds
/// to the states before it, so their sum is exactly the count between them, and the count is
/// taken over what stays when checkpoints decimate or a rewind drops some. A rewind past a
/// thinned-out instant replays from the nearest checkpoint that stays — the spread bounds how far
/// back that is, for a run whose checkpoints cost about the same; the input log is never thinned,
/// so the run it lands on is the one it would have been. The estimate is not exact: a lambda's
/// captures are not seen, and a `Vec`'s growth slack is not counted.
/// *Passed over*: skipping a checkpoint when the state did not change (a `Bytes` written one byte
/// is a new state); chunked or copy-on-write `Bytes`.
pub(crate) const CHECKPOINT_BUDGET: usize = 64 << 20;

/// What one node of a state costs beside its content: the allocation and the `Rc` header, rounded
/// up, and a `Map` or `Set` entry's slot beside its value's.
const NODE: usize = 64;
const ENTRY: usize = 24;

/// A state's size in bytes for the checkpoint budget: an estimate, walked with an explicit stack
/// (a program can build a chain of values millions deep, `[guarantee.runs]`) and counting each
/// node once however many ways it is reached (a doubling DAG is linear here, as hashing is).
/// The snapshots take marginals ([`state_bytes_in`] against the run's seen set), so this whole
/// state's measure is the tests' to check sizes with.
#[cfg(test)]
pub(super) fn state_bytes(root: &Val) -> usize {
    let mut seen: HashSet<usize> = HashSet::new();
    state_bytes_in(root, &mut seen)
}

/// [`state_bytes`], counting the nodes `seen` has already: what the checkpoints hold between them
/// (a node two states share is charged once, to the first state walked over it).
fn state_bytes_in(root: &Val, seen: &mut HashSet<usize>) -> usize {
    let mut total = 0usize;
    // Each frame is a value and whether its children are already on the stack: pushed again after
    // them, so a node's size lands after everything below it (the order does not matter here, only
    // that each node is sized once).
    let mut stack: Vec<(&Val, bool)> = vec![(root, false)];
    while let Some((v, done)) = stack.pop() {
        // the seen test runs only on the way down: a node's sizing frame must still land
        if done {
            total += node_bytes(v);
            continue;
        }
        if let Some(id) = node_ptr(v)
            && !seen.insert(id)
        {
            continue;
        }
        stack.push((v, true));
        match v {
            Val::List(xs) | Val::Tuple(xs) => stack.extend(xs.iter().map(|x| (x, false))),
            Val::Record(r) | Val::Case(r) | Val::Param(_, r) => stack.extend(r.fields.iter().map(|x| (x, false))),
            Val::Map(m) => stack.extend(m.iter().flat_map(|(k, v)| [(&k.0, false), (v, false)])),
            Val::Set(s) => stack.extend(s.keys().map(|k| (&k.0, false))),
            // A lambda's captures are bench-eval's to see; they are sized as the node itself.
            _ => {}
        }
    }
    total
}

/// The address of what a composite value shares, or `None` for one that shares nothing.
fn node_ptr(v: &Val) -> Option<usize> {
    Some(match v {
        Val::Str(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Bytes(x) => Rc::as_ptr(x) as *const () as usize,
        Val::List(x) | Val::Tuple(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Map(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Set(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Record(x) | Val::Case(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Param(_, x) => Rc::as_ptr(x) as *const () as usize,
        _ => return None,
    })
}

/// One node's size in bytes: its content plus what holding it costs. A container charges its node
/// alone — its elements charge themselves as values on the walk (a list's scalars charged twice
/// over-counted them, leaf `kYkKWX`).
fn node_bytes(v: &Val) -> usize {
    match v {
        Val::Bytes(b) => b.len() + NODE,
        Val::Str(s) => s.len() + NODE,
        Val::List(_) | Val::Tuple(_) | Val::Record(_) | Val::Case(_) | Val::Param(_, _) => NODE,
        Val::Map(m) => m.len() * ENTRY + NODE,
        Val::Set(s) => s.len() * ENTRY + NODE,
        Val::Vec(..) | Val::VecF(..) => 32 + NODE,
        Val::Func(_) => NODE,
        _ => std::mem::size_of::<Val>(),
    }
}

/// What a list of checkpoints holds between them: every node counted once however many of their
/// states reach it, so a `Bytes` a step never writes is charged to the first checkpoint that holds
/// it. Returns the set of nodes counted too, so the marginals that follow are walked against what
/// stays and not against states freed since.
fn held_bytes(cps: &[Checkpoint]) -> (usize, HashSet<usize>) {
    let mut seen: HashSet<usize> = HashSet::new();
    let bytes = cps.iter().map(|c| state_bytes_in(&c.state, &mut seen)).sum();
    (bytes, seen)
}

fn union_bytes(cps: &[Checkpoint]) -> usize {
    held_bytes(cps).0
}

/// Keeps checkpoints from the start on, at least `num/den` seconds of play apart, the first and
/// the last always kept: a decimation that spreads them over the run's whole span at close to the
/// smallest spacing the budget allows. The gap is compared by cross-multiplication, in `i128`, so
/// no rational is made.
pub(crate) fn spread_checkpoints<T>(
    cps: &mut Vec<T>,
    at: impl Fn(&T) -> Option<Seconds>,
    num: i128,
    den: i128,
) -> Vec<T> {
    let mut kept: Vec<T> = Vec::with_capacity(cps.len() / 2 + 2);
    let (mut prev, mut has_prev) = (Seconds::ZERO, false);
    let last = cps.len() - 1;
    for (p, c) in std::mem::take(cps).into_iter().enumerate() {
        let t = at(&c).unwrap_or(Seconds::ZERO);
        let (tn, td) = t.parts();
        let (pn, pd) = prev.parts();
        let apart = !has_prev || (tn * pd - pn * td) * den >= num * td * pd;
        if apart || p == last {
            kept.push(c);
            prev = t;
            has_prev = true;
        }
    }
    kept
}

/// Holds a list of checkpoints (a run's, or a composed run's) to a byte budget: while the estimate
/// `sum` of what they hold passes it, the checkpoints decimate to the smallest spacing of play the
/// budget allows — the first and the last always stay — and returns what the kept checkpoints hold
/// (`held`, measured over the kept list as a whole). A run's checkpoints carry marginals walked
/// against the states before them, which no longer add up to the count between them once middles
/// drop, so a run measures with the union; a composition's estimates are already whole.
/// The input log is never the run's or the composition's to thin, so whatever decimation takes
/// away, a rewind replays at most about one spacing from what stays and lands on the state it
/// would have. Used by both timelines (leaf `kYkKWX`).
pub(crate) fn decimate_checkpoints<T>(
    cps: &mut Vec<T>,
    budget: usize,
    sum: usize,
    at: impl Fn(&T) -> Option<Seconds>,
    held: impl Fn(&[T]) -> usize,
) -> usize {
    let mut sum = sum;
    // The checkpoints' average size says how many the budget holds (at least the first and the
    // last); the smallest spacing that leaves that many over the run's span is sought, and
    // doubled while what it keeps still passes the budget (the sizes' spread is an estimate).
    let avg = (sum / cps.len().max(1)).max(1);
    let room = (budget / avg).max(2);
    let span = cps.last().and_then(&at).unwrap_or(Seconds::ZERO);
    let (sn, sd) = span.parts();
    let (mut num, den) = (sn, sd * i128::from(room as u64));
    while cps.len() > 2 {
        let kept = spread_checkpoints(cps, &at, num, den);
        sum = held(&kept);
        *cps = kept;
        if sum <= budget || cps.len() <= 2 {
            break;
        }
        num *= 2;
    }
    sum
}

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
    targets: super::target::Targets,
    stepped_at: Option<Seconds>,
    build_events: usize,
    rebuild_inits: usize,
    rebuild_params: usize,
    restarts: usize,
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
    /// What this checkpoint adds to the states before it, in bytes (a [`state_bytes_in`] walk
    /// against the nodes earlier checkpoints held): the marginals sum to the count between them.
    pub(super) bytes: usize,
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
    pub(super) fn snapshot(&mut self, at: Option<Seconds>) -> Checkpoint {
        // one read of the state: the checkpoint holds it, and the budget sizes what it adds to
        // the states before it (nodes earlier checkpoints already counted are not charged again)
        let state = self.state();
        let bytes = state_bytes_in(&state, &mut self.seen);
        Checkpoint {
            at,
            epoch: self.cur.id,
            set_params: self.set_params.clone(),
            targets: self.targets.clone(),
            stepped_at: self.stepped_at,
            build_events: self.build_events.len(),
            rebuild_inits: self.rebuild_inits.len(),
            rebuild_params: self.rebuild_params.len(),
            restarts: self.restarts.len(),
            notes: self.notes.len(),
            slowdown: self.slowdown.clone(),
            slow_note: self.slowdown.note_index().and_then(|i| self.notes.get(i).cloned()),
            // A state is never lost between instants: a faulted step restores it at once.
            state,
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
            bytes,
        }
    }

    /// Takes a checkpoint after the instant `t` when it is `checkpoint_every` past the last one.
    pub(super) fn checkpoint_at(&mut self, t: Seconds) -> Result<(), RunError> {
        if self.pacing == super::Pacing::None {
            return Ok(());
        }
        let due = match self.checkpoints.last().and_then(|c| c.at) {
            None => true,
            // an interval past what `Seconds` can add is due nowhere, not at every instant
            Some(last) => matches!(last.plus(self.checkpoint_every), Some(next) if next <= t),
        };
        if due {
            // A checkpoint is where a state hash is kept when the run does not hash every step.
            if self.hash_every == super::HashEvery::Checkpoints {
                self.seal_or_stop(t)?;
            }
            let cp = self.snapshot(Some(t));
            self.budget_sum += cp.bytes;
            self.checkpoints.push(cp);
            self.thin_checkpoints();
        }
        Ok(())
    }

    /// Holds the checkpoints' states to the byte budget: their bytes are marginals, so their sum
    /// is the count between them and passing the budget needs no walk. Then the checkpoints
    /// decimate — of the run's whole span, the kept ones stand at least one spacing of play apart
    /// (the start's and the newest always), the smallest spacing the budget allows, so they
    /// spread over the whole run however the run is chunked. The input log is never touched, so a
    /// rewind to a thinned-out instant replays at most about one spacing from what stays and
    /// lands on the state it would have. Parked builds no checkpoint stands on go with them: a
    /// rebuild between checkpoints is made again as the replay passes it.
    fn thin_checkpoints(&mut self) {
        // budget_sum is the marginals' sum: the count between the checkpoints, no walk needed here
        if self.budget_sum <= self.checkpoint_budget {
            return;
        }
        self.budget_sum = decimate_checkpoints(
            &mut self.checkpoints,
            self.checkpoint_budget,
            self.budget_sum,
            |c| c.at,
            union_bytes,
        );
        // the decimated ones freed their states: the marginals that follow are walked against
        // what stays, so the budget still counts what the checkpoints hold between them
        self.seen = held_bytes(&self.checkpoints).1;
        self.prune_parked();
    }

    /// Drops the parked builds no checkpoint stands on: a rewind lands on a checkpoint, so only
    /// those can be brought back.
    pub(super) fn prune_parked(&mut self) {
        self.parked.retain(|e| self.checkpoints.iter().any(|c| c.epoch == e.id));
    }

    fn restore(&mut self, i: usize) -> Result<(), RunError> {
        self.checkpoints.truncate(i + 1);
        // the checkpoints after the one restored are gone, their states freed with them: the
        // count between what stays is taken again, and the marginals that follow against it
        let (bytes, seen) = held_bytes(&self.checkpoints);
        self.seen = seen;
        self.budget_sum = bytes;
        self.switch_to(self.checkpoints[i].epoch);
        self.prune_parked();
        self.targets.clone_from(&self.checkpoints[i].targets);
        self.sync_targets(self.checkpoints[i].at.unwrap_or(Seconds::ZERO));
        let cp = &self.checkpoints[i];
        self.stepped_at = cp.stepped_at;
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
        self.restarts.truncate(cp.restarts);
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
            at: None,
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
