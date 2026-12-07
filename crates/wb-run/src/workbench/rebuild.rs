//! A rebuild of the composed run: a new workbench text, checked and composed by the host, put in
//! force in every part at one stamp when the composition keeps its parts and wires (each part's own
//! rebuild lands between instants, as one Program's does), all or none. Anything else is a new run.

use super::WorkbenchRun;
use super::plan::Plan;
use crate::codes::*;
use crate::composed::Composed;
use crate::log::Input;
use crate::run::{RunError, refuse};
use crate::seconds::Seconds;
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
        let stamp = self.rebuild_stamp();
        let taken = self.take(stamp, text, composed, true)?;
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
        self.take(stamp, text, composed, false)
    }

    /// Whether `rebuild_now(text, composed)` would take the text in place, with nothing moved: the
    /// composition kept, and every part able to build it (tried now; a part's run keeps the build for
    /// the rebuild that follows). Returns what `rebuild_now` would, or its error.
    pub fn prepare_rebuild(&self, text: &str, composed: &Composed) -> Result<Taken, RunError> {
        let stamp = self.rebuild_stamp();
        Ok(match self.prepare(stamp, text, composed)? {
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

    fn take(&mut self, stamp: Seconds, text: &str, composed: &Composed, drop_later: bool) -> Result<Taken, RunError> {
        match self.prepare(stamp, text, composed)? {
            Prepared::NewRun(why) => Ok(Taken::NewRun(why)),
            Prepared::Plan(plan) => {
                self.commit(stamp, text, plan, drop_later);
                Ok(Taken::InPlace)
            }
        }
    }

    /// Everything that can refuse a rebuild, with nothing moved.
    fn prepare(&self, stamp: Seconds, text: &str, composed: &Composed) -> Result<Prepared, RunError> {
        if let Some(why) = self.plan.changed_by(composed) {
            return Ok(Prepared::NewRun(why));
        }
        let input = Input::rebuild(stamp, text);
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
        let plan = Rc::new(Plan::build(composed, Some(text), &self.names)?);
        // Every part tries the text before any takes it; a part's own run keeps the build it tried
        // for the rebuild that follows.
        for (name, part) in self.names.iter().zip(&self.parts) {
            if let Some(e) = part.fault_of(&input) {
                return Err(RunError {
                    message: format!("part `{name}`: {}", e.message),
                    ..e
                });
            }
        }
        Ok(Prepared::Plan(plan))
    }

    /// Puts a prepared rebuild in force: it cannot refuse.
    fn commit(&mut self, stamp: Seconds, text: &str, plan: Rc<Plan>, drop_later: bool) {
        let input = Input::rebuild(stamp, text);
        if drop_later {
            self.drop_later();
        }
        self.plans.retain(|p| p.text.as_deref() != Some(text));
        self.plans.push(plan);
        self.log_push(input.clone());
        self.forward(&input);
    }

    /// The text of the last rebuild in force; `None` before any (or after a rewind to before it).
    pub fn edited(&self) -> Option<&str> {
        self.plan.text.as_deref()
    }

    /// The plan a rebuild of `text` put (or will put) in force, while something stands on it.
    pub(super) fn plan_of(&self, text: &str) -> Option<Rc<Plan>> {
        self.plans.iter().find(|p| p.text.as_deref() == Some(text)).cloned()
    }

    /// Puts the plans whose stamp has come in force, at the start of the instant `t`: a wire whose
    /// carrying changed forgets what it last sent, so the next change is sent again.
    pub(super) fn switch_plans(&mut self, t: Seconds) {
        while self.switches.first().is_some_and(|(at, _)| *at <= t) {
            let (_, plan) = self.switches.remove(0);
            for w in 0..plan.wires.len() {
                if !self.plan.carries_as(&plan, w) {
                    self.last_sent[w] = None;
                }
            }
            self.plan = plan;
        }
    }

    /// Forgets the plans nothing stands on: not in force, not waiting, not in the log, the later
    /// history or a checkpoint.
    pub(super) fn prune_plans(&mut self) {
        let texts: Vec<&str> = self
            .log
            .iter()
            .chain(self.later.inputs())
            .filter_map(|i| i.value.as_str().filter(|_| i.kind == crate::log::InputKind::Rebuild))
            .collect();
        let keep = |p: &Rc<Plan>| {
            let text = p.text.as_deref();
            Rc::ptr_eq(p, &self.plan)
                || text.is_none()
                || self.switches.iter().any(|(_, s)| Rc::ptr_eq(s, p))
                || self.checkpoints.iter().any(|c| c.stands_on(p))
                || text.is_some_and(|x| texts.contains(&x))
        };
        let kept: Vec<Rc<Plan>> = self.plans.iter().filter(|p| keep(p)).cloned().collect();
        self.plans = kept;
    }
}
