//! A composed run's requests to the host: each part's, addressed `<part>.<port>`, answered through the composed log.

use super::WorkbenchRun;
use crate::effects::{Answered, Asked, Effects, Outcome};
use crate::seconds::Seconds;

impl<'a> WorkbenchRun<'a> {
    fn read_mark(&self) -> Option<Seconds> {
        self.parts
            .iter()
            .map(crate::run::Run::read_mark)
            .fold(self.last_instant, Option::max)
    }

    /// `Run::take_requests` over the parts, by instant and then in `.part` order.
    pub fn take_requests(&mut self) -> Vec<Asked> {
        let mut pushed: Vec<_> = self
            .parts
            .iter()
            .zip(&self.names)
            .flat_map(|(part, name)| {
                part.pushed(&self.effects).into_iter().map(move |mut p| {
                    p.port = format!("{name}.{}", p.port);
                    p.answers = format!("{name}.{}", p.answers);
                    p
                })
            })
            .collect();
        pushed.sort_by_key(|p| p.t);
        self.effects.read_to(self.read_mark());
        pushed
            .into_iter()
            .map(|p| self.effects.hand_out(p.t, p.port, p.answers, p.effect, p.request))
            .collect()
    }

    /// `Run::skip_requests`.
    pub fn skip_requests(&mut self) {
        self.effects.skip(self.read_mark());
    }

    fn outcome_stamp(&self, asked: Seconds) -> Seconds {
        let now = self.last_instant.map_or(self.t, |last| last.max(self.t)).max(asked);
        let grid = self.audio_grid_at().filter(|g| *g > now);
        grid.or_else(|| now.plus(Seconds::MILLI)).unwrap_or(now)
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
        let input = Effects::input(asked, outcome, at);
        if self.input(input.clone()).is_err() {
            return Answered::Gone;
        }
        self.effects.logged(asked, input);
        Answered::Logged(at)
    }

    pub(super) fn branched(&mut self) {
        for was in self.effects.branch(self.last_instant) {
            // one released from the held history and not yet applied is still in the log
            if self.log.contains(&was) {
                continue;
            }
            let mut input = was.clone();
            input.t = self.outcome_stamp(self.t);
            let at = input.t;
            if self.input(input).is_ok() {
                self.effects.restamped(&was, at);
            }
        }
    }
}
