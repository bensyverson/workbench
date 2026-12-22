//! A run's requests to the host (`crate::effects`): read from what its committed steps emitted, answered by logged
//! inputs.

use super::*;
use crate::effects::{Answered, Asked, Effects, Outcome, request_json, unanswered};
use crate::ports::PortEffect;
use bench_check::Effect;
use wb_base::Value;

/// A request among the emitted records, not yet handed out.
pub(crate) struct Pushed {
    pub t: Seconds,
    pub port: String,
    pub answers: String,
    pub effect: &'static Effect,
    pub request: Value,
    pub problem: Option<String>,
}

impl<'a> Run<'a> {
    /// The requests pushed at instants `effects` has not read, in the order pushed.
    pub(crate) fn pushed(&self, effects: &Effects) -> Vec<Pushed> {
        let ports = &self.cur.lang.ports;
        let mut out: Vec<Pushed> = self
            .emitted
            .iter()
            .rev()
            .take_while(|e| effects.is_new(e.t))
            .filter_map(|e| {
                let port = ports.iter().find(|p| p.name == e.port)?;
                let Some(PortEffect::Request(effect)) = port.effect else {
                    return None;
                };
                // the checker gives each request output its one outcome input (A098)
                let answers = ports.iter().find(|p| p.effect == Some(PortEffect::Outcome(effect)))?;
                let request = request_json(&self.cur.ck, port.item, &e.record).ok()?;
                let problem = (effect.request == "Fetch").then(|| {
                    let body = request.get("body").and_then(Value::as_str);
                    let body = body.and_then(bench_rt::blob::get).map_or(0, |b| b.len());
                    wb_host::request_problem(&request, &self.endpoints, body)
                });
                Some(Pushed {
                    t: e.t,
                    port: e.port.clone(),
                    answers: answers.name.clone(),
                    effect,
                    request,
                    problem: problem.flatten(),
                })
            })
            .collect();
        out.reverse();
        out
    }

    /// The endpoints this run may call: those of the build it opened with.
    pub fn endpoints(&self) -> &[Value] {
        &self.endpoints
    }

    /// Holds the run to `endpoints` instead of its own build's: a run that replaces another of one file may call
    /// no more than the one it replaced.
    pub fn lock_endpoints(&mut self, endpoints: &[Value]) {
        self.endpoints = endpoints.to_vec();
    }

    /// The event outputs that take requests, each with the request record it takes.
    pub fn request_ports(&self) -> Vec<(String, &'static str)> {
        let ports = self.cur.lang.ports.iter();
        ports
            .filter_map(|p| match p.effect {
                Some(PortEffect::Request(e)) => Some((p.name.clone(), e.request)),
                _ => None,
            })
            .collect()
    }

    /// The instant up to which the emitted records are read once they are read now.
    pub(crate) fn read_mark(&self) -> Option<Seconds> {
        self.last_instant.max(self.emitted.last().map(|e| e.t))
    }

    /// The requests the committed steps pushed since the last call, for the host to perform, each once: a replay (a
    /// rewind, the held later history) hands out none, and a branch hands out its own (`[host.effect-when]`).
    pub fn take_requests(&mut self) -> Vec<Asked> {
        let pushed = self.pushed(&self.effects);
        self.effects.read_to(self.read_mark());
        self.hand_out(pushed)
    }

    fn hand_out(&mut self, pushed: Vec<Pushed>) -> Vec<Asked> {
        pushed
            .into_iter()
            .map(|p| {
                self.effects
                    .hand_out(p.t, p.port, p.answers, p.effect, p.request, p.problem)
            })
            .collect()
    }

    /// Nothing the run has pushed so far is to be performed: what a recovery replayed was performed before. The
    /// requests it returns are those whose outcome the log lacks and that must have one (`[host.outcome]`): the host
    /// answers each as interrupted.
    pub fn skip_requests(&mut self) -> Vec<Asked> {
        let pushed = self.pushed(&crate::effects::Effects::default());
        let lost = unanswered(pushed, self.log.iter().map(|l| &l.input));
        self.effects.skip(self.read_mark());
        self.hand_out(lost)
    }

    /// Where the outcome of a request pushed at `asked` is logged: later than it and than all that has run, on an audio
    /// clock at its next block.
    fn outcome_stamp(&self, asked: Seconds) -> Seconds {
        let now = self.last_instant.map_or(self.t, |last| last.max(self.t)).max(asked);
        let grid = match self.cur.clock {
            super::Clock::Audio { .. } => self.grid_at().filter(|g| *g > now),
            _ => None,
        };
        grid.or_else(|| now.plus(Seconds::MILLI)).unwrap_or(now)
    }

    /// Logs what came of `asked` as an input on its outcome's port (`[host.outcome]`).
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

    /// The history after where the run stands was left behind: the requests there are forgotten, and an outcome of an
    /// earlier request that went with it is logged again.
    pub(super) fn branched(&mut self) {
        for was in self.effects.branch(self.last_instant) {
            // one released from the held history and not yet applied is still in the log
            if self.log.iter().any(|l| l.input == was) {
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
