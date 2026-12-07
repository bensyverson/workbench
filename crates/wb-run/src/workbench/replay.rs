//! Replay of a workbench run: the record's log run again, compared part hash for part hash (N005).

use super::{InstantHash, WorkbenchRecord, WorkbenchRun};
use crate::codes::N005;
use crate::composed::Composed;
use crate::run::{RunError, RunOptions};
use crate::seconds::Seconds;
use bench_check::Checked;

/// A workbench replay's outcome: `diverged` is the first difference (N005), `None` when every hash
/// agrees.
pub struct WorkbenchReplay<'a> {
    pub diverged: Option<RunError>,
    pub run: WorkbenchRun<'a>,
}

/// Runs `record`'s log again on `composed` and compares each part's `init` hash, every instant's
/// stamp, the parts that stepped in it and their hashes, and where each part stopped. The record
/// gives the seed; `options` the budget and the engine, so a record made on one engine replays on
/// another. An input the new run refuses is an error, not a divergence.
pub fn replay_workbench<'a>(
    ck: &'a Checked,
    composed: &Composed,
    record: &WorkbenchRecord,
    options: RunOptions<'a>,
) -> Result<WorkbenchReplay<'a>, RunError> {
    let mut run = WorkbenchRun::start(
        ck,
        composed,
        RunOptions {
            seed: record.seed,
            ..options
        },
    )?;
    for i in &record.inputs {
        run.input(i.clone())?;
    }
    run.run_until(record.t);
    let diverged = compare(&run.record(), record);
    Ok(WorkbenchReplay { diverged, run })
}

fn compare(now: &WorkbenchRecord, was: &WorkbenchRecord) -> Option<RunError> {
    let diverged = |message: String, t: Option<Seconds>| Some(RunError { code: N005, message, t });
    if now.init != was.init {
        return diverged("a part's `init` hash differs".to_string(), None);
    }
    for (k, (a, b)) in now.instants.iter().zip(&was.instants).enumerate() {
        if a.t != b.t {
            return diverged(
                format!("instant {k} is at {}, and the record's at {}", a.t.text(), b.t.text()),
                Some(a.t.min(b.t)),
            );
        }
        if a.parts != b.parts {
            let names = |x: &InstantHash| x.parts.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
            let differ: Vec<String> = a
                .parts
                .iter()
                .filter(|p| !b.parts.contains(p))
                .map(|(p, _)| p.clone())
                .collect();
            return diverged(
                format!(
                    "at {}: the parts {:?} stepped (the record: {:?}); differing: {}",
                    a.t.text(),
                    names(a),
                    names(b),
                    differ.join(", ")
                ),
                Some(a.t),
            );
        }
    }
    if now.instants.len() != was.instants.len() {
        return diverged(
            format!(
                "{} instants stepped, and the record has {}",
                now.instants.len(),
                was.instants.len()
            ),
            None,
        );
    }
    if now.stopped != was.stopped {
        return diverged(
            format!(
                "the parts stopped {:?}, and the record's {:?}",
                now.stopped, was.stopped
            ),
            None,
        );
    }
    None
}
