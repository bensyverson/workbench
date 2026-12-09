//! Replay of a workbench run: the record's log run again, compared part hash for part hash (N005).

use super::{InstantHash, Taken, WorkbenchRecord, WorkbenchRun};
use crate::codes::N005;
use crate::composed::Composed;
use crate::log::{InputKind, param_difference};
use crate::run::{RunError, RunOptions, refuse};
use crate::seconds::Seconds;
use crate::source::Source;
use bench_check::Checked;

/// A workbench replay's outcome: `diverged` is the first difference (N005), `None` when every hash
/// agrees.
pub struct WorkbenchReplay<'a> {
    pub diverged: Option<RunError>,
    pub run: WorkbenchRun<'a>,
}

/// What a host composes a workbench text with, for a replay across rebuilds: the package version the
/// rebuild names (empty: the run's own files) and the text, checked against that version's files and
/// composed again (wb-workbench's `compose`).
pub type Compose<'c> = &'c dyn Fn(&str, &str) -> Result<Composed, RunError>;

/// Runs `record`'s log again on `composed` and compares each part's `init` hash, every instant's
/// stamp, the parts that stepped in it and their hashes, and where each part stopped. The record
/// gives the seed and the pacing; `options` the budget and the engine, so a record made on one
/// engine replays on another. An input the new run refuses is an error, not a divergence; one stamped
/// at or after the record's first rebuild is refused so only for what a rebuild in place cannot change
/// (no such part or slider, a wire's address, a frame in a run not paced by the display), and is
/// otherwise judged as it applies, dropped with a note (`notes`). A record with a rebuild needs
/// `replay_workbench_source`.
pub fn replay_workbench<'a>(
    ck: &'a Checked,
    composed: &Composed,
    record: &WorkbenchRecord,
    options: RunOptions<'a>,
) -> Result<WorkbenchReplay<'a>, RunError> {
    let run = WorkbenchRun::start(ck, composed, replay_options(record, options))?;
    finish(run, record, None)
}

/// As `replay_workbench`, for a run that rebuilds from text: it starts from `source` and `composed`,
/// and each rebuild in the log is composed again by `compose` from its text.
pub fn replay_workbench_source<'a>(
    source: &Source<'a>,
    composed: &Composed,
    record: &WorkbenchRecord,
    options: RunOptions<'a>,
    compose: Compose<'_>,
) -> Result<WorkbenchReplay<'a>, RunError> {
    let run = WorkbenchRun::start_source(source, composed, replay_options(record, options))?;
    finish(run, record, Some(compose))
}

fn replay_options<'a>(record: &WorkbenchRecord, options: RunOptions<'a>) -> RunOptions<'a> {
    RunOptions {
        seed: record.seed,
        pacing: record.pacing,
        ..options
    }
}

fn finish<'a>(
    mut run: WorkbenchRun<'a>,
    record: &WorkbenchRecord,
    compose: Option<Compose<'_>>,
) -> Result<WorkbenchReplay<'a>, RunError> {
    // An input stamped at or after the first rebuild may read only under the build that rebuild put in
    // force, which the replay has not reached: it is refused now only for what no rebuild in place
    // changes, and judged against the build in force as it applies (dropped with a note).
    let first_rebuild = record
        .inputs
        .iter()
        .filter(|i| i.kind == InputKind::Rebuild)
        .map(|i| i.t)
        .min();
    for i in &record.inputs {
        if first_rebuild.is_some_and(|r| i.kind != InputKind::Rebuild && i.t >= r) {
            run.log_unjudged(i.clone())?;
            continue;
        }
        match (i.kind, i.rebuild_source(), compose) {
            (InputKind::Rebuild, Some(text), Some(compose)) => {
                let text: &str = &text;
                let composed = compose(&i.name, text)?;
                match run.rebuild_at_in(i.t, &i.name, text, &composed)? {
                    Taken::InPlace => {}
                    Taken::NewRun(why) => {
                        return Err(refuse(
                            N005,
                            format!(
                                "the record's rebuild at {} is not one a run takes in place: {why}",
                                i.t.text()
                            ),
                        ));
                    }
                }
            }
            _ => run.input(i.clone())?,
        }
    }
    // The record holds every frame the run logged, so the replay logs none of its own.
    run.run_logged_until(record.t);
    let diverged = compare(&run.record(), record);
    Ok(WorkbenchReplay { diverged, run })
}

fn compare(now: &WorkbenchRecord, was: &WorkbenchRecord) -> Option<RunError> {
    let diverged = |message: String, t: Option<Seconds>| Some(RunError { code: N005, message, t });
    if let (Some(a), Some(b)) = (&now.params, &was.params) {
        for (part, params) in b {
            let message = match a.get(part) {
                Some(mine) => param_difference(mine, params),
                None => Some("the replay has no such part".to_string()),
            };
            if let Some(m) = message {
                return diverged(format!("part `{part}`: {m}"), None);
            }
        }
    }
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
