//! Replay: the record's log run again, compared hash for hash (the retired JS run module's `replay`, N005).

use crate::codes::N005;
use crate::log::{InputKind, RunRecord, param_difference};
use crate::run::{Run, RunError, RunOptions};
use crate::source::Source;
use bench_check::Checked;

/// A replay's outcome: `diverged` is the first difference (N005), `None` when every hash agrees.
pub struct Replay<'a> {
    pub diverged: Option<RunError>,
    pub run: Run<'a>,
}

/// Runs `record.log` again from the start on `ck` and compares `init`'s hash, every step's instant,
/// hash and the inputs it applied, and where the run stopped. The record gives the seed, the pacing
/// and the catch-up cap; `options` the budget, the checkpoint interval and the engine, so a record
/// made on one engine replays on another. An input the new run refuses is an error, not a
/// divergence.
pub fn replay<'a>(ck: &'a Checked, record: &RunRecord, options: RunOptions<'a>) -> Result<Replay<'a>, RunError> {
    let run = Run::start(ck, &record.log.program, from_record(record, options))?;
    finish(run, record)
}

/// `replay` for a run that rebuilds from text: starts from `source`'s entry text, and its log's
/// rebuild inputs rebuild as they did.
pub fn replay_source<'a>(
    source: &Source<'a>,
    record: &RunRecord,
    options: RunOptions<'a>,
) -> Result<Replay<'a>, RunError> {
    let run = Run::start_source(source, &record.log.program, from_record(record, options))?;
    finish(run, record)
}

fn from_record<'a>(record: &RunRecord, options: RunOptions<'a>) -> RunOptions<'a> {
    RunOptions {
        seed: record.log.seed,
        pacing: record.pacing,
        catch_up: record.catch_up,
        ..options
    }
}

fn finish<'a>(mut run: Run<'a>, record: &RunRecord) -> Result<Replay<'a>, RunError> {
    // An input stamped at or after the first rebuild may read only under the build that rebuild put in
    // force, which the replay has not reached: it is logged as the run logged it, and judged as it applies.
    let first_rebuild = record
        .log
        .inputs
        .iter()
        .filter(|i| i.kind == InputKind::Rebuild)
        .map(|i| i.t)
        .min();
    for input in &record.log.inputs {
        match first_rebuild {
            // A frame reads the same under any build: only the run's pacing judges it.
            Some(r) if !matches!(input.kind, InputKind::Rebuild | InputKind::Frame) && input.t >= r => {
                run.log_forwarded(input.clone())
            }
            _ => run.input(input.clone())?,
        }
    }
    // A stop is compared below, as a divergence when it differs. The run stops once it has stepped
    // more often than the record says it did: a forged `T` must not make a replay run every tick
    // up to it, and the count differs anyway.
    // A record taken before the first instant (T 0, no hash, no stop) has not run the instant at 0 that is due: the
    // replay does not run it either. A run that trapped in that instant has a stop there, and the replay must reach it.
    let before_first = record.hashes.is_empty() && record.t == crate::Seconds::ZERO && record.stopped.is_none();
    while !before_first
        && run.hashes().len() <= record.hashes.len()
        && let Some(next) = run.next_instant()
        && next <= record.t
    {
        if run.step().is_err() {
            break;
        }
    }
    let diverged = divergence(&run, record);
    Ok(Replay { diverged, run })
}

fn diverged(t: Option<crate::Seconds>, message: String) -> Option<RunError> {
    Some(RunError { code: N005, message, t })
}

fn divergence(run: &Run, record: &RunRecord) -> Option<RunError> {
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
    let (now, then) = (run.hashes(), &record.hashes);
    for (a, b) in now.iter().zip(then) {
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
        if a.hash != b.hash {
            return diverged(Some(a.t), format!("the state hash differs at {}", a.t.text()));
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
