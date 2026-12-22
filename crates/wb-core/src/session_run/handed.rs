//! What was handed to a performer outside the run worker, as the editor core remembers it (bench/HOST.md
//! `[host.outcome]`): one `LogEntry` each, made by the run worker, kept before the request is performed, and given back
//! with a recovery job so that nothing in it is performed again. It carries its run's number and file, the list of
//! destinations that run may call, and the request's bytes, so that it stands alone when the log's tail never arrived.
//! Once the kept log holds its outcome a read is dropped, the latest instant's apart: that one says how far the run had
//! handed over. A write is kept for the run, as a branch can cut its outcome from the log at any time and a write not
//! remembered is told it never left; what is kept of an answered one is what matches it, without its request or bytes.

use super::log::{Start, log_kind, start_of, told_of};
use super::writes;
use wb_abi::LogEntry;
use wb_base::{Value, canonical, parse};
use wb_run::{Asked, Seconds, Told};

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
    /// What the request is to the tally (`writes::key`), which tells it from another.
    pub key: String,
    /// `None` for a write already answered: the replay of the log pushes it again.
    pub request: Option<Value>,
    /// The instant of the outcome an answered write took: that one heard again is no other write's.
    pub answered_at: Option<Seconds>,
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
            key: writes::key(&asked.request),
            request: Some(asked.request.clone()),
            answered_at: None,
            destinations,
            workbench: false,
        }
    }

    pub fn entry(&self) -> LogEntry {
        let mut fields = vec![
            ("T", Value::string(self.t.text())),
            ("answers", Value::string(self.answers.clone())),
            ("run", Value::Number(f64::from(self.run))),
            ("restarts", Value::Number(f64::from(self.restarts))),
            ("file", Value::string(self.file.clone())),
            ("opens", Value::Number(f64::from(self.opens))),
            ("tag", Value::Number(f64::from(self.tag))),
        ];
        if !self.destinations.is_empty() {
            fields.push(("endpoints", Value::Array(self.destinations.clone())));
        }
        if let Some(at) = self.answered_at {
            fields.push(("answered", Value::string(at.text())));
        }
        match &self.request {
            Some(request) => {
                fields.push(("request", request.clone()));
                fields.extend(wb_run::blobs::of_value(request).map(|b| ("blobs", b)));
            }
            None => fields.push(("key", Value::string(self.key.clone()))),
        }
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
        let request = j.get("request").cloned();
        let key = match &request {
            Some(request) => writes::key(request),
            None => j.get("key")?.as_str()?.to_owned(),
        };
        Some(Handed {
            run: j.get("run").and_then(Value::as_f64).unwrap_or(0.0) as u32,
            restarts: j.get("restarts").and_then(Value::as_f64).unwrap_or(0.0) as u32,
            file: j.get("file")?.as_str()?.to_owned(),
            opens: j.get("opens").and_then(Value::as_f64).unwrap_or(0.0) as u32,
            tag: j.get("tag").and_then(Value::as_f64)? as u32,
            t: j.get("T").and_then(Value::as_str).and_then(Seconds::parse)?,
            port: e.name.clone(),
            answers: j.get("answers")?.as_str()?.to_owned(),
            key,
            request,
            answered_at: j.get("answered").and_then(Value::as_str).and_then(Seconds::parse),
            destinations: j
                .get("endpoints")
                .and_then(Value::as_array)
                .unwrap_or_default()
                .to_vec(),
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

/// The instant of the outcome among `entries` that answers each of `handed`: an equal request on the same input, pushed
/// before the outcome arrived. One that `taken` already has an instant for takes no other.
///
/// With `new_only` the entries are those new to the kept log, and an outcome that took its write before takes none: one
/// a branch logged again, or one at the instant a write was answered at, sent again after a scrub cut it.
fn answered<'e>(
    handed: &[Handed],
    mut taken: Vec<Option<Seconds>>,
    new_only: bool,
    entries: impl Iterator<Item = &'e LogEntry>,
) -> Vec<Option<Seconds>> {
    let mut heard_again = vec![false; handed.len()];
    for e in entries.filter(|e| e.kind == log_kind::EVENT) {
        let Ok(j) = parse(&e.value) else {
            continue;
        };
        // the outcome of a write that was never handed over answers nothing that was
        let told = told_of(&j);
        if told == Told::Unsent || (new_only && told == Told::Again) {
            continue;
        }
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
        let same = |h: &Handed| h.answers == e.name && h.key == request;
        let again = handed
            .iter()
            .zip(&heard_again)
            .position(|(h, heard)| new_only && !heard && h.answered_at == Some(at) && same(h));
        if let Some(i) = again {
            heard_again[i] = true;
            continue;
        }
        let found = handed
            .iter()
            .zip(&taken)
            .position(|(h, taken)| taken.is_none() && h.t < at && same(h));
        if let Some(i) = found {
            taken[i] = Some(at);
        }
    }
    taken
}

/// Those of `handed` with no outcome among `entries`.
pub(crate) fn unanswered<'e>(handed: Vec<Handed>, entries: impl Iterator<Item = &'e LogEntry>) -> Vec<Handed> {
    let done = answered(&handed, vec![None; handed.len()], false, entries);
    handed
        .into_iter()
        .zip(done)
        .filter_map(|(h, done)| done.is_none().then_some(h))
        .collect()
}

/// Takes from `handed` what the outcomes new to the kept log answer, so that a run that polls keeps little more than
/// what is out: a read goes, a write loses its request.
pub(crate) fn drop_answered<'e>(handed: &mut Vec<LogEntry>, new: impl Iterator<Item = &'e LogEntry>) {
    let new: Vec<&LogEntry> = new.filter(|e| e.kind == log_kind::EVENT).collect();
    if new.is_empty() {
        return;
    }
    let mut read: Vec<Handed> = handed.iter().filter_map(Handed::read).collect();
    if read.len() != handed.len() {
        return;
    }
    // a write answered before takes no second outcome
    let before: Vec<Option<Seconds>> = read.iter().map(|h| h.answered_at).collect();
    let done = answered(&read, before.clone(), true, new.into_iter());
    let latest = (0..read.len()).max_by_key(|&i| read[i].t);
    for i in 0..read.len() {
        let write = read[i].request.as_ref().is_some_and(wb_host::writes);
        let answered = done[i].is_some() && before[i].is_none() && write;
        if answered {
            read[i].request = None;
            read[i].answered_at = done[i];
        }
        // the latest says which destinations a run with no log may call; one that was the latest says it no more
        let past = Some(i) != latest && read[i].request.is_none() && !read[i].destinations.is_empty();
        if past {
            read[i].destinations.clear();
        }
        if answered || past {
            handed[i] = read[i].entry();
        }
    }
    let mut at = 0;
    handed.retain(|_| {
        let h = &read[at];
        // only a read that was answered goes
        let keep = done[at].is_none() || Some(at) == latest || h.request.as_ref().is_none_or(wb_host::writes);
        at += 1;
        keep
    });
}
