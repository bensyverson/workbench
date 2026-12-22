//! Replay: the record's log run again, compared hash for hash (the retired JS run module's `replay`, N005).

use crate::codes::N005;
use crate::log::{InputKind, RunRecord, param_difference};
use crate::run::{Run, RunError, RunOptions};
use crate::source::Source;
use bench_check::Checked;

/// A replay's outcome: `diverged` is the first difference (N005), `None` when every hash agrees.
/// `interval` is where a state hash first differed, when one did.
pub struct Replay<'a> {
    pub diverged: Option<RunError>,
    pub interval: Option<Interval>,
    pub run: Run<'a>,
}

/// The steps a state hash that differs could have gone wrong in: those after the last hash that agreed
/// (`after`, `None` for the start) up to and including the step whose hash differs (`through`). A record that
/// kept a hash at every step has one step in it; `wb play --replay --bisect` reruns it per step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub after: Option<crate::Seconds>,
    pub through: crate::Seconds,
    /// The place of its first step among the run's steps, and how many it holds.
    pub first: usize,
    pub steps: usize,
}

/// Runs `record.log` again from the start on `ck` and compares `init`'s hash, every step's instant,
/// hash and the inputs it applied, and where the run stopped. The record gives the seed, the pacing
/// and the catch-up cap; `options` the budget, the checkpoint interval and the engine, so a record
/// made on one engine replays on another. An input the new run refuses is an error, not a
/// divergence.
pub fn replay<'a>(ck: &'a Checked, record: &RunRecord, options: RunOptions<'a>) -> Result<Replay<'a>, RunError> {
    let mut run = replay_start(ck, record, options)?;
    run.set_hash_plan(plan_of(record));
    finish(run, record)
}

/// The run a replay of `record` starts: its program, seed and pacing, and the options' engine and budget, with no
/// input logged yet (`bisect` takes two of these).
pub fn replay_start<'a>(ck: &'a Checked, record: &RunRecord, options: RunOptions<'a>) -> Result<Run<'a>, RunError> {
    Run::start(ck, &record.log.program, from_record(record, options))
}

/// `replay_start` for a run that rebuilds from text.
pub fn replay_start_source<'a>(
    source: &Source<'a>,
    record: &RunRecord,
    options: RunOptions<'a>,
) -> Result<Run<'a>, RunError> {
    Run::start_source(source, &record.log.program, from_record(record, options))
}

/// `replay` for a run that rebuilds from text: starts from `source`'s entry text, and its log's
/// rebuild inputs rebuild as they did.
pub fn replay_source<'a>(
    source: &Source<'a>,
    record: &RunRecord,
    options: RunOptions<'a>,
) -> Result<Replay<'a>, RunError> {
    let mut run = replay_start_source(source, record, options)?;
    run.set_hash_plan(plan_of(record));
    finish(run, record)
}

/// The steps the record kept a hash at: a replay recomputes exactly those.
fn plan_of(record: &RunRecord) -> Vec<bool> {
    record.hashes.iter().map(|h| h.hash.is_some()).collect()
}

fn from_record<'a>(record: &RunRecord, options: RunOptions<'a>) -> RunOptions<'a> {
    RunOptions {
        seed: record.log.seed,
        pacing: record.pacing,
        catch_up: record.catch_up,
        hash_every: record.hash_every,
        ..options
    }
}

fn finish<'a>(mut run: Run<'a>, record: &RunRecord) -> Result<Replay<'a>, RunError> {
    feed(&mut run, record)?;
    // A stop is compared below, as a divergence when it differs. The run stops once it has stepped
    // more often than the record says it did: a forged `T` must not make a replay run every tick
    // up to it, and the count differs anyway.
    // A record taken before the first instant (T 0, no hash, no stop) has not run the instant at 0 that is due: the
    // replay does not run it either. A run that trapped in that instant has a stop there, and the replay must reach it.
    let before_first = record.hashes.is_empty() && record.t == crate::Seconds::ZERO && record.stopped.is_none();
    if !before_first {
        step_through(&mut run, record, record.hashes.len() + 1);
    }
    let (diverged, interval) = divergence(&run, record);
    Ok(Replay {
        diverged,
        interval,
        run,
    })
}

/// Runs the instants the record reaches until the run has `steps` steps or the record's T.
fn step_through(run: &mut Run, record: &RunRecord, steps: usize) {
    while run.hashes().len() < steps
        && let Some(next) = run.next_instant()
        && next <= record.t
    {
        // a stopped run's next instant is a rebuild's, which starts it again as it did live
        if run.step().is_err() && run.stopped().is_none() {
            break;
        }
    }
}

/// Logs the record's inputs into a run.
fn feed(run: &mut Run, record: &RunRecord) -> Result<(), RunError> {
    run.log_replayed(&record.log.inputs)
}

impl Run<'_> {
    /// Logs inputs a run logged before, in their log's order, to be replayed: a whole record's, or a slice of one that
    /// the run has not reached.
    pub fn log_replayed(&mut self, inputs: &[crate::log::Input]) -> Result<(), RunError> {
        // An input stamped at or after the first rebuild may read only under the build that rebuild put in
        // force, which the replay has not reached: it is logged as the run logged it, and judged as it applies.
        let first_rebuild = inputs
            .iter()
            .filter(|i| i.kind == InputKind::Rebuild)
            .map(|i| i.t)
            .min();
        for input in inputs {
            match first_rebuild {
                // A frame reads the same under any build: only the run's pacing judges it.
                Some(r) if !matches!(input.kind, InputKind::Rebuild | InputKind::Frame) && input.t >= r => {
                    self.log_forwarded(input.clone())
                }
                _ => self.input(input.clone())?,
            }
        }
        Ok(())
    }
}

fn diverged(t: Option<crate::Seconds>, message: String) -> Option<RunError> {
    Some(RunError {
        code: N005,
        message,
        t,
        at: None,
    })
}

fn divergence(run: &Run, record: &RunRecord) -> (Option<RunError>, Option<Interval>) {
    let mut interval = None;
    let found = differ(run, record, &mut interval);
    (found, interval)
}

fn differ(run: &Run, record: &RunRecord, interval: &mut Option<Interval>) -> Option<RunError> {
    // A param that differs is the root of any later hash that differs: it is named first.
    if let Some(p) = &record.params
        && let Some(message) = param_difference(run.start_params(), p)
    {
        return diverged(None, message);
    }
    if run.init_hash() != record.init {
        return diverged(None, "the state `init` makes differs".to_string());
    }
    if let Some(marks) = &record.rebuild_inits
        && run.rebuild_inits() != marks.as_slice()
    {
        return diverged(
            None,
            format!(
                "the state a rebuild's `init` makes differs (the replay landed {} rebuilds, the run {})",
                run.rebuild_inits().len(),
                marks.len()
            ),
        );
    }
    if let Some(marks) = &record.rebuild_params {
        let landed = run.rebuild_params();
        if let Some((t, _)) = landed.iter().zip(marks).find(|((_, h), m)| h != *m).map(|(l, _)| l) {
            return diverged(
                None,
                format!("the params in force after the rebuild at {} differ", t.text()),
            );
        }
    }
    // A sparse record always keeps its final step's hash (`record()` seals it); one that does not was cut or its
    // state did not encode at the end, and nothing after the last kept hash would be checked.
    if record.hash_every != crate::log::HashEvery::Step
        && let Some(last) = record.hashes.last()
        && last.hash.is_none()
    {
        return diverged(
            Some(last.t),
            format!("the record keeps no state hash for its final step at {}", last.t.text()),
        );
    }
    let (now, then) = (run.hashes(), &record.hashes);
    // The step after which the last hash that agreed was kept.
    let mut agreed: Option<usize> = None;
    for (k, (a, b)) in now.iter().zip(then).enumerate() {
        if a.t != b.t {
            return diverged(
                Some(a.t.min(b.t)),
                format!("the replay stepped at {}, the run at {}", a.t.text(), b.t.text()),
            );
        }
        if a.inputs != b.inputs {
            return diverged(
                Some(a.t),
                format!(
                    "the replay applied the inputs {:?} at {}, the run {:?}",
                    a.inputs,
                    a.t.text(),
                    b.inputs
                ),
            );
        }
        if let Some(want) = b.hash {
            if a.hash != Some(want) {
                let first = agreed.map_or(0, |i| i + 1);
                let steps = k - first + 1;
                let after = agreed.map(|i| now[i].t);
                *interval = Some(Interval {
                    after,
                    through: a.t,
                    first,
                    steps,
                });
                let message = match steps {
                    1 => format!("the state hash differs at {}", a.t.text()),
                    _ => format!(
                        "the state hash differs at {}; the first differing interval is the {steps} steps after {} (the last hash that agreed), which keep no hash between them; `wb play --replay --bisect` names the step",
                        a.t.text(),
                        after.map_or("the start".to_string(), |t| t.text()),
                    ),
                };
                return diverged(Some(a.t), message);
            }
            agreed = Some(k);
        }
    }
    if now.len() != then.len() {
        let (more, t) = match now.len() > then.len() {
            true => ("the replay", now[then.len()].t),
            false => ("the run", then[now.len()].t),
        };
        return diverged(
            Some(t),
            format!("{more} has an instant at {} the other lacks", t.text()),
        );
    }
    let stopped = run.stopped().and_then(|e| e.t);
    if stopped != record.stopped {
        let at = |s: Option<crate::Seconds>| s.map_or("never".to_string(), |t| t.text());
        return diverged(
            stopped.or(record.stopped),
            format!(
                "the replay stopped at {}, the run at {}",
                at(stopped),
                at(record.stopped)
            ),
        );
    }
    None
}

/// The first step two runs of one interval made different states at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepDifference {
    /// The step's place among the run's steps, and its instant.
    pub index: usize,
    pub t: crate::Seconds,
    /// The state hash each run made there.
    pub first: [u8; 32],
    pub second: [u8; 32],
}

/// Reruns `interval` of two replays per step and names the first step they differ at, `None` when they agree through
/// all of it. A sparse record keeps no hash between its checkpoints, so one run cannot say which step went wrong;
/// two (another engine, or a build that is known good) can. Each run is started by `replay_start` or
/// `replay_start_source` with its record and nothing logged: this logs the record's inputs, hashes none of the steps
/// before the interval and every step in it.
pub fn bisect<'a, 'b>(
    (mut a, ra): (Run<'a>, &RunRecord),
    (mut b, rb): (Run<'b>, &RunRecord),
    interval: Interval,
) -> Result<Option<StepDifference>, RunError> {
    let upto = interval.first + interval.steps;
    let mut hashes = Vec::new();
    let mut once = |run: &mut Run, record: &RunRecord| -> Result<(), RunError> {
        let mut plan = vec![false; interval.first];
        plan.resize(upto, true);
        run.set_hash_plan(plan);
        feed(run, record)?;
        step_through(run, record, upto);
        hashes.push(run.hashes().to_vec());
        Ok(())
    };
    once(&mut a, ra)?;
    once(&mut b, rb)?;
    let (x, y) = (&hashes[0], &hashes[1]);
    for k in interval.first..upto {
        match (x.get(k), y.get(k)) {
            (Some(p), Some(q)) if p.hash == q.hash && p.t == q.t => {}
            (Some(p), Some(q)) => {
                return Ok(Some(StepDifference {
                    index: k,
                    t: p.t.min(q.t),
                    first: p.hash.unwrap_or_default(),
                    second: q.hash.unwrap_or_default(),
                }));
            }
            // one run stopped (or ran out of instants) before the other: they differ here
            (Some(p), None) | (None, Some(p)) => {
                return Ok(Some(StepDifference {
                    index: k,
                    t: p.t,
                    first: x.get(k).and_then(|h| h.hash).unwrap_or_default(),
                    second: y.get(k).and_then(|h| h.hash).unwrap_or_default(),
                }));
            }
            (None, None) => break,
        }
    }
    Ok(None)
}
