//! Rebuilds (the retired JS run module's "Rebuilds land between instants", "Text edits on the timeline", build-time
//! params): a `rebuild` input puts new entry text in force, a param input that build-time constants
//! read builds the Program again, and either is all or none: a build that fails changes nothing and
//! is reported. An unchanged build key keeps the Program and the revision.

use super::epoch::{Fresh, Given, build_epoch};
use super::{Logged, Run, RunError, RunOptions, Via, nominal_frame, refuse};
use crate::build_event::{Boundary, BuildEvent, EventNote, StateFate};
use crate::build_key::Reads;
use crate::build_key::{Build, BuildSpec, RecordingSources, Revision, entry_of, scope_of};
use crate::codes::*;
use crate::log::{Input, InputKind};
use crate::ports::PortKind;
use crate::seconds::Seconds;
use crate::source::Source;
use crate::text::Text;
use bench_check::{Checked, check};
use bench_eval::CheckedRef;
use bench_rt::Val;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wb_base::Severity;

/// Whether `n`, a name an each port's entry is keyed by, is one of `names`.
fn declared(names: &[String], n: &Val) -> bool {
    matches!(n, Val::Str(s) if names.iter().any(|x| x == s.as_str()))
}

/// Something the run noted and went on: a rebuild that failed, an input a rebuild made unreadable,
/// a record a rebuild dropped. `param` is the param a note is about.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub code: &'static str,
    pub t: Seconds,
    pub message: String,
    pub param: Option<String>,
}

/// What building a candidate came to.
pub(super) enum Tried<'a> {
    /// The key is the running one's (a text), or no constant reads the param.
    Same,
    Fresh(Option<Build>, Box<Fresh<'a>>),
    Failed(Option<Build>, RunError),
}

/// The last candidate tried (`text` none for a param's), with the params it was built with and the
/// build in force it was judged against (`Same` means the key of that one, so a rewind that brings
/// another build back makes the candidate stale).
pub(super) struct Trial<'a> {
    pub(super) epoch: usize,
    pub(super) text: Option<Text>,
    /// The version of the files the text was tried against.
    pub(super) version: String,
    pub(super) set: Vec<(String, f64)>,
    pub(super) targets: super::target::Targets,
    pub(super) tried: Tried<'a>,
}

/// One check of a rebuild's text, shared by the parts of a composed run that try it together
/// (`WorkbenchRun::prepare`): each part is built from the whole file, so each would check the
/// same text against the same files. Keyed by the files (the provider, by address: the memo lives
/// only while the parts try the one text, so every provider it saw is alive), the entry's path and
/// the text. It also carries the first states composing the text made (`FirstState`), which a
/// part's build of the same files takes instead of evaluating `init` again.
#[derive(Default)]
pub(crate) struct SharedCheck {
    last: RefCell<Option<CheckKey>>,
    first: crate::FirstStates,
}

struct CheckKey {
    provider: *const (),
    entry: String,
    text: String,
    ck: Rc<Checked>,
    reads: Reads,
}

impl SharedCheck {
    /// A shared check whose parts may start on the states in `first`.
    pub(crate) fn with_first(first: crate::FirstStates) -> SharedCheck {
        SharedCheck {
            first,
            ..SharedCheck::default()
        }
    }

    /// The check of `text` at `entry` against `provider`, and what it read: the one made before
    /// for the same files and text, else a new one.
    fn check(&self, provider: &dyn bench_check::SourceProvider, entry: &str, text: &str) -> (Rc<Checked>, Reads) {
        let at = provider as *const dyn bench_check::SourceProvider as *const ();
        if let Some(k) = self.last.borrow().as_ref()
            && std::ptr::eq(k.provider, at)
            && k.entry == entry
            && k.text == text
        {
            return (k.ck.clone(), k.reads.clone());
        }
        let rec = RecordingSources::new(provider);
        let ck = Rc::new(check(entry, text, &rec));
        let reads = rec.reads();
        *self.last.borrow_mut() = Some(CheckKey {
            provider: at,
            entry: entry.to_string(),
            text: text.to_string(),
            ck: ck.clone(),
            reads: reads.clone(),
        });
        (ck, reads)
    }
}

/// The build of the Program `name` from the entry text `text` of `source`'s files, which the check `ck` read
/// (`reads`): a composed part's keys on its package's files (`scope_of`) and on the part of the entry its chain
/// reaches (`entry_of`), so an edit of another part's literal is none of its business.
fn build_of(name: &str, source: &Source, text: &str, budget: bench_eval::Budget, ck: &Checked, reads: Reads) -> Build {
    let params = ck.ok().then(|| crate::ports::param_names(ck));
    let entry = entry_of(
        &reads,
        source.scope.as_deref(),
        text,
        (name, &source.parts),
        params.as_ref(),
    );
    let mut spec = BuildSpec::new(name, source.entry_path, entry.as_deref().unwrap_or(text));
    spec.budget = budget;
    let (reads, packages) = scope_of(reads, &source.packages, source.scope.as_deref(), text, name);
    spec.packages = packages;
    Build::new(&spec, &reads)
}

fn failed_check(ck: &Checked) -> RunError {
    let msgs: Vec<String> = ck
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.severity == Severity::Error)
        .map(|d| format!("{} ({})", d.diagnostic.message, d.diagnostic.code))
        .collect();
    refuse(N022, format!("the text does not check: {}", msgs.join("; ")))
}

impl<'a> Run<'a> {
    /// Starts a run that can rebuild from text: checks `source`'s entry text through its provider,
    /// builds it and runs `init` as `start` does, and keeps the build key so a rebuild with the same
    /// key keeps the Program. Refused as `start` refuses, and N022 when the text does not check.
    pub fn start_source(source: &Source<'a>, name: &str, options: RunOptions<'a>) -> Result<Run<'a>, RunError> {
        Run::start_source_from(source, name, None, options)
    }

    /// `start_source`, starting on `first` (the state `init` gave on the same text, a composition's) instead of
    /// evaluating `init`, when it was made on the files this check reads and under the run's budget; otherwise as
    /// `start_source`.
    pub fn start_source_from(
        source: &Source<'a>,
        name: &str,
        first: Option<&crate::FirstState>,
        options: RunOptions<'a>,
    ) -> Result<Run<'a>, RunError> {
        Run::start_shared(source, name, first, &SharedCheck::default(), options)
    }

    /// `start_source_from`, with the text's check taken from (or put in) `shared`: the parts of a composed run
    /// start on one text, and share its check.
    pub(crate) fn start_shared(
        source: &Source<'a>,
        name: &str,
        first: Option<&crate::FirstState>,
        shared: &SharedCheck,
        options: RunOptions<'a>,
    ) -> Result<Run<'a>, RunError> {
        let (ck, reads) = shared.check(source.provider, source.entry_path, source.entry_text);
        let build = build_of(name, source, source.entry_text, options.budget, &ck, reads);
        if !ck.ok() {
            return Err(failed_check(&ck));
        }
        let mut fresh = build_epoch(
            ck.into(),
            name,
            options.budget,
            options.pacing,
            (options.engine, options.compiler, options.c),
            &[],
            Given {
                first,
                ..Given::default()
            },
        )?;
        fresh.epoch.build = Some(build);
        super::refuse_unoffered(&fresh.epoch.ck, &fresh.epoch.lang, options.offers)?;
        Ok(Run::from_fresh(fresh, name, options, Some(source.clone())))
    }

    /// Gives the run the files of version `label`, which a rebuild input names (`Input::name`) to be
    /// built against them. The files must live as long as the run: a rewind and a replay build from
    /// every version the log names. Has no effect on a run that cannot rebuild from text.
    pub fn add_version(&mut self, label: &str, provider: &'a dyn bench_check::SourceProvider) {
        if let Some(source) = self.source.as_mut() {
            source.versions.insert(label.to_string(), provider);
        }
    }

    /// Takes back the files of version `label` that `add_version` gave, and the build tried on them: for a host
    /// whose rebuild on those files was refused (`prepare_rebuild_in`), which must judge the parts on them and
    /// so is given them first. Only for a version no logged input names: a rewind and a replay need each the
    /// log names, so the host calls this before any rebuild is logged against it.
    pub fn remove_version(&mut self, label: &str) {
        if let Some(source) = self.source.as_mut() {
            source.versions.remove(label);
        }
        let tried_on_it = self.trial.borrow().as_ref().is_some_and(|t| t.version == label);
        if tried_on_it {
            self.trial.borrow_mut().take();
        }
    }

    /// How many times the build has changed, from 1: a text with another key, or a param that
    /// build-time constants read.
    pub fn revision(&self) -> u32 {
        self.cur.revision
    }

    /// How many builds besides the one in force the run keeps, for a rewind to bring back.
    pub fn parked_builds(&self) -> usize {
        self.parked.len()
    }

    /// The checked text the build in force is of.
    pub fn checked(&self) -> &CheckedRef<'a> {
        &self.cur.ck
    }

    /// The checked entry text `text`, when a build the run holds (the one in force, or a parked one
    /// a rewind may bring back) is of it: a host that needs it too shares it instead of checking
    /// the text again. Only a run that rebuilds from text knows its entry text.
    pub fn checked_of(&self, text: &str) -> Option<CheckedRef<'a>> {
        let start = self.source.as_ref()?.entry_text;
        std::iter::once(&self.cur)
            .chain(&self.parked)
            .find(|e| e.text.as_deref().unwrap_or(start) == text)
            .map(|e| e.ck.clone())
    }

    /// The entry text the last rebuild that changed the build put in force; `None` before any.
    pub fn edited(&self) -> Option<&str> {
        self.cur.text.as_deref()
    }

    /// The build key in force, for a run that rebuilds from text.
    pub fn build_key(&self) -> Option<&crate::build_key::BuildKey> {
        self.cur.build.as_ref().map(|b| &b.key)
    }

    /// One event for each rebuild that landed, a failed one and a same-key one included.
    pub fn build_events(&self) -> &[BuildEvent] {
        &self.build_events
    }

    /// What the run noted and went on from, in order; a rewind takes back what came after it.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub(super) fn note(&mut self, code: &'static str, t: Seconds, message: String, param: Option<String>) {
        self.notes.push(Note {
            code,
            t,
            message,
            param,
        });
    }

    /// Whether the run would put `input` in force, with no effect: false where `refusal` refuses it,
    /// and for a rebuild that would be logged and fail (tried now, init and all; the build is kept
    /// for the rebuild that follows).
    pub fn takes(&self, input: &Input) -> bool {
        self.fault_of(input).is_none()
    }

    /// Why `takes` is false: the refusal, or the error a rebuild would fail with.
    pub(crate) fn fault_of(&self, input: &Input) -> Option<RunError> {
        self.fault_of_shared(input, &SharedCheck::default())
    }

    /// `fault_of`, with the text's check taken from (or put in) `shared`.
    pub(crate) fn fault_of_shared(&self, input: &Input, shared: &SharedCheck) -> Option<RunError> {
        if let Some(e) = self.refusal(input) {
            return Some(e);
        }
        match (input.kind, input.text()) {
            (InputKind::Rebuild, Some(text)) => {
                let tried = self.tried(&input.name, text, shared);
                let fault = match &tried {
                    Tried::Failed(_, e) => Some(e.clone()),
                    _ => None,
                };
                self.remember(&input.name, Some(text), tried);
                fault
            }
            _ => None,
        }
    }

    /// Whether `rebuild_now(text)` would be refused, with nothing moved: the checks and the build it
    /// would make, tried now (the build is kept for the `rebuild_now` that follows, which then cannot
    /// refuse on the text). The error is the one `rebuild_now` would return.
    pub fn prepare_rebuild(&self, text: &str) -> Result<(), RunError> {
        let input = Input::rebuild(self.rebuild_stamp(), text);
        self.check_input(&input)?;
        let held = input.text().expect("a rebuild holds its text");
        let tried = self.tried("", held, &SharedCheck::default());
        let fault = match &tried {
            Tried::Failed(_, e) => Some(e.clone()),
            _ => None,
        };
        self.remember("", Some(held), tried);
        fault.map_or(Ok(()), Err)
    }

    /// An edit at once: puts `text` in force at the next stamp the run can take (its T, or a
    /// millisecond past the last instant when one ran there), dropping the later history. All or
    /// none: when it would fail the error comes back and the run, its log and its history are as
    /// before. A host that must change things only for an edit that will land calls `prepare_rebuild` first.
    pub fn rebuild_now(&mut self, text: &str) -> Result<(), RunError> {
        self.prepare_rebuild(text)?;
        let stamp = self.rebuild_stamp();
        self.drop_later();
        self.log_entry(Logged {
            input: Input::rebuild(stamp, text),
            via: Via::Own,
        });
        let jumps = self.jumps;
        let ran = self.run_until(stamp);
        self.jumps = jumps;
        ran
    }

    fn rebuild_stamp(&self) -> Seconds {
        match self.last_instant {
            Some(last) if last >= self.t => last.plus(Seconds::MILLI).unwrap_or(last),
            _ => self.t,
        }
    }

    fn set_list(&self) -> Vec<(String, f64)> {
        self.set_params.iter().map(|(n, x)| (n.clone(), *x)).collect()
    }

    fn remember(&self, version: &str, text: Option<&Text>, tried: Tried<'a>) {
        *self.trial.borrow_mut() = Some(Trial {
            epoch: self.cur.id,
            text: text.cloned(),
            version: version.to_string(),
            set: self.set_list(),
            targets: self.targets.clone(),
            tried,
        });
    }

    /// The candidate for `text` under the params now set: the one tried last when it is the same.
    fn tried(&self, version: &str, text: &Text, shared: &SharedCheck) -> Tried<'a> {
        let set = self.set_list();
        if let Some(t) = self.trial.borrow_mut().take()
            && t.epoch == self.cur.id
            && t.text.as_ref() == Some(text)
            && t.version == version
            && t.set == set
            && t.targets == self.targets
        {
            return t.tried;
        }
        self.try_text(version, text, &set, shared)
    }

    fn try_text(&self, version: &str, held: &Text, set: &[(String, f64)], shared: &SharedCheck) -> Tried<'a> {
        let made = held.get();
        let text: &str = &made;
        let Some(src) = self.source.as_ref() else {
            return Tried::Failed(None, refuse(N024, "the run has no source to rebuild from"));
        };
        let Some(provider) = src.provider_in(version) else {
            return Tried::Failed(
                None,
                refuse(
                    N024,
                    format!("the run holds no files of the version `{version}` to rebuild from"),
                ),
            );
        };
        let (ck, reads) = shared.check(provider, src.entry_path, text);
        let build = build_of(&self.name, src, text, self.budget, &ck, reads);
        if self.cur.build.as_ref().is_some_and(|b| b.key == build.key) {
            return Tried::Same;
        }
        if !ck.ok() {
            return Tried::Failed(Some(build), failed_check(&ck));
        }
        match build_epoch(
            ck.into(),
            &self.name,
            self.budget,
            self.pacing,
            (self.engine, self.compiler, self.c),
            set,
            Given {
                first: shared.first.get(&self.name),
                targets: &self.targets,
                ..Given::default()
            },
        ) {
            Ok(mut f) => {
                f.epoch.build = Some(build.clone());
                f.epoch.text = Some(text.to_string());
                Tried::Fresh(Some(build), Box::new(f))
            }
            Err(e) => Tried::Failed(Some(build), e),
        }
    }

    /// Applies the logged input `i` at the instant `t`, as the build in force reads it; one that no
    /// longer reads (a rebuild changed the ports or the param) is noted and dropped.
    pub(super) fn apply(&mut self, i: usize, t: Seconds) {
        let input = self.log[i].input.clone();
        match input.kind {
            InputKind::Rebuild => self.apply_rebuild(i, t, &input),
            InputKind::Param => self.apply_param(i, t, &input),
            InputKind::Frame => self.apply_frame(&input),
            InputKind::Target => self.apply_target(i, t, &input),
            InputKind::Event | InputKind::Value => {
                if self.log[i].via == Via::Forwarded
                    && let Some(e) = self.wired_refusal(&input.name)
                {
                    self.drop_note(i, e.code, t, format!("an input is dropped: {}", e.message), None);
                    return;
                }
                let (mut queues, mut values) = (std::mem::take(&mut self.queues), std::mem::take(&mut self.values));
                let done = self.apply_io(&input, &mut queues, &mut values);
                (self.queues, self.values) = (queues, values);
                if let Err(e) = done {
                    self.drop_note(i, e.code, t, format!("an input is dropped: {}", e.message), None);
                }
            }
        }
    }

    pub(super) fn revision_pair(&self) -> Option<(Revision, Build)> {
        let build = self.cur.build.clone()?;
        Some((
            Revision {
                key: build.key.clone(),
                number: self.cur.revision,
            },
            build,
        ))
    }

    fn apply_rebuild(&mut self, i: usize, t: Seconds, input: &Input) {
        let Some(text) = input.text() else {
            return;
        };
        let tried = self.tried(&input.name, text, &SharedCheck::default());
        let Some((rev, was)) = self.revision_pair() else {
            return;
        };
        let boundary = Boundary {
            after: self.last_instant,
            before: t,
        };
        let event = |attempt: &Build, ok: bool, diagnostics: Vec<String>| {
            BuildEvent::new(
                &self.name,
                boundary,
                (&rev, &was),
                attempt,
                ok,
                EventNote {
                    consumers: Vec::new(),
                    diagnostics,
                    input: Some(i),
                },
            )
        };
        match tried {
            Tried::Same | Tried::Fresh(None, _) | Tried::Failed(None, _) => {
                let ev = event(&was, true, Vec::new());
                self.build_events.push(ev);
            }
            Tried::Failed(Some(b), e) => {
                let ev = event(&b, false, vec![e.message.clone()]);
                self.build_events.push(ev);
                self.note(
                    e.code,
                    t,
                    format!("a rebuild failed and changed nothing: {}", e.message),
                    None,
                );
            }
            Tried::Fresh(Some(b), f) => {
                let mut ev = event(&b, true, Vec::new());
                ev.state = self.install(*f, t, true);
                self.build_events.push(ev);
            }
        }
    }

    /// Puts a build in force at the instant `t`: init has run on it (the state is its), the waiting
    /// records and value inputs are carried over by name (one that no longer reads is dropped and
    /// noted), a run that stopped is running again, and a new clock's grid starts at `t`.
    ///
    /// With `keep` (an edit taken in place) the old state goes into the new build when the state
    /// record's type is the same, and init's state is dropped; else `init`'s state stands. A field
    /// holding a name the edited Program no longer declares loses only what no longer reads — a list,
    /// set or map keeps the rest in order, anything else takes init's — and is noted (N027).
    /// The mark in `rebuild_inits` is the hash of the state left in force, so a replay that chooses
    /// otherwise diverges.
    ///
    /// `None` when the state the last step made does not encode: its hash is kept before the state goes, so
    /// the run stops there (N004, as after a step) with the old build in force.
    pub(super) fn install(&mut self, mut fresh: Fresh<'a>, t: Seconds, keep: bool) -> Option<StateFate> {
        // The state the last step made is about to go: its hash is kept now if the run kept none.
        if self.seal_or_stop(t).is_err() {
            return None;
        }
        let (fate, stale) = if keep {
            fresh.keep_state_of(&self.cur, &self.name)
        } else {
            (StateFate::Init, Vec::new())
        };
        for why in stale {
            self.note(N027, t, why, None);
        }
        let Fresh {
            mut epoch,
            misfit,
            mut hash,
            lost: unread,
        } = fresh;
        // `init`'s state takes over the `keep` fields of the state it replaces (`[host.keep]`)
        if fate == StateFate::Init {
            let (puts, lost) = super::kept::carried(&self.cur, &epoch, &self.name);
            for why in lost {
                self.note(N027, t, why, None);
            }
            if !puts.is_empty() {
                match super::kept::put_fields(&mut epoch, puts) {
                    Ok(()) => hash = epoch.engine.hash().unwrap_or(hash),
                    Err(why) => self.note(N027, t, why, None),
                }
            }
        }
        // `init`'s state takes over what is kept (`[host.persist]`); a kept state holds it already
        if fate == StateFate::Init
            && let Some(values) = super::kept::kept_of(&self.cur)
            && !epoch.lang.kept.is_empty()
        {
            match super::kept::put_kept(&mut epoch, &self.name, &values) {
                Ok(dropped) => {
                    for why in dropped {
                        self.note(N027, t, why, None);
                    }
                    hash = epoch.engine.hash().unwrap_or(hash);
                }
                Err(why) => self.note(N027, t, why, None),
            }
        }
        self.rebuild_inits.push(hash);
        if fate == StateFate::Init {
            self.restarts.push(t);
        }
        self.rebuild_params
            .push((t, crate::log::params_hash(&epoch.param_numbers())));
        epoch.id = self.next_epoch;
        self.next_epoch += 1;
        epoch.revision = self.cur.revision + 1;
        for (name, why) in misfit {
            self.set_params.remove(&name);
            self.note(
                N008,
                t,
                format!("the rebuilt Program does not take the param `{name}`'s value: {why}"),
                Some(name),
            );
        }
        for (address, code, message) in unread {
            self.targets.retain(|(a, _)| *a != address);
            self.note(code, t, message, Some(address));
        }
        // `init` ran on every target in force
        self.retarget = false;
        let n = epoch.lang.ports.len();
        let mut queues = vec![VecDeque::new(); n];
        let mut values = vec![None; n];
        let mut dropped = vec![0; n];
        let mut lost = Vec::new();
        for (i, port) in self.cur.lang.ports.iter().enumerate() {
            let Some(j) = epoch.lang.ports.iter().position(|q| q.name == port.name) else {
                if !self.queues[i].is_empty() {
                    lost.push(format!(
                        "the rebuilt Program has no input `{}`: {} waiting records dropped",
                        port.name,
                        self.queues[i].len()
                    ));
                }
                continue;
            };
            let to = &epoch.lang.ports[j];
            let carry = |ty_from, ty_to, v: &bench_rt::Val| {
                let json = bench_eval::json::val_to_json(&self.cur.ck, ty_from, v).ok()?;
                epoch.json_to_val(&self.name, ty_to, &json).ok()
            };
            dropped[j] = self.dropped[i];
            match (&port.kind, &to.kind) {
                (
                    PortKind::EventIn { .. } | PortKind::EventLast { .. },
                    PortKind::EventIn { .. } | PortKind::EventLast { .. },
                ) => {
                    let mut gone = 0;
                    for (stamp, v) in &self.queues[i] {
                        match carry(port.item, to.item, v) {
                            Some(v) => queues[j].push_back((*stamp, v)),
                            None => gone += 1,
                        }
                    }
                    if gone > 0 {
                        lost.push(format!(
                            "`{}`: {gone} waiting records no longer read as the rebuilt Program's type and are dropped",
                            port.name
                        ));
                    }
                }
                (PortKind::Value { .. }, PortKind::Value { .. }) | (PortKind::Wall { .. }, PortKind::Wall { .. }) => {
                    values[j] = self.values[i].as_ref().and_then(|v| carry(port.ty, to.ty, v));
                }
                // A port per declared name: each waiting record keeps its name, and each held
                // value its entry, when the rebuilt Program still declares the name and the value
                // still reads.
                (PortKind::EventEach { .. }, PortKind::EventEach { names, .. }) => {
                    let mut gone = 0;
                    for (stamp, v) in &self.queues[i] {
                        let kept = match v {
                            Val::Tuple(pair) => match pair.as_slice() {
                                [n, rec] if declared(names, n) => carry(port.item, to.item, rec)
                                    .map(|r| Val::Tuple(std::rc::Rc::new(vec![n.clone(), r]))),
                                _ => None,
                            },
                            _ => None,
                        };
                        match kept {
                            Some(v) => queues[j].push_back((*stamp, v)),
                            None => gone += 1,
                        }
                    }
                    if gone > 0 {
                        lost.push(format!(
                            "`{}`: {gone} waiting records no longer read as the rebuilt Program's type or name and are dropped",
                            port.name
                        ));
                    }
                }
                (PortKind::ValueEach { .. }, PortKind::ValueEach { names, .. }) => {
                    if let Some(Val::Map(held)) = &self.values[i] {
                        let mut m = wb_base::OrderedMap::new();
                        let mut gone = 0;
                        for (k, v) in held.iter() {
                            match carry(port.item, to.item, v) {
                                Some(v) if declared(names, &k.0) => {
                                    m.insert(k.clone(), v);
                                }
                                _ => gone += 1,
                            }
                        }
                        if gone > 0 {
                            lost.push(format!(
                                "`{}`: {gone} values no longer read as the rebuilt Program's type or name and are dropped",
                                port.name
                            ));
                        }
                        values[j] = (!m.is_empty()).then(|| Val::Map(std::rc::Rc::new(m)));
                    }
                }
                _ => {}
            }
        }
        for message in lost {
            self.note(N001, t, message, None);
        }
        // An audio clock's T is samples made over the rate, exactly: a rebuild to another format starts its grid
        // where the old one stands (the next block it would have made), not at a multiple of the new period. The
        // origin follows from the log, so a replay lands on the same instants.
        let carried = match (self.cur.clock, epoch.clock) {
            (old @ super::Clock::Audio { .. }, new @ super::Clock::Audio { .. }) => {
                if old != new {
                    self.origin = self.grid_at().unwrap_or(t);
                    self.tick = 0;
                }
                true
            }
            _ => {
                self.origin = Seconds::ZERO;
                false
            }
        };
        self.tick = match epoch.clock {
            super::Clock::Audio { .. } if carried => self.tick,
            super::Clock::Tick(_) | super::Clock::Audio { .. } => epoch.clock.period().map_or(0, |p| t.grid_index(p)),
            super::Clock::Frame if self.pacing == super::Pacing::Display => {
                i64::from(!(self.stepped_at.is_none() && t == Seconds::ZERO))
            }
            super::Clock::Frame => t.grid_index(nominal_frame()),
            super::Clock::Demand => 0,
        };
        let old = std::mem::replace(&mut self.cur, epoch);
        self.parked.push(old);
        self.note_built();
        // A build no checkpoint stands on cannot be rewound to: a forward run of build-time param
        // moves would otherwise keep one Program per move.
        self.prune_parked();
        // A new state has read none of the held values: a demand Program steps to read them.
        self.read = match fate {
            StateFate::Kept => values.clone(),
            StateFate::Init => vec![None; n],
        };
        self.queues = queues;
        self.values = values;
        self.dropped = dropped;
        self.params_changed = false;
        self.stopped = None;
        self.rebase();
        Some(fate)
    }

    /// Brings the epoch `id` into force from the parked ones.
    pub(super) fn switch_to(&mut self, id: usize) {
        if self.cur.id == id {
            return;
        }
        if let Some(at) = self.parked.iter().position(|e| e.id == id) {
            std::mem::swap(&mut self.cur, &mut self.parked[at]);
        }
    }
}
