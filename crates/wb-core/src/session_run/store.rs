//! The store of `persist` values as the run worker holds it (bench/HOST.md `[host.persist]`, `[host.store-places]`). The
//! page reads and writes the browser; this holds what it read, gives a new run its values before its first instant, and
//! says what to write: only from the live end, only what changed, only a field the run's log says was read, and never a
//! document past the cap (`[host.persist-size]`).
//!
//! One document per Program: an object by field name, a workbench's by `<part>.<field>`. Its key is the Program's name,
//! a workbench's the file's name. A field the document holds that the Program no longer keeps stays in it.

use super::{SessionRun, Taken, note};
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

    fn ready(&self) -> bool {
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

    /// A text that does not check waits for nothing.
    pub(super) fn drop_held(&mut self) {
        self.held = None;
    }

    /// Writes the changed `fields` into `program`'s document and asks the page to keep it.
    fn keep(&mut self, program: &str, fields: Vec<(String, Value)>) {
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
        let doc = Value::Object(doc);
        let text = canonical(&doc);
        let bytes = text.len() as u64;
        if bytes > PERSIST_CAP {
            // the store keeps what it has: nothing is truncated into it
            self.unwritten.insert(key.to_string(), waiting);
            if !said {
                self.out.push(Request::KeptRefused {
                    message: format!(
                        "the kept values are {bytes} bytes of JSON, past the cap of {PERSIST_CAP}: they are not written"
                    ),
                });
            }
            return;
        }
        self.out.push(Request::KeptSave {
            program: program.to_string(),
            bytes: text.into_bytes(),
        });
        docs.insert(key.to_string(), doc);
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
            Some(docs) => self.keeper.state = State::Ready(docs),
            None => {
                self.keeper.state = State::Unreadable;
                self.keeper.out.push(Request::KeptRefused {
                    message: "The kept values could not be read, so nothing is kept this visit.".to_string(),
                });
            }
        }
        if let Some(mut job) = self.keeper.held.take() {
            // the held text is the one the editor holds (a text with errors drops it), so it is in force
            job.base_step = self.editor_step;
            let answer = self.take(&job, None);
            self.report_out = Some(answer.report);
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

    /// The word of the store on a text the host gate lets run: a page reads it before the first run that keeps values.
    pub(super) fn store_verdict(&mut self, job: &RunJob) -> Option<Taken> {
        if !self.host.keeps() || self.host.place() == Place::Headless || !self.keeper.hold(job) {
            return None;
        }
        Some(if self.live.is_some() || self.bench.is_some() {
            Taken::Kept
        } else {
            Taken::NoRun
        })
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
        let (program, kept): (String, Vec<(String, Value)>) = match (self.live.as_mut(), self.bench.as_mut()) {
            (Some(l), _) => (
                l.program().to_owned(),
                l.take_kept().into_iter().map(|k| (String::new(), k)).collect(),
            ),
            (None, Some(b)) => (self.name.clone(), b.take_kept()),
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
            self.keeper.keep(&program, fields);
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
