//! The headless host's fetches, asks and tool calls (bench/HOST.md `[host.headless]`, `[host.responses]`): there is
//! no model and no server of tools, and no network but the origins `wb run --live` names, so each is answered by what
//! `respond` queued for its port, else for a live origin by the network, else by a row of the response file, else
//! refused `.notOffered`.

use super::ask::answered;
use super::effects::{MOST_REQUESTS, request_text};
use super::host::Host;
use super::live::policy_row;
use super::responses::Answer;
use crate::session_run::fetched;
use wb_base::{Value, canonical};
use wb_host::writes;
use wb_run::{Outcome, Refusal};

/// A `Fetch` as Bench text: its endpoint's origin, its body by its size, and last the name of the secret it sends.
pub(super) fn fetch_text(request: &Value) -> String {
    let at = |name: &str| request.get(name);
    let quoted = |v: Option<&Value>| canonical(&Value::string(v.and_then(Value::as_str).unwrap_or("")));
    let pairs = |name: &str| {
        let list = at(name).and_then(Value::as_array).unwrap_or_default();
        let each = list
            .iter()
            .map(|p| format!("{}: {}", quoted(p.get("name")), quoted(p.get("value"))));
        (!list.is_empty()).then(|| format!(", {name}: [{}]", each.collect::<Vec<_>>().join(", ")))
    };
    let to = at("to");
    let origin = to.and_then(|e| e.get("origin")).and_then(Value::as_str).unwrap_or("");
    let body = at("body").and_then(Value::as_str).and_then(bench_rt::blob::get);
    let body = body.map_or(0, |b| b.len());
    let secret = to.and_then(|e| e.get("auth")).and_then(|auth| {
        let case = auth.get("bearer").or_else(|| auth.get("header"))?;
        case.get("key")?.get("name")
    });
    format!(
        "Fetch(to: {origin}, method: .{}, path: {}{}{}{}, tag: {}{})",
        at("method").and_then(Value::as_str).unwrap_or(""),
        quoted(at("path")),
        pairs("query").unwrap_or_default(),
        pairs("headers").unwrap_or_default(),
        if body > 0 {
            format!(", body: {body} bytes")
        } else {
            String::new()
        },
        quoted(at("tag")),
        secret.map_or(String::new(), |s| format!(", secret: {}", quoted(Some(s)))),
    )
}

impl Host {
    /// Answers the fetch, the ask or the tool call under `tag`. Past the most one command answers, it waits for the next command: every request
    /// gets an outcome.
    pub(super) fn answer_fetch(&mut self, tag: u32) {
        // what a limit refused takes its own row of a record first, so no later request is given it
        for request in self.run.take_limit_refused() {
            if let Some(rows) = self.responses.as_mut() {
                rows.use_up_limited(&request);
            }
        }
        let Some(asked) = self.run.effect_of(tag).cloned() else {
            return;
        };
        self.take_effect_rows();
        if self.opening {
            self.files_out.held.push(tag);
            return;
        }
        // what was kept before this write was performed is said before its answer
        if writes(&asked.request) {
            self.files_out.rows.append(&mut self.kept_rows);
        }
        self.files_out.fetches += 1;
        if self.files_out.fetches > MOST_REQUESTS {
            if self.files_out.fetches == MOST_REQUESTS + 1 {
                self.notes.push(format!(
                    "one command made more than {MOST_REQUESTS} fetches, asks and tool calls; the rest are answered by the next command"
                ));
            }
            self.files_out.held.push(tag);
            return;
        }
        // a write the policy does not allow is told no before anything answers it, and uses up no answer. A write that
        // would be performed needs a row: there is nobody else to ask
        let live = self.is_live(&asked);
        let allowed = self.policy.as_ref().map_or(!live, |p| p.allows(&asked.request));
        if writes(&asked.request) && !allowed {
            let text = request_text(&asked);
            let row = match live {
                true => format!("; a `--policy` row that allows it: {}", policy_row(&asked.request)),
                false => String::new(),
            };
            self.notes
                .push(format!("the policy allows no {text}: it is declined{row}"));
            return self.answer_request(tag, Outcome::Refused(Refusal::Declined));
        }
        let queued = self.files_out.queued.get_mut(&asked.port).and_then(|q| q.pop_front());
        let outcome = match queued {
            Some(Outcome::Done) => fetched(&asked, 200, &[], Vec::new()),
            Some(Outcome::Answered(reply)) => answered(&asked, &reply.text, reply.truncated),
            Some(outcome) => outcome,
            None if live => match self.perform_live(&asked) {
                Some(outcome) => outcome,
                // the run's own no: a Program that asks again with it is held, as for any (`[host.outcome]`)
                None => {
                    let f = self.run.effect_refused(tag, Refusal::Limited);
                    return self.carry_run_later(f);
                }
            },
            None => match self
                .responses
                .as_mut()
                .map(|r| r.answer(asked.effect.request, &asked.request))
            {
                Some(Some(Answer::Done { status, headers, body })) => fetched(&asked, status, &headers, body),
                Some(Some(Answer::Reply { text, truncated })) => answered(&asked, &text, truncated),
                Some(Some(Answer::Answered(recorded))) => Outcome::Answered(recorded),
                Some(Some(Answer::Invoked(result))) => Outcome::Invoked(result),
                Some(Some(Answer::Refused(why))) => Outcome::Refused(why),
                Some(Some(Answer::Failed(why))) => Outcome::Failed(why),
                Some(None) => {
                    let text = request_text(&asked);
                    self.notes
                        .push(format!("no row of the response file answers {text}: it is refused"));
                    self.unmatched.push(text);
                    Outcome::Refused(Refusal::NotOffered)
                }
                None => Outcome::Refused(Refusal::NotOffered),
            },
        };
        self.answer_request(tag, outcome);
    }

    /// The fetches the run has made since the last look.
    pub(super) fn answer_fetches(&mut self) {
        for tag in self.run.take_fetches() {
            self.answer_fetch(tag);
        }
    }

    /// The fetches held: by the run's opening, or past the last command's most.
    pub(super) fn answer_held_fetches(&mut self) {
        if self.opening {
            return;
        }
        for tag in std::mem::take(&mut self.files_out.held) {
            self.answer_fetch(tag);
        }
    }
}
