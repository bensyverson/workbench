//! What was handed to a performer outside the run worker, as the editor core remembers it (bench/HOST.md
//! `[host.outcome]`): one `LogEntry` each, made by the run worker, kept before the request is performed, and given back
//! with a recovery job so that nothing in it is performed again. It carries its run's number and file, the list of
//! destinations that run may call, and the request's bytes, so that it stands alone when the log's tail never arrived.
//! Once the kept log holds its outcome it is dropped, the latest instant's apart: that one says how far the run had
//! handed over.

use super::log::{Start, log_kind, start_of};
use super::writes;
use wb_abi::LogEntry;
use wb_base::{Value, canonical, parse};
use wb_run::{Asked, Seconds};

/// One request handed to a performer.
#[derive(Clone, Debug)]
pub(crate) struct Handed {
    /// The run it was made by (the start entry's number).
    pub run: u32,
    /// The file the run was opened from.
    pub file: String,
    /// How often the run's state had started over (`writes::Era`).
    pub restarts: u32,
    /// The `RunJob::opens` last heard of when it was handed over.
    pub opens: u32,
    /// The worker's tag for it: a worker's only grow, so a message handed over twice is refused.
    pub tag: u32,
    /// The instant of the step that pushed it.
    pub t: Seconds,
    pub port: String,
    /// The event input its outcome goes to.
    pub answers: String,
    pub request: Value,
    /// The destinations the run may call.
    pub destinations: Vec<Value>,
    /// A workbench's run made it: it is not recovered, so the request is not kept.
    pub workbench: bool,
}

impl Handed {
    pub fn of(asked: &Asked, run: u32, opens: u32, file: &str, tag: u32, destinations: Vec<Value>) -> Handed {
        Handed {
            run,
            restarts: asked.restarts,
            opens,
            file: file.to_owned(),
            tag,
            t: asked.t,
            port: asked.port.clone(),
            answers: asked.answers().to_owned(),
            request: asked.request.clone(),
            destinations,
            workbench: false,
        }
    }

    pub fn entry(&self) -> LogEntry {
        let mut fields = vec![
            ("T", Value::string(self.t.text())),
            ("answers", Value::string(self.answers.clone())),
            ("request", self.request.clone()),
            ("run", Value::Number(f64::from(self.run))),
            ("restarts", Value::Number(f64::from(self.restarts))),
            ("file", Value::string(self.file.clone())),
            ("opens", Value::Number(f64::from(self.opens))),
            ("tag", Value::Number(f64::from(self.tag))),
            ("endpoints", Value::Array(self.destinations.clone())),
        ];
        fields.extend(wb_run::blobs::of_value(&self.request).map(|b| ("blobs", b)));
        fields.extend(self.workbench.then_some(("workbench", Value::Bool(true))));
        LogEntry {
            stamp: (self.t.as_f64() * 1000.0).round().max(0.0) as u64,
            kind: log_kind::HANDED,
            name: self.port.clone(),
            value: canonical(&Value::object(fields)),
        }
    }

    /// The request an entry holds, its bytes held again; `None` for an entry that is none or does not read.
    pub fn read(e: &LogEntry) -> Option<Handed> {
        if e.kind != log_kind::HANDED {
            return None;
        }
        let j = parse(&e.value).ok()?;
        wb_run::blobs::read_json(j.get("blobs")).ok()?;
        Some(Handed {
            run: j.get("run").and_then(Value::as_f64).unwrap_or(0.0) as u32,
            restarts: j.get("restarts").and_then(Value::as_f64).unwrap_or(0.0) as u32,
            file: j.get("file")?.as_str()?.to_owned(),
            opens: j.get("opens").and_then(Value::as_f64).unwrap_or(0.0) as u32,
            tag: j.get("tag").and_then(Value::as_f64)? as u32,
            t: j.get("T").and_then(Value::as_str).and_then(Seconds::parse)?,
            port: e.name.clone(),
            answers: j.get("answers")?.as_str()?.to_owned(),
            request: j.get("request")?.clone(),
            destinations: j.get("endpoints")?.as_array()?.to_vec(),
            workbench: matches!(j.get("workbench"), Some(Value::Bool(true))),
        })
    }
}

/// The entry that says a branch left the history after `at` (`None`: all of it).
pub(crate) fn forget_entry(at: Option<Seconds>) -> LogEntry {
    let after = at.map_or(Value::Null, |t| Value::string(t.text()));
    LogEntry {
        stamp: 0,
        kind: log_kind::FORGET,
        name: String::new(),
        value: canonical(&Value::object([("after", after)])),
    }
}

/// Takes what a log tail says of the requests handed over out of it, and applies it to `handed`: a branch forgets
/// those of the history it left, a new run those of the run before it.
pub(crate) fn apply_tail(handed: &mut Vec<LogEntry>, cut_to: u32, entries: &mut Vec<LogEntry>) {
    entries.retain(|e| {
        if e.kind != log_kind::FORGET {
            return true;
        }
        let after = parse(&e.value).ok().and_then(|j| {
            let after = j.get("after").and_then(Value::as_str)?;
            Seconds::parse(after)
        });
        handed.retain(|h| Handed::read(h).is_some_and(|h| after.is_some_and(|after| h.t <= after)));
        false
    });
    if cut_to == 0
        && let Some(Start { run, .. }) = entries.first().and_then(start_of)
    {
        handed.retain(|h| Handed::read(h).is_some_and(|h| h.run == run));
    }
}

/// Which of `handed` the logged outcomes in `entries` answer, each one an equal request on the same input, pushed
/// before the outcome arrived.
fn answered<'e>(handed: &[Handed], entries: impl Iterator<Item = &'e LogEntry>) -> Vec<bool> {
    let mut done = vec![false; handed.len()];
    for e in entries.filter(|e| e.kind == log_kind::EVENT) {
        let Ok(j) = parse(&e.value) else {
            continue;
        };
        let at = j.get("T").and_then(Value::as_str).and_then(Seconds::parse);
        let request = j.get("value").and_then(|v| {
            ["done", "refused", "failed"]
                .iter()
                .find_map(|c| v.get(c)?.get("request"))
        });
        let (Some(at), Some(request)) = (at, request) else {
            continue;
        };
        let request = writes::key(request);
        let found = handed
            .iter()
            .zip(&done)
            .position(|(h, done)| !done && h.answers == e.name && h.t < at && writes::key(&h.request) == request);
        if let Some(i) = found {
            done[i] = true;
        }
    }
    done
}

/// Those of `handed` with no outcome among `entries`.
pub(crate) fn unanswered<'e>(handed: Vec<Handed>, entries: impl Iterator<Item = &'e LogEntry>) -> Vec<Handed> {
    let done = answered(&handed, entries);
    handed
        .into_iter()
        .zip(done)
        .filter_map(|(h, done)| (!done).then_some(h))
        .collect()
}

/// Drops from `handed` what the outcomes new to the kept log answer, so that a run that polls keeps only what is out.
pub(crate) fn drop_answered<'e>(handed: &mut Vec<LogEntry>, new: impl Iterator<Item = &'e LogEntry>) {
    let new: Vec<&LogEntry> = new.filter(|e| e.kind == log_kind::EVENT).collect();
    if new.is_empty() {
        return;
    }
    let read: Vec<Handed> = handed.iter().filter_map(Handed::read).collect();
    if read.len() != handed.len() {
        return;
    }
    let done = answered(&read, new.into_iter());
    let latest = (0..read.len()).max_by_key(|&i| read[i].t);
    let mut at = 0;
    handed.retain(|_| {
        let keep = !done[at] || Some(at) == latest;
        at += 1;
        keep
    });
}
