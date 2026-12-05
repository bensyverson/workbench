//! Replay: the record's log run again, compared hash for hash (kit/run's `replay`, N005).

use crate::codes::N005;
use crate::log::RunRecord;
use crate::run::{Run, RunError, RunOptions};
use bench_check::Checked;
use bench_eval::Budget;

/// A replay's outcome: `diverged` is the first difference (N005), `None` when every hash agrees.
pub struct Replay<'a> {
    pub diverged: Option<RunError>,
    pub run: Run<'a>,
}

/// Runs `record.log` again from the start on `ck` and compares `init`'s hash, every step's instant
/// and hash, and where the run stopped. An input the new run refuses is an error, not a divergence.
pub fn replay<'a>(ck: &'a Checked, record: &RunRecord, budget: Budget) -> Result<Replay<'a>, RunError> {
    let mut run = Run::start(
        ck,
        &record.log.program,
        RunOptions {
            seed: record.log.seed,
            budget,
            ..RunOptions::default()
        },
    )?;
    for input in &record.log.inputs {
        run.input(input.clone())?;
    }
    // A stop is compared below, as a divergence when it differs. The run stops once it has stepped
    // more often than the record says it did: a forged `T` must not make a replay run every tick
    // up to it, and the count differs anyway.
    while run.hashes().len() <= record.hashes.len()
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
    if run.init_hash() != record.init {
        return diverged(None, "the state `init` makes differs".to_string());
    }
    let (now, then) = (run.hashes(), &record.hashes);
    for (a, b) in now.iter().zip(then) {
        if a.t != b.t {
            return diverged(
                Some(a.t.min(b.t)),
                format!("the replay stepped at {}, the run at {}", a.t.text(), b.t.text()),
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
