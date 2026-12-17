//! A rebuild of the composed run: a new workbench text, checked and composed by the host, put in
//! force in every part at one stamp when the composition keeps its parts and wires (each part's own
//! rebuild lands between instants, as one Program's does), all or none. Anything else is a new run.

use super::WorkbenchRun;
use super::plan::Plan;
use crate::codes::*;
use crate::composed::Composed;
use crate::first::FirstStates;
use crate::log::Input;
use crate::run::{RunError, refuse};
use crate::seconds::Seconds;
use crate::text::Text;
use std::rc::Rc;

/// What the run answered a rebuild with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// Put in force at the stamp, in every part; the log carries the text.
    InPlace,
    /// The composition changed, so a run cannot take it in place: the caller starts a new run (a
    /// structural edit ends the timeline). The string says what changed. Nothing moved.
    NewRun(String),
}

/// What `prepare` found a rebuild to be.
enum Prepared {
    NewRun(String),
    Plan(Rc<Plan>),
}

impl<'a> WorkbenchRun<'a> {
    /// An edit at once: puts `text`, whose record the host composed as `composed`, in force at the
    /// next stamp the run can take (its T, or a millisecond past the last instant when one ran
    /// there), dropping the later history, and runs to it. All or none: when a part cannot build
    /// the text the error comes back (a part's run's code, the part named) and the run, its log and
    /// its history are as before. A composition that changed is `Taken::NewRun`, also with nothing
    /// moved.
    pub fn rebuild_now(&mut self, text: &str, composed: &Composed) -> Result<Taken, RunError> {
        self.rebuild_now_in("", text, composed)
    }

    /// `rebuild_now` against the files of package version `version` (`add_version`): the log carries
    /// the version, so a replay builds the text against the same files. Only the parts whose
    /// package's files (or a package it uses) changed are built again; the others keep their build
    /// and state. The empty version is the files the run started with.
    pub fn rebuild_now_in(&mut self, version: &str, text: &str, composed: &Composed) -> Result<Taken, RunError> {
        let stamp = self.rebuild_stamp();
        let taken = self.take(stamp, version, &Text::new(text), composed, true, &[])?;
        if taken == Taken::InPlace {
            let jumps = self.jumps;
            self.run_until(stamp);
            self.jumps = jumps;
        }
        Ok(taken)
    }

    /// Logs a rebuild at `stamp` (after the last instant run: N021 otherwise), as `rebuild_now` does
    /// at the next one. It lands when the run reaches the stamp.
    pub fn rebuild_at(&mut self, stamp: Seconds, text: &str, composed: &Composed) -> Result<Taken, RunError> {
        self.take(stamp, "", &Text::new(text), composed, false, &[])
    }

    /// `rebuild_at` against the files of package version `version`. `replayed` is what a fresh `init`
    /// forgot and the live page put back unlogged (`Input::replayed`, leaf 7CcCLY): the rebuild's entry
    /// carries it, and each part puts its own back when the rebuild lands.
    pub fn rebuild_at_in(
        &mut self,
        stamp: Seconds,
        version: &str,
        text: &str,
        composed: &Composed,
        replayed: &[(String, wb_base::Value)],
    ) -> Result<Taken, RunError> {
        self.take(stamp, version, &Text::new(text), composed, false, replayed)
    }

    /// Gives every part the files of package version `version`, which a rebuild names to be built
    /// against them. The files must live as long as the run: a rewind and a replay need each version
    /// the log names.
    pub fn add_version(&mut self, version: &str, provider: &'a dyn bench_check::SourceProvider) {
        for p in &mut self.parts {
            p.add_version(version, provider);
        }
    }

    /// Takes back what `add_version` gave for `version`, in every part (see `Run::remove_version`): a refused
    /// `prepare_rebuild_in` leaves no Version registered.
    pub fn remove_version(&mut self, version: &str) {
        for p in &mut self.parts {
            p.remove_version(version);
        }
    }

    /// Whether `rebuild_now(text, composed)` would take the text in place, with nothing moved: the
    /// composition kept, and every part able to build it (tried now; a part's run keeps the build for
    /// the rebuild that follows). Returns what `rebuild_now` would, or its error.
    pub fn prepare_rebuild(&self, text: &str, composed: &Composed) -> Result<Taken, RunError> {
        self.prepare_rebuild_in("", text, composed)
    }

    /// `prepare_rebuild` against package version `version`.
    pub fn prepare_rebuild_in(&self, version: &str, text: &str, composed: &Composed) -> Result<Taken, RunError> {
        self.prepare_rebuild_from(version, text, composed, &FirstStates::default())
    }

    /// `prepare_rebuild_in`, each part that builds the text again starting its build on its state in `first` (the
    /// composition's of the same text, wb-workbench's `Composition::first`) instead of evaluating its `init` again,
    /// when the state was made on the files the part checks and under its budget, with no param set. The `init` it
    /// stands for was evaluated as the text was composed, so a fault in it still refuses the rebuild (the part then
    /// evaluates its own and meets the fault). The build is kept for the rebuild that follows, as `prepare_rebuild`'s.
    pub fn prepare_rebuild_from(
        &self,
        version: &str,
        text: &str,
        composed: &Composed,
        first: &FirstStates,
    ) -> Result<Taken, RunError> {
        let stamp = self.rebuild_stamp();
        Ok(match self.prepare(stamp, version, &Text::new(text), composed, first)? {
            Prepared::NewRun(why) => Taken::NewRun(why),
            Prepared::Plan(_) => Taken::InPlace,
        })
    }

    fn rebuild_stamp(&self) -> Seconds {
        match self.last_instant {
            Some(last) if last >= self.t => last.plus(Seconds::MILLI).unwrap_or(last),
            _ => self.t,
        }
    }

    fn take(
        &mut self,
        stamp: Seconds,
        version: &str,
        text: &Text,
        composed: &Composed,
        drop_later: bool,
        replayed: &[(String, wb_base::Value)],
    ) -> Result<Taken, RunError> {
        match self.prepare(stamp, version, text, composed, &FirstStates::default())? {
            Prepared::NewRun(why) => Ok(Taken::NewRun(why)),
            Prepared::Plan(plan) => {
                self.commit(stamp, version, text, plan, drop_later, replayed);
                Ok(Taken::InPlace)
            }
        }
    }

    /// Everything that can refuse a rebuild, with nothing moved.
    fn prepare(
        &self,
        stamp: Seconds,
        version: &str,
        text: &Text,
        composed: &Composed,
        first: &FirstStates,
    ) -> Result<Prepared, RunError> {
        if let Some(why) = self.plan.changed_by(composed) {
            return Ok(Prepared::NewRun(why));
        }
        let input = Input::rebuild_text(stamp, version, text.clone());
        if let Some(last) = self.last_instant
            && stamp <= last
        {
            return Err(refuse(
                N021,
                format!(
                    "the rebuild is stamped {}, at or before the last instant run, {}",
                    stamp.text(),
                    last.text()
                ),
            ));
        }
        let plan = Rc::new(Plan::build(
            composed,
            Some((version, text)),
            &self.names,
            Some(&self.plan),
        )?);
        // Every part tries the text before any takes it; a part's own run keeps the build it tried
        // for the rebuild that follows.
        let shared = crate::run::SharedCheck::with_first(first.clone());
        for (name, part) in self.names.iter().zip(&self.parts) {
            if let Some(e) = part.fault_of_shared(&input, &shared) {
                return Err(RunError {
                    message: format!("part `{name}`: {}", e.message),
                    ..e
                });
            }
        }
        Ok(Prepared::Plan(plan))
    }

    /// Puts a prepared rebuild in force: it cannot refuse.
    fn commit(
        &mut self,
        stamp: Seconds,
        version: &str,
        text: &Text,
        plan: Rc<Plan>,
        drop_later: bool,
        replayed: &[(String, wb_base::Value)],
    ) {
        let mut input = Input::rebuild_text(stamp, version, text.clone());
        input.replayed = replayed.to_vec();
        if drop_later {
            self.drop_later();
        }
        self.plans
            .retain(|p| !(p.text.as_ref() == Some(text) && p.version == version));
        self.plans.push(plan);
        self.log_push(input.clone());
        self.forward(&input);
    }

    /// The text of the last rebuild in force; `None` before any (or after a rewind to before it).
    pub fn edited(&self) -> Option<&str> {
        self.edited_text.as_deref()
    }

    /// Puts `plan` in force.
    pub(super) fn set_plan(&mut self, plan: Rc<Plan>) {
        self.edited_text = plan.edited_text();
        self.plan = plan;
    }

    /// The plan a rebuild of `text` put (or will put) in force, while something stands on it.
    pub(super) fn plan_of(&self, version: &str, text: &Text) -> Option<Rc<Plan>> {
        self.plans
            .iter()
            .find(|p| p.text.as_ref() == Some(text) && p.version == version)
            .cloned()
    }

    /// Puts the plans whose stamp has come in force, at the start of the instant `t`: a wire whose
    /// carrying changed forgets what it last sent, so its value is sent again. Returns the producers of those.
    pub(super) fn switch_plans(&mut self, t: Seconds) -> Vec<usize> {
        let mut recarried = Vec::new();
        while self.switches.first().is_some_and(|(at, _)| *at <= t) {
            let (_, plan) = self.switches.remove(0);
            for w in 0..plan.wires.len() {
                if !self.plan.carries_as(&plan, w) {
                    self.last_sent[w] = None;
                    recarried.push(plan.wires[w].from);
                }
            }
            self.set_plan(plan);
        }
        recarried
    }

    /// Forgets the plans nothing stands on: not in force, not waiting, not in the log, the later
    /// history or a checkpoint.
    pub(super) fn prune_plans(&mut self) {
        let texts: Vec<(&str, &Text)> = self
            .log
            .iter()
            .chain(self.later.inputs())
            .filter(|i| i.kind == crate::log::InputKind::Rebuild)
            .filter_map(|i| i.text().map(|text| (i.name.as_str(), text)))
            .collect();
        let keep = |p: &Rc<Plan>| {
            let text = p.text.as_ref();
            Rc::ptr_eq(p, &self.plan)
                || text.is_none()
                || self.switches.iter().any(|(_, s)| Rc::ptr_eq(s, p))
                || self.checkpoints.iter().any(|c| c.stands_on(p))
                || text.is_some_and(|x| texts.iter().any(|(v, t)| *v == p.version && *t == x))
        };
        let kept: Vec<Rc<Plan>> = self.plans.iter().filter(|p| keep(p)).cloned().collect();
        self.plans = kept;
    }
}
