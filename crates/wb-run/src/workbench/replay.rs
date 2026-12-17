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
    /// Where a part's state hash first differed, when one did.
    pub interval: Option<WorkbenchInterval>,
    pub run: WorkbenchRun<'a>,
}

/// The instants a part's state hash that differs could have gone wrong in: those after the last hash of the part that
/// agreed (`after`, `None` for the start) up to the instant whose hash differs (`through`), by their place among the
/// run's instants. `wb play --replay --bisect` reruns them per step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkbenchInterval {
    pub part: String,
    pub after: Option<Seconds>,
    pub through: Seconds,
    /// The place of the first instant in it, and of the last.
    pub first: usize,
    pub last: usize,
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
    let mut run = replay_workbench_start(ck, composed, record, options)?;
    run.set_hash_plan_from(&record.instants);
    finish(run, record, None)
}

/// The run a replay of `record` starts (its seed, pacing and hashing, the options' budget and engine), nothing logged:
/// what `bisect_workbench` takes two of.
pub fn replay_workbench_start<'a>(
    ck: &'a Checked,
    composed: &Composed,
    record: &WorkbenchRecord,
    options: RunOptions<'a>,
) -> Result<WorkbenchRun<'a>, RunError> {
    let run = WorkbenchRun::start(ck, composed, replay_options(record, options))?;
    Ok(as_recorded(run, record))
}

/// `replay_workbench_start` for a run that rebuilds from text.
pub fn replay_workbench_start_source<'a>(
    source: &Source<'a>,
    composed: &Composed,
    record: &WorkbenchRecord,
    options: RunOptions<'a>,
) -> Result<WorkbenchRun<'a>, RunError> {
    let run = WorkbenchRun::start_source(source, composed, replay_options(record, options))?;
    Ok(as_recorded(run, record))
}

/// `run` crossing a rebuild's outputs as the run `record` was taken from did.
fn as_recorded<'a>(mut run: WorkbenchRun<'a>, record: &WorkbenchRecord) -> WorkbenchRun<'a> {
    run.crosses_rebuilds = record.rebuild_crossing;
    run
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
    let mut run = replay_workbench_start_source(source, composed, record, options)?;
    run.set_hash_plan_from(&record.instants);
    finish(run, record, Some(compose))
}

fn replay_options<'a>(record: &WorkbenchRecord, options: RunOptions<'a>) -> RunOptions<'a> {
    RunOptions {
        seed: record.seed,
        pacing: record.pacing,
        hash_every: record.hash_every,
        ..options
    }
}

fn finish<'a>(
    mut run: WorkbenchRun<'a>,
    record: &WorkbenchRecord,
    compose: Option<Compose<'_>>,
) -> Result<WorkbenchReplay<'a>, RunError> {
    feed(&mut run, record, compose)?;
    // The record holds every frame the run logged, so the replay logs none of its own.
    run.run_logged_until(record.t);
    let (diverged, interval) = compare(&run.record(), record);
    Ok(WorkbenchReplay {
        diverged,
        interval,
        run,
    })
}

/// Logs the record's inputs into a run, rebuilding as they did.
fn feed(run: &mut WorkbenchRun<'_>, record: &WorkbenchRecord, compose: Option<Compose<'_>>) -> Result<(), RunError> {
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
                match run.rebuild_at_in(i.t, &i.name, text, &composed, &i.replayed)? {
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
    Ok(())
}

/// The interval the part's hash that differs at instant `k` closes: back to the last instant at which the record kept a
/// hash of the part (which agreed, or the replay would have named it first).
fn interval_of(now: &WorkbenchRecord, was: &WorkbenchRecord, k: usize, part: &str) -> WorkbenchInterval {
    let agreed = (0..k)
        .rev()
        .find(|&i| was.instants[i].parts.iter().any(|(p, h)| p == part && h.is_some()));
    WorkbenchInterval {
        part: part.to_string(),
        after: agreed.map(|i| now.instants[i].t),
        through: now.instants[k].t,
        first: agreed.map_or(0, |i| i + 1),
        last: k,
    }
}

fn interval_text(i: &WorkbenchInterval, was: &WorkbenchRecord) -> String {
    match steps_of(i, was) {
        0 | 1 => String::new(),
        steps => format!(
            "; the first differing interval is the {steps} steps of part `{}` after {} (the last hash that agreed), which keep no hash between them; `wb play --replay --bisect` names the step",
            i.part,
            i.after.map_or("the start".to_string(), |t| t.text())
        ),
    }
}

/// How many steps of the part the interval holds.
fn steps_of(i: &WorkbenchInterval, was: &WorkbenchRecord) -> usize {
    was.instants[i.first..=i.last]
        .iter()
        .filter(|x| x.parts.iter().any(|(p, _)| *p == i.part))
        .count()
}

fn compare(now: &WorkbenchRecord, was: &WorkbenchRecord) -> (Option<RunError>, Option<WorkbenchInterval>) {
    let mut interval = None;
    let found = differ(now, was, &mut interval);
    (found, interval)
}

fn differ(now: &WorkbenchRecord, was: &WorkbenchRecord, interval: &mut Option<WorkbenchInterval>) -> Option<RunError> {
    let diverged = |message: String, t: Option<Seconds>| {
        Some(RunError {
            code: N005,
            message,
            t,
            at: None,
        })
    };
    // A sparse record keeps each part's final step hash (`record()` seals it); one that does not was cut or its
    // state did not encode at the end.
    if was.hash_every != crate::log::HashEvery::Step {
        for part in was
            .instants
            .iter()
            .flat_map(|x| x.parts.iter().map(|(p, _)| p))
            .collect::<std::collections::BTreeSet<_>>()
        {
            let last = was
                .instants
                .iter()
                .rev()
                .find_map(|x| x.parts.iter().find(|(p, _)| p == part).map(|(_, h)| (x.t, h)));
            if let Some((t, None)) = last {
                return diverged(
                    format!(
                        "the record keeps no state hash for part `{part}`'s final step at {}",
                        t.text()
                    ),
                    Some(t),
                );
            }
        }
    }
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
        // a part's hash is compared where the record kept one
        let same = a.parts.len() == b.parts.len()
            && a.parts
                .iter()
                .zip(&b.parts)
                .all(|((p, x), (q, y))| p == q && (y.is_none() || x == y));
        if !same {
            let names = |x: &InstantHash| x.parts.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
            let differ: Vec<String> = a
                .parts
                .iter()
                .filter(|(p, x)| !b.parts.iter().any(|(q, y)| p == q && (y.is_none() || x == y)))
                .map(|(p, _)| p.clone())
                .collect();
            if let Some(p) = differ.first()
                && names(a) == names(b)
            {
                *interval = Some(interval_of(now, was, k, p));
            }
            return diverged(
                format!(
                    "at {}: the parts {:?} stepped (the record: {:?}); differing: {}{}",
                    a.t.text(),
                    names(a),
                    names(b),
                    differ.join(", "),
                    interval.as_ref().map_or(String::new(), |i| interval_text(i, was)),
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

/// The first step two runs of one interval made different states at: the part, and the instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartStepDifference {
    pub part: String,
    /// The instant's place among the run's instants, and its stamp.
    pub instant: usize,
    pub t: Seconds,
    pub first: Option<[u8; 32]>,
    pub second: Option<[u8; 32]>,
}

/// `crate::bisect` for a workbench: reruns `interval` of two replays, hashing every step of its part in it and none
/// before, and names the first instant their part hashes differ at; `None` when they agree through all of it. Each run
/// is started by `replay_workbench`'s own start (`WorkbenchRun::start` or `start_source`) from its record, nothing
/// logged yet.
pub fn bisect_workbench<'a, 'b>(
    (mut a, ra): (WorkbenchRun<'a>, &WorkbenchRecord),
    (mut b, rb): (WorkbenchRun<'b>, &WorkbenchRecord),
    compose: Option<Compose<'_>>,
    interval: &WorkbenchInterval,
) -> Result<Option<PartStepDifference>, RunError> {
    let mut hashed = Vec::new();
    let mut once = |run: &mut WorkbenchRun<'_>, record: &WorkbenchRecord| -> Result<(), RunError> {
        // the plan: the interval's steps of the part, and no other step
        let plan: Vec<InstantHash> = record
            .instants
            .iter()
            .enumerate()
            .map(|(k, x)| InstantHash {
                t: x.t,
                parts: x
                    .parts
                    .iter()
                    .map(|(p, _)| {
                        (
                            p.clone(),
                            (*p == interval.part && (interval.first..=interval.last).contains(&k)).then_some([0; 32]),
                        )
                    })
                    .collect(),
            })
            .collect();
        run.set_hash_plan_from(&plan);
        feed(run, record, compose)?;
        run.run_logged_until(record.t);
        hashed.push(run.record().instants);
        Ok(())
    };
    once(&mut a, ra)?;
    once(&mut b, rb)?;
    let (x, y) = (&hashed[0], &hashed[1]);
    let at = |v: &Vec<InstantHash>, k: usize| {
        v.get(k)
            .and_then(|i| i.parts.iter().find(|(p, _)| *p == interval.part).map(|(_, h)| *h))
    };
    for k in interval.first..=interval.last {
        let (p, q) = (at(x, k), at(y, k));
        if p != q {
            let t = x.get(k).or(y.get(k)).map_or(interval.through, |i| i.t);
            return Ok(Some(PartStepDifference {
                part: interval.part.clone(),
                instant: k,
                t,
                first: p.flatten(),
                second: q.flatten(),
            }));
        }
    }
    Ok(None)
}
