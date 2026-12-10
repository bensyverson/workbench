//! The store of `persist` values as the run worker holds it (bench/HOST.md `[host.persist]`, `[host.store-places]`). The
//! page reads and writes the browser; this holds what it read, gives a new run its values before its first instant, and
//! says what to write: only from the live end, only what changed, and never over a store it could not read.
//!
//! One document per Program: an object by field name, a workbench's by `<part>.<field>`. Its key is the Program's name,
//! a workbench's the file's name. A field the document holds that the Program no longer keeps stays in it.

use super::{SessionRun, Taken, note};
use std::collections::BTreeMap;
use wb_abi::{Request, RunJob};
use wb_base::{Value, canonical};
use wb_host::{Capability, Place};
use wb_run::Kept;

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

    /// The document of `program`.
    pub(super) fn document(&self, program: &str) -> Option<&Value> {
        match &self.state {
            State::Ready(docs) => docs.get(if self.flat { FLAT } else { program }),
            _ => None,
        }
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
        for (name, value) in fields {
            doc.insert(name, value);
        }
        let doc = Value::Object(doc);
        self.out.push(Request::KeptSave {
            program: program.to_string(),
            bytes: canonical(&doc).into_bytes(),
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
            .then(|| self.keeper.document(name).cloned())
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
            && let Err(e) = live.restore_kept(doc)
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
        let (program, kept): (String, Vec<(String, Kept)>) = match (self.live.as_mut(), self.bench.as_mut()) {
            (Some(l), _) => (
                l.program().to_owned(),
                l.take_kept().into_iter().map(|k| (String::new(), k)).collect(),
            ),
            (None, Some(b)) => (self.name.clone(), b.take_kept()),
            (None, None) => return,
        };
        let mut fields = Vec::new();
        for (part, kept) in kept {
            match kept {
                Kept::Values(Value::Object(values)) => {
                    for (name, v) in values.iter() {
                        let name = match part.as_str() {
                            "" => name.clone(),
                            part => format!("{part}.{name}"),
                        };
                        fields.push((name, v.clone()));
                    }
                }
                Kept::Values(_) => {}
                Kept::TooBig(message) => self.keeper.out.push(Request::KeptRefused { message }),
            }
        }
        if !fields.is_empty() {
            self.keeper.keep(&program, fields);
        }
    }

    /// After a recovery's replay: what it stepped is not the person's doing and is not written, and a new worker, which
    /// no job of the host gate's went through, reads the store for the run it recovered.
    pub(super) fn after_recovery(&mut self) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        live.forget_stepped();
        if live.keeps_values() && self.host.place() != Place::Headless && !self.host.denies(Capability::Store) {
            self.keeper.ask();
        }
    }
}
