//! A composed run's requests to the host: each part's, addressed `<part>.<port>`, answered through the composed log.

use super::WorkbenchRun;
use crate::effects::{Answered, Asked, Effects, Outcome};
use crate::run::Pushed;
use crate::seconds::Seconds;
use wb_base::Value;

impl<'a> WorkbenchRun<'a> {
    fn read_mark(&self) -> Option<Seconds> {
        self.parts
            .iter()
            .map(crate::run::Run::read_mark)
            .fold(self.last_instant, Option::max)
    }

    /// `Run::destinations` over the parts, each once.
    pub fn destinations(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for e in self.parts.iter().flat_map(crate::run::Run::destinations) {
            if !out.contains(e) {
                out.push(e.clone());
            }
        }
        out
    }

    /// `Run::lock_destinations`, on every part.
    pub fn lock_destinations(&mut self, destinations: &[Value]) {
        for part in &mut self.parts {
            part.lock_destinations(destinations);
        }
    }

    /// `Run::take_requests` over the parts, by instant and then in `.part` order.
    pub fn take_requests(&mut self) -> Vec<Asked> {
        let pushed = self.pushed(&self.effects);
        self.effects.read_to(self.read_mark());
        self.hand_out(pushed)
    }

    /// `Run::pushed` over the parts, each port addressed by its part.
    fn pushed(&self, effects: &Effects) -> Vec<Pushed> {
        let mut pushed: Vec<_> = self
            .parts
            .iter()
            .zip(&self.names)
            .flat_map(|(part, name)| {
                part.pushed(effects).into_iter().map(move |mut p| {
                    p.port = format!("{name}.{}", p.port);
                    p.answers = format!("{name}.{}", p.answers);
                    p
                })
            })
            .collect();
        pushed.sort_by_key(|p| p.t);
        pushed
    }

    fn hand_out(&mut self, pushed: Vec<Pushed>) -> Vec<Asked> {
        pushed
            .into_iter()
            .map(|p| {
                let mut asked = self
                    .effects
                    .hand_out(p.t, p.port, p.answers, p.effect, p.request, p.problem);
                asked.restarts = p.restarts;
                asked
            })
            .collect()
    }

    fn outcome_stamp(&self, asked: Seconds) -> Seconds {
        let now = self.last_instant.map_or(self.t, |last| last.max(self.t)).max(asked);
        let grid = self.audio_grid_at().filter(|g| *g > now);
        grid.or_else(|| now.plus(Seconds::MILLI)).unwrap_or(now)
    }

    /// `Run::started_over`, of the part that asked.
    pub fn started_over(&self, asked: &Asked) -> bool {
        let part = asked.port.split_once('.').map(|(part, _)| part);
        let at = self.names.iter().position(|n| Some(n.as_str()) == part);
        at.is_some_and(|at| self.parts[at].started_over(asked))
    }

    /// `Run::awaits`.
    pub fn awaits(&self, asked: &Asked) -> bool {
        self.effects.is_open(asked)
    }

    /// `Run::answer`.
    pub fn answer(&mut self, asked: &Asked, outcome: &Outcome) -> Answered {
        if !self.effects.is_open(asked) {
            return Answered::Gone;
        }
        if self.holds_later_history() {
            return Answered::Later;
        }
        let at = self.outcome_stamp(asked.t);
        let mut input = Effects::input(asked, outcome, at);
        if let Err(refused) = self.input(input.clone()) {
            // as `Run::answer`: whatever a place gives, the request gets its one outcome
            let why = format!(
                "the place's answer could not be taken as the Program's input ({})",
                refused.code
            );
            input = Effects::input(asked, &Outcome::Failed(why), at);
            if self.input(input.clone()).is_err() {
                return Answered::Gone;
            }
        }
        self.effects.logged(asked, input);
        Answered::Logged(at)
    }

    pub(super) fn branched(&mut self) {
        let left = self.effects.branch(self.last_instant);
        // as `Run::branched`: each input still in the log stands for one outcome
        let mut logged: Vec<_> = self.log.iter().filter(|i| left.contains(i)).cloned().collect();
        for was in left {
            if let Some(at) = logged.iter().position(|i| *i == was) {
                logged.swap_remove(at);
                continue;
            }
            let mut input = was.clone();
            input.t = self.outcome_stamp(self.t);
            if self.input(input.clone()).is_ok() {
                self.effects.restamped(&was, input);
            }
        }
    }
}
