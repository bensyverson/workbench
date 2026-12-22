//! The store of `persist` values as the run worker holds it (bench/HOST.md `[host.persist]`, `[host.store-places]`). The
//! page reads and writes the browser; this holds what it read, gives a new run its values before its first instant, and
//! says what to write: only from the live end, only what changed, only a field the run's log says was read, and never a
//! document past the cap (`[host.persist-size]`). A document past the cap only because it holds fields the Program no
//! longer keeps has those fields dropped and is written; the person is told which names went.
//!
//! One document per Program: an object by field name, a workbench's by `<part>.<field>`. Its key is the Program's name,
//! a workbench's the file's name. A field the document holds that the Program no longer keeps stays in it while the
//! document fits.

use super::{SessionRun, note};
use crate::live::Live;
use bench_check::PERSIST_CAP;
use std::collections::BTreeMap;
use wb_abi::{Request, RunJob};
use wb_base::{Value, canonical};
use wb_host::{Capability, Place};

/// While a clocked run plays, what changed is asked of it this often at most, in the page's milliseconds: a store is
/// written when the values settle, never at every step.
const KEEP_EVERY_MS: f64 = 500.0;

/// The key a headless session's one document is under (`--store`'s file).
const FLAT: &str = "";

#[derive(Clone, Debug, Default, PartialEq)]
enum State {
    /// Nothing read: a page asks when a run first needs it; headless keeps nothing.
    #[default]
    Unasked,
    /// `KEPT_LOAD` is out.
    Asked,
    /// The documents, by Program (headless: one, under [`FLAT`]).
    Ready(BTreeMap<String, Value>),
    /// The page could not read its store: nothing is restored and nothing is written.
    Unreadable,
}

/// Whether the store holds what a run keeps, for a request that changes something.
pub(super) enum Stored {
    Yes,
    /// Once save `seq` is confirmed, or for `None` once the store is read.
    After(Option<u32>),
    Never(String),
}

#[derive(Default)]
pub(super) struct Keeper {
    state: State,
    /// Whether `State::Ready` is the headless one document.
    flat: bool,
    /// The job held until the store is read.
    held: Option<RunJob>,
    /// What the next frame asks of the page.
    out: Vec<Request>,
    /// The page's clock when a playing run was last asked what to keep.
    asked_at: Option<f64>,
    /// The fields of a document that would have been past the cap, to go with its next write: a part that has stopped
    /// changing does not offer them again.
    unwritten: BTreeMap<String, BTreeMap<String, Value>>,
    /// By document key: how many writes were asked of the store, and the last one it confirmed. A key never
    /// written has nothing to confirm.
    written: BTreeMap<String, Written>,
    last_save: u32,
    /// The saves a confirmation was asked for and not heard: the save's number, its document and the write it covers.
    asked_saves: Vec<(u32, String, u64)>,
}

#[derive(Clone, Copy, Default)]
struct Written {
    writes: u64,
    confirmed: u64,
}

/// An object of objects, as the page hands its store over.
fn documents(bytes: &[u8]) -> Option<BTreeMap<String, Value>> {
    let Ok(Value::Object(all)) = wb_base::parse(std::str::from_utf8(bytes).ok()?) else {
        return None;
    };
    all.iter()
        .map(|(k, v)| matches!(v, Value::Object(_)).then(|| (k.clone(), v.clone())))
        .collect()
}

impl Keeper {
    pub(super) fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.out)
    }

    /// The document of `program` in a store that was read: empty when it holds none. `None` when it was not read.
    pub(super) fn document(&self, program: &str) -> Option<Value> {
        match &self.state {
            State::Ready(docs) => Some(
                docs.get(if self.flat { FLAT } else { program })
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Default::default())),
            ),
            _ => None,
        }
    }

    /// A new run offers its own values: what an earlier one could not write is gone.
    pub(super) fn forget_unwritten(&mut self) {
        self.unwritten.clear();
    }

    pub(super) fn ready(&self) -> bool {
        matches!(self.state, State::Ready(_))
    }

    /// Holds `job` until the store is read, asking for it once. False when there is nothing to wait for.
    fn hold(&mut self, job: &RunJob) -> bool {
        match self.state {
            State::Unasked => {
                self.state = State::Asked;
                self.out.push(Request::KeptLoad);
            }
            State::Asked => {}
            State::Ready(_) | State::Unreadable => return false,
        }
        self.held = Some(job.clone());
        true
    }

    /// Asks for the store with no job waiting on it.
    fn ask(&mut self) {
        if self.state == State::Unasked {
            self.state = State::Asked;
            self.out.push(Request::KeptLoad);
        }
    }

    fn key_of<'k>(&self, program: &'k str) -> &'k str {
        if self.flat { FLAT } else { program }
    }

    /// The save to wait on before `program`'s document is known to be stored; `None` when it is. A write asked and
    /// not confirmed (lost, failed, or still out) is asked again, this time for an answer.
    fn confirm(&mut self, program: &str) -> Option<u32> {
        let key = self.key_of(program).to_string();
        let w = self.written.get(&key).copied().unwrap_or_default();
        if w.writes == w.confirmed {
            return None;
        }
        if let Some((seq, ..)) = self.asked_saves.iter().find(|(_, k, n)| *k == key && *n == w.writes) {
            return Some(*seq);
        }
        self.last_save += 1;
        let next = self.last_save;
        self.asked_saves.push((next, key.clone(), w.writes));
        let queued = self.out.iter_mut().rev().find_map(|r| match r {
            Request::KeptSave { program: p, seq, .. } if p == program => Some(seq),
            _ => None,
        });
        match queued {
            Some(seq) => *seq = next,
            None => {
                if let State::Ready(docs) = &self.state
                    && let Some(doc) = docs.get(&key)
                {
                    self.out.push(Request::KeptSave {
                        program: program.to_string(),
                        bytes: canonical(doc).into_bytes(),
                        seq: next,
                    });
                }
            }
        }
        Some(next)
    }

    fn saved(&mut self, seq: u32, stored: bool) {
        let Some((_, key, writes)) = self.asked_saves.iter().find(|(s, ..)| *s == seq).cloned() else {
            return;
        };
        if stored {
            let w = self.written.entry(key.clone()).or_default();
            w.confirmed = w.confirmed.max(writes);
        }
        self.asked_saves.retain(|(s, k, _)| *k != key || *s > seq);
    }

    /// A text that does not check waits for nothing.
    pub(super) fn drop_held(&mut self) {
        self.held = None;
    }

    /// Writes the changed `fields` into `program`'s document and asks the page to keep it. `kept` are the field names
    /// the Program keeps now; a field the document holds outside them blocks a write past the cap and is then dropped.
    fn keep(&mut self, program: &str, fields: Vec<(String, Value)>, kept: &[String]) {
        let State::Ready(docs) = &mut self.state else {
            return;
        };
        let key = if self.flat { FLAT } else { program };
        let mut doc = match docs.get(key) {
            Some(Value::Object(o)) => o.clone(),
            _ => Default::default(),
        };
        let said = self.unwritten.contains_key(key);
        let mut waiting = self.unwritten.remove(key).unwrap_or_default();
        waiting.extend(fields);
        for (name, value) in &waiting {
            doc.insert(name.clone(), value.clone());
        }
        let mut text = canonical(&Value::Object(doc.clone()));
        if text.len() as u64 > PERSIST_CAP {
            // a field the Program no longer keeps blocks every later write: it goes, only when the document is past the
            // cap, and the person is told which names went
            let stale: Vec<String> = doc
                .iter()
                .map(|(name, _)| name.clone())
                .filter(|name| !kept.iter().any(|k| k == name))
                .collect();
            if !stale.is_empty() {
                for name in &stale {
                    doc.remove(name);
                }
                text = canonical(&Value::Object(doc.clone()));
                // said only when the write goes: one they still cannot fit is refused below, and nothing was dropped
                // into the store
                if text.len() as u64 <= PERSIST_CAP {
                    let names = stale
                        .iter()
                        .map(|name| format!("`{name}`"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    self.out.push(Request::KeptRefused {
                        message: format!("dropped {names}: the Program no longer keeps them"),
                    });
                }
            }
        }
        if text.len() as u64 > PERSIST_CAP {
            // the store keeps what it has: nothing is truncated into it
            self.unwritten.insert(key.to_string(), waiting);
            if !said {
                self.out.push(Request::KeptRefused {
                    message: format!(
                        "the kept values are {} bytes of JSON, past the cap of {PERSIST_CAP}: they are not written",
                        text.len()
                    ),
                });
            }
            return;
        }
        self.written.entry(key.to_string()).or_default().writes += 1;
        self.out.push(Request::KeptSave {
            program: program.to_string(),
            bytes: text.into_bytes(),
            seq: 0,
        });
        docs.insert(key.to_string(), Value::Object(doc));
    }
}

impl SessionRun {
    /// A headless session's store: the one document `--store` read (an empty object for a new file).
    pub fn with_store(mut self, document: Value) -> SessionRun {
        self.keeper.state = State::Ready(BTreeMap::from([(FLAT.to_string(), document)]));
        self.keeper.flat = true;
        self
    }

    /// The page's answer to `KEPT_LOAD`: its documents as one object by Program, or `None` when it could not read them.
    /// The held job is taken now, and its report goes to the editor core as a waiting job's does.
    pub fn kept_loaded(&mut self, documents_json: Option<&[u8]>) {
        match documents_json.and_then(documents) {
            Some(docs) => {
                // the page hands back what it was last given to keep, stored or not (web/keep.js `load`): a write
                // that may depend on a document waits until the store has taken it once
                for (key, doc) in &docs {
                    if matches!(doc, Value::Object(o) if o.iter().next().is_some()) {
                        self.keeper.written.entry(key.clone()).or_default().writes += 1;
                    }
                }
                self.keeper.state = State::Ready(docs);
            }
            None => {
                self.keeper.state = State::Unreadable;
                self.keeper.out.push(Request::KeptRefused {
                    message: "The kept values could not be read, so nothing is kept this visit.".to_string(),
                });
            }
        }
        if std::mem::take(&mut self.start_owed) {
            self.restore_live(&mut wb_abi::RunReport::default());
            self.run_start();
        }
        self.release_writes(None, Ok(()));
        self.answer_remembered();
        if let Some(mut job) = self.keeper.held.take() {
            // the held text is the one the editor holds (a text with errors drops it), so it is in force
            job.base_step = self.editor_step;
            let answer = self.take(&job, None);
            self.report_out = Some(answer.report);
        }
    }

    /// The page's answer to a `KEPT_SAVE` that asked for one: the write is stored, or why it is not.
    pub fn kept_saved(&mut self, seq: u32, outcome: Result<(), &str>) {
        self.keeper.saved(seq, outcome.is_ok());
        self.release_writes(Some(seq), outcome);
    }

    /// Whether the store holds the values the run keeps up to now; asks for it to be written and confirmed if not.
    pub(super) fn stored(&mut self) -> Stored {
        let (program, keeps) = match (&self.live, &self.bench) {
            (Some(l), _) => (l.program().to_owned(), l.keeps_values()),
            (None, Some(b)) => (self.name.clone(), !b.kept_fields().is_empty()),
            (None, None) => return Stored::Yes,
        };
        if !keeps {
            return Stored::Yes;
        }
        if self.host.denies(Capability::Store) {
            return Stored::Never("the store is denied here".to_string());
        }
        // a headless run with no `--store` has no store to wait for
        if self.host.place() == Place::Headless && !self.keeper.flat {
            return Stored::Yes;
        }
        match self.keeper.state {
            State::Unasked | State::Asked => {
                self.keeper.ask();
                Stored::After(None)
            }
            State::Unreadable => Stored::Never("the store could not be read".to_string()),
            State::Ready(_) => {
                // a recovered run has not said what it holds: what its replay stepped was offered to nobody
                if !self.replaying()
                    && std::mem::take(&mut self.offer_all)
                    && let Some(live) = self.live.as_mut()
                {
                    live.offer_kept();
                }
                self.collect_kept(true);
                let key = if self.keeper.flat { FLAT } else { &program };
                if self.keeper.unwritten.contains_key(key) {
                    return Stored::Never(format!("they are past the cap of {PERSIST_CAP} bytes"));
                }
                self.keeper
                    .confirm(&program)
                    .map_or(Stored::Yes, |seq| Stored::After(Some(seq)))
            }
        }
    }

    /// What a workbench opening from the file `name` starts on.
    pub(super) fn kept_for_start(&self, name: &str) -> Option<Value> {
        (!self.host.denies(Capability::Store))
            .then(|| self.keeper.document(name))
            .flatten()
    }

    /// Gives a Program's new run, before its first instant, what the store holds for it.
    pub(super) fn restore_live(&mut self, report: &mut wb_abi::RunReport) {
        if self.host.denies(Capability::Store) {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if let Some(doc) = self.keeper.document(live.program())
            && let Err(e) = live.restore_kept(&doc)
        {
            report.diags.push(note(
                e.code,
                format!("the kept values were not restored: {}", e.message),
            ));
        }
    }

    /// The kept values the run dropped (N027: another shape than the field's), as findings for the report.
    pub(super) fn kept_notes(&self) -> Vec<wb_abi::RunDiag> {
        let notes = match (&self.live, &self.bench) {
            (Some(l), _) => l.notes(),
            (None, Some(b)) => b.notes(),
            (None, None) => &[],
        };
        notes
            .iter()
            .filter(|n| n.code == wb_run::codes::N027)
            .map(|n| note(n.code, n.message.clone()))
            .collect()
    }

    /// Whether a text the host gate lets run is held for the store: a page reads it before the first run that keeps
    /// values.
    pub(super) fn store_verdict(&mut self, job: &RunJob) -> bool {
        self.host.keeps() && self.host.place() != Place::Headless && self.keeper.hold(job)
    }

    /// Asks the run what to keep and writes it into the store. `now` asks a playing run at once; otherwise it is asked
    /// at most every [`KEEP_EVERY_MS`].
    pub(super) fn collect_kept(&mut self, now: bool) {
        if !self.keeper.ready() || self.replaying() || self.host.denies(Capability::Store) {
            return;
        }
        if !now && self.wants_frames() {
            let clock = self.last_wall.unwrap_or(0.0);
            if self.keeper.asked_at.is_some_and(|at| clock - at < KEEP_EVERY_MS) {
                return;
            }
            self.keeper.asked_at = Some(clock);
        }
        let (program, kept, kept_now): (String, Vec<(String, Value)>, Vec<String>) =
            match (self.live.as_mut(), self.bench.as_mut()) {
                (Some(l), _) => (
                    l.program().to_owned(),
                    l.take_kept().into_iter().map(|k| (String::new(), k)).collect(),
                    l.kept_fields(),
                ),
                (None, Some(b)) => (self.name.clone(), b.take_kept(), b.kept_fields()),
                (None, None) => return,
            };
        let mut fields = Vec::new();
        for (part, kept) in kept {
            let Value::Object(values) = kept else {
                continue;
            };
            for (name, v) in values.iter() {
                let name = match part.as_str() {
                    "" => name.clone(),
                    part => format!("{part}.{name}"),
                };
                fields.push((name, v.clone()));
            }
        }
        if !fields.is_empty() {
            self.keeper.keep(&program, fields, &kept_now);
        }
    }

    /// A new worker's recovered run, which no job of the host gate's went through, reads the store if it keeps values.
    pub(super) fn ask_for_recovered(&mut self) {
        if self.live.as_ref().is_some_and(Live::keeps_values)
            && self.host.place() != Place::Headless
            && !self.host.denies(Capability::Store)
        {
            self.keeper.ask();
        }
    }

    /// After a recovery's replay: what it stepped is not the person's doing and is not written. An edit in the replayed
    /// log may be what made the run keep values.
    pub(super) fn after_recovery(&mut self) {
        if let Some(live) = self.live.as_mut() {
            live.forget_stepped();
        }
        self.ask_for_recovered();
    }
}
