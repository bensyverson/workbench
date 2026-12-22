//! A run's requests to the host (`crate::effects`): read from what its committed steps emitted, answered by logged
//! inputs.

use super::*;
use crate::effects::{Answered, Asked, Effects, Outcome, request_json, unanswered};
use crate::log::Told;
use crate::ports::PortEffect;
use bench_check::Effect;
use wb_base::Value;
use wb_host::Destination;
use wb_host::ask::Stop;

/// A request among the emitted records, not yet handed out.
pub(crate) struct Pushed {
    pub t: Seconds,
    pub port: String,
    pub answers: String,
    pub effect: &'static Effect,
    pub request: Value,
    pub problem: Option<Stop>,
    pub restarts: u32,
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
                let mut request = request_json(&self.cur.ck, port.item, &e.record).ok()?;
                let problem = match effect.request {
                    "Fetch" => {
                        let body = request.get("body").and_then(Value::as_str);
                        let body = body.and_then(bench_rt::blob::get).map_or(0, |b| b.len());
                        wb_host::request_problem(&request, &self.destinations, body).map(Stop::Failed)
                    }
                    "Ask" => wb_host::ask::problem(&request, &self.destinations),
                    "Invoke" => wb_host::tool::problem(&request, &self.destinations),
                    _ => None,
                };
                if effect.request == "Fetch" {
                    self.hide_made(&mut request);
                }
                Some(Pushed {
                    t: e.t,
                    port: e.port.clone(),
                    answers: answers.name.clone(),
                    effect,
                    request,
                    problem,
                    restarts: self.restarts.iter().filter(|r| **r <= e.t).count() as u32,
                })
            })
            .collect();
        out.reverse();
        out
    }

    /// Takes the endpoint out of a request whose `to` no build made: one made while the Program plays may hold
    /// anything in its origin and its secret's name, and a row and a record show neither (`[host.destination]`).
    fn hide_made(&self, request: &mut Value) {
        let Value::Object(fields) = request else {
            return;
        };
        let Some(to) = fields.get("to") else {
            return;
        };
        // every build's, not only the one in force: a replay reads what was pushed after it has rebuilt past it
        if !wb_host::holds_destination(&self.destinations, to) && !wb_host::holds_destination(&self.built, to) {
            let hidden = Value::object([("origin", Value::string("")), ("auth", Value::string("none"))]);
            fields.insert("to".to_string(), hidden);
        }
    }

    /// Adds the build in force's destinations to those the run has had.
    pub(super) fn note_built(&mut self) {
        let now = self.cur.program.with(|p| crate::net::destinations(&self.cur.ck, p));
        for e in now {
            if !self.built.contains(&e) {
                self.built.push(e);
            }
        }
    }

    /// The earliest instant a branch left from since the last call: what was asked after it is another history's.
    pub fn take_branch(&mut self) -> Option<Option<Seconds>> {
        self.effects.take_branch()
    }

    /// Whether `asked` still waits for its outcome: a branch from before it, or an answer, ends that.
    pub fn awaits(&self, asked: &Asked) -> bool {
        self.effects.is_open(asked)
    }

    /// Whether the state has started over since it pushed `asked`: the one in force has never heard of it.
    pub fn started_over(&self, asked: &Asked) -> bool {
        self.restarts.len() > asked.restarts as usize
    }

    /// A `Fetch`, an `Ask` or an `Invoke` an earlier worker of this run handed over and this run has not asked again: it takes an
    /// outcome as any other. Which it is, is read from where it goes, as the run may no longer declare its port.
    pub fn adopt(&mut self, t: Seconds, port: String, answers: String, request: Value) -> Option<Asked> {
        let name = match request.get("to").and_then(Destination::of) {
            Some(Destination::Model) => "Ask",
            Some(Destination::Tool) => "Invoke",
            Some(Destination::Endpoint) | None => "Fetch",
        };
        let effect = bench_check::EFFECTS.iter().find(|e| e.request == name)?;
        Some(self.effects.hand_out(t, port, answers, effect, request, None))
    }

    /// The destinations this run may call: those of the build it opened with.
    pub fn destinations(&self) -> &[Value] {
        &self.destinations
    }

    /// Holds the run to `destinations` instead of its own build's: a run that replaces another of one file may call
    /// no more than the one it replaced.
    pub fn lock_destinations(&mut self, destinations: &[Value]) {
        self.destinations = destinations.to_vec();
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
                let mut asked = self
                    .effects
                    .hand_out(p.t, p.port, p.answers, p.effect, p.request, p.problem);
                asked.restarts = p.restarts;
                asked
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
        let mut input = Effects::input(asked, outcome, at);
        if let Err(refused) = self.input(input.clone()) {
            // whatever a place gives, the request gets its one outcome. The code alone is said: the message may repeat
            // what the place gave
            let why = format!(
                "the place's answer could not be taken as the Program's input ({})",
                refused.code
            );
            input = Effects::input(asked, &Outcome::Failed(why), at);
            if self.input(input.clone()).is_err() {
                // the Program no longer takes this request's outcome at all
                return Answered::Gone;
            }
        }
        self.effects.logged(asked, input);
        Answered::Logged(at)
    }

    /// The history after where the run stands was left behind: the requests there are forgotten, and an outcome of an
    /// earlier request that went with it is logged again.
    pub(super) fn branched(&mut self) {
        let left = self.effects.branch(self.last_instant);
        // one released from the held history and not yet applied is still in the log: each of these stands for one
        // outcome, as two may be alike
        let logged = self.log.iter().map(|l| &l.input).filter(|i| left.contains(i));
        let mut logged: Vec<Input> = logged.cloned().collect();
        for was in left {
            if let Some(at) = logged.iter().position(|i| *i == was) {
                logged.swap_remove(at);
                continue;
            }
            let mut input = was.clone();
            input.t = self.outcome_stamp(self.t);
            if input.told == Told::First {
                input.told = Told::Again;
            }
            if self.input(input.clone()).is_ok() {
                self.effects.restamped(&was, input);
            }
        }
    }
}
