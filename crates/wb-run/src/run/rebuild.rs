//! Rebuilds (kit/run's "Rebuilds land between instants", "Text edits on the timeline", build-time
//! params): a `rebuild` input puts new entry text in force, a param input that build-time constants
//! read builds the Program again, and either is all or none: a build that fails changes nothing and
//! is reported. An unchanged build key keeps the Program and the revision.

use super::epoch::{Fresh, build_epoch, override_of};
use super::{Logged, Run, RunError, RunOptions, nominal_frame, refuse};
use crate::build_event::{Boundary, BuildEvent, Cause, EventNote};
use crate::build_key::{Build, BuildSpec, RecordingSources, Revision};
use crate::codes::*;
use crate::log::{Input, InputKind};
use crate::ports::PortKind;
use crate::seconds::Seconds;
use crate::store::Source;
use bench_check::{Checked, check};
use bench_eval::Program;
use std::collections::VecDeque;
use wb_base::Severity;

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
    epoch: usize,
    text: Option<String>,
    set: Vec<(String, f64)>,
    tried: Tried<'a>,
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
    pub fn start_source(source: &Source<'a>, name: &str, options: RunOptions) -> Result<Run<'a>, RunError> {
        let rec = RecordingSources::new(source.provider);
        let ck = check(source.entry_path, source.entry_text, &rec);
        let mut spec = BuildSpec::new(name, source.entry_path, source.entry_text);
        spec.budget = options.budget;
        spec.packages = source.packages.clone();
        let build = Build::new(&spec, &rec.reads());
        if !ck.ok() {
            return Err(failed_check(&ck));
        }
        let ck = source.store.keep(ck);
        let mut fresh = build_epoch(ck, name, options.budget, options.pacing, &[])?;
        fresh.epoch.build = Some(build);
        Ok(Run::from_fresh(fresh, name, options, Some(source.clone())))
    }

    /// How many times the build has changed, from 1: a text with another key, or a param that
    /// build-time constants read.
    pub fn revision(&self) -> u32 {
        self.cur.revision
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
        if self.refusal(input).is_some() {
            return false;
        }
        match (input.kind, input.value.as_str()) {
            (InputKind::Rebuild, Some(text)) => {
                let tried = self.tried(text);
                let ok = !matches!(tried, Tried::Failed(..));
                self.remember(Some(text), tried);
                ok
            }
            _ => true,
        }
    }

    /// An edit at once: puts `text` in force at the next stamp the run can take (its T, or a
    /// millisecond past the last instant when one ran there), dropping the later history. All or
    /// none: when it would fail the error comes back and the run, its log and its history are as
    /// before.
    pub fn rebuild_now(&mut self, text: &str) -> Result<(), RunError> {
        let stamp = match self.last_instant {
            Some(last) if last >= self.t => last.plus(Seconds::MILLI).unwrap_or(last),
            _ => self.t,
        };
        let input = Input::rebuild(stamp, text);
        self.check_input(&input)?;
        let tried = self.tried(text);
        if let Tried::Failed(_, e) = &tried {
            let e = e.clone();
            self.remember(Some(text), tried);
            return Err(e);
        }
        self.remember(Some(text), tried);
        self.drop_later();
        self.log_entry(Logged { input });
        let jumps = self.jumps;
        let ran = self.run_until(stamp);
        self.jumps = jumps;
        ran
    }

    fn set_list(&self) -> Vec<(String, f64)> {
        self.set_params.iter().map(|(n, x)| (n.clone(), *x)).collect()
    }

    fn remember(&self, text: Option<&str>, tried: Tried<'a>) {
        *self.trial.borrow_mut() = Some(Trial {
            epoch: self.cur.id,
            text: text.map(str::to_string),
            set: self.set_list(),
            tried,
        });
    }

    /// The candidate for `text` under the params now set: the one tried last when it is the same.
    fn tried(&self, text: &str) -> Tried<'a> {
        let set = self.set_list();
        if let Some(t) = self.trial.borrow_mut().take()
            && t.epoch == self.cur.id
            && t.text.as_deref() == Some(text)
            && t.set == set
        {
            return t.tried;
        }
        self.try_text(text, &set)
    }

    fn try_text(&self, text: &str, set: &[(String, f64)]) -> Tried<'a> {
        let Some(src) = self.source.as_ref() else {
            return Tried::Failed(None, refuse(N010, "the run has no source to rebuild from"));
        };
        let rec = RecordingSources::new(src.provider);
        let ck = check(src.entry_path, text, &rec);
        let mut spec = BuildSpec::new(&self.name, src.entry_path, text);
        spec.budget = self.budget;
        spec.packages = src.packages.clone();
        let build = Build::new(&spec, &rec.reads());
        if self.cur.build.as_ref().is_some_and(|b| b.key == build.key) {
            return Tried::Same;
        }
        if !ck.ok() {
            return Tried::Failed(Some(build), failed_check(&ck));
        }
        let ck = src.store.keep(ck);
        match build_epoch(ck, &self.name, self.budget, self.pacing, set) {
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
            InputKind::Event | InputKind::Value => match self.resolve(&input) {
                Ok((target, value)) if input.kind == InputKind::Event => {
                    self.queues[target].push_back((input.t, value));
                }
                Ok((target, value)) => self.values[target] = Some(value),
                Err(e) => self.note(e.code, t, format!("an input is dropped: {}", e.message), None),
            },
        }
    }

    fn revision_pair(&self) -> Option<(Revision, Build)> {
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
        let text = input.value.as_str().unwrap_or_default();
        let tried = self.tried(text);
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
                let ev = event(&b, true, Vec::new());
                self.build_events.push(ev);
                self.install(*f, t);
            }
        }
    }

    /// A param input: set live when no constant reads it; otherwise the Program is built again with
    /// it (kit/run: a param build-time code reads rebuilds the part), which init then restarts. A
    /// value the Program no longer takes, or a build that fails, is noted and the param left.
    fn apply_param(&mut self, i: usize, t: Seconds, input: &Input) {
        let (target, val) = match self.param_input(input) {
            Ok(v) => v,
            Err(e) => {
                self.note(
                    e.code,
                    t,
                    format!("an input is not applied: {}", e.message),
                    Some(input.name.clone()),
                );
                return;
            }
        };
        let mut next = self.set_params.clone();
        next.insert(input.name.clone(), input.value.as_f64().unwrap_or_default());
        let set: Vec<(String, f64)> = next.iter().map(|(n, x)| (n.clone(), *x)).collect();
        match self.param_tried(&set) {
            Tried::Same => {
                let decl = self.cur.lang.params[target].decl;
                self.cur.program.set_param(decl, val);
                self.set_params = next;
                self.params_changed = true;
            }
            Tried::Failed(_, e) => self.note(
                N017,
                t,
                format!("a param input is not applied, the build refuses it: {}", e.message),
                Some(input.name.clone()),
            ),
            Tried::Fresh(_, f) => {
                if let Some((rev, was)) = self.revision_pair() {
                    let mut ev = BuildEvent::new(
                        &self.name,
                        Boundary {
                            after: self.last_instant,
                            before: t,
                        },
                        (&rev, &was),
                        &was,
                        true,
                        EventNote {
                            consumers: Vec::new(),
                            diagnostics: Vec::new(),
                            input: Some(i),
                        },
                    );
                    ev.changed = true;
                    ev.revision.after = rev.number + 1;
                    ev.causes = vec![Cause::Param {
                        name: input.name.clone(),
                    }];
                    self.build_events.push(ev);
                }
                self.set_params = next;
                self.install(*f, t);
            }
        }
    }

    /// Whether the constants the build computes read the params in `set`, and the build with them
    /// when they do: the constants are built again (cheap relative to the whole build) and compared
    /// with those in force, params themselves aside; a difference builds the Program in full.
    fn param_tried(&self, set: &[(String, f64)]) -> Tried<'a> {
        if let Some(t) = self.trial.borrow_mut().take()
            && t.epoch == self.cur.id
            && t.text.is_none()
            && t.set == set
        {
            return t.tried;
        }
        let overrides: Vec<_> = set
            .iter()
            .filter_map(|(n, x)| {
                let p = self.cur.lang.params.iter().find(|p| p.name == *n)?;
                Some(override_of(p, *x))
            })
            .collect();
        let wrong = |e: bench_eval::RunError| {
            Tried::Failed(None, refuse(N017, format!("the constants do not build with it: {e:?}")))
        };
        let trial = match Program::new_with_params(self.cur.ck, self.budget, &overrides) {
            Ok(p) => p,
            Err(e) => return wrong(e),
        };
        let differs = self.cur.ck.const_order.iter().any(|d| {
            !self.cur.lang.params.iter().any(|p| p.decl == *d)
                && self.cur.program.constant_value(*d).map(bench_rt::Val::show)
                    != trial.constant_value(*d).map(bench_rt::Val::show)
        });
        if !differs {
            return Tried::Same;
        }
        match build_epoch(self.cur.ck, &self.name, self.budget, self.pacing, set) {
            Ok(mut f) => {
                f.epoch.build = self.cur.build.clone();
                f.epoch.text = self.cur.text.clone();
                Tried::Fresh(self.cur.build.clone(), Box::new(f))
            }
            Err(e) => Tried::Failed(None, refuse(N017, e.message)),
        }
    }

    /// Judges a param input as it is logged (N017), when what it will build under is what stands:
    /// no rebuild or param input waits at or before its stamp. Otherwise it is judged as it applies.
    pub(super) fn judge_param(&self, input: &Input) -> Result<(), RunError> {
        let waits = self.pending.iter().any(|&i| {
            let l = &self.log[i].input;
            l.t <= input.t && matches!(l.kind, InputKind::Rebuild | InputKind::Param)
        });
        if waits {
            return Ok(());
        }
        let mut next = self.set_params.clone();
        next.insert(input.name.clone(), input.value.as_f64().unwrap_or_default());
        let set: Vec<(String, f64)> = next.into_iter().collect();
        let tried = self.param_tried(&set);
        let result = match &tried {
            Tried::Failed(_, e) => Err(RunError {
                code: N017,
                message: format!("the param `{}` cannot take that value: {}", input.name, e.message),
                t: None,
            }),
            _ => Ok(()),
        };
        *self.trial.borrow_mut() = Some(Trial {
            epoch: self.cur.id,
            text: None,
            set,
            tried,
        });
        result
    }

    /// Puts a build in force at the instant `t`: init has run on it (the state is its), the waiting
    /// records and value inputs are carried over by name (one that no longer reads is dropped and
    /// noted), a run that stopped is running again, and a new clock's grid starts at `t`.
    fn install(&mut self, fresh: Fresh<'a>, t: Seconds) {
        let Fresh {
            mut epoch,
            state,
            misfit,
            ..
        } = fresh;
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
                let json = bench_eval::json::val_to_json(self.cur.ck, ty_from, v).ok()?;
                epoch.program.json_to_val(&self.name, ty_to, &json).ok()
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
                (PortKind::Value { .. }, PortKind::Value { .. }) => {
                    values[j] = self.values[i].as_ref().and_then(|v| carry(port.ty, to.ty, v));
                }
                _ => {}
            }
        }
        for message in lost {
            self.note(N001, t, message, None);
        }
        self.tick = match epoch.clock {
            super::Clock::Tick(period) => t.grid_index(period),
            super::Clock::Frame if self.pacing == super::Pacing::Display => {
                i64::from(!(self.hashes.is_empty() && t == Seconds::ZERO))
            }
            super::Clock::Frame => t.grid_index(nominal_frame()),
            super::Clock::Demand => 0,
        };
        let old = std::mem::replace(&mut self.cur, epoch);
        self.parked.push(old);
        self.read = values.clone();
        self.queues = queues;
        self.values = values;
        self.dropped = dropped;
        self.state = state;
        self.params_changed = false;
        self.stopped = None;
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
