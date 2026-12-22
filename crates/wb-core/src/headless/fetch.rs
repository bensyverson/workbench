//! The headless host's fetches and asks (bench/HOST.md `[host.headless]`, `[host.responses]`): there is no network
//! and no model, so each is answered by what `respond` queued for its port, else by a row of the response file, else refused `.notOffered`.

use super::ask::{answered, ask_text};
use super::effects::MOST_REQUESTS;
use super::host::Host;
use super::responses::Answer;
use wb_base::{Value, canonical};
use wb_host::{auth_header, response_headers, writes};
use wb_run::{Asked, Outcome, Refusal};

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

/// The outcome of `asked` for a response: the headers kept are the ones a place that performs it would keep.
fn done(asked: &Asked, status: u16, headers: &[(String, String)], body: Vec<u8>) -> Outcome {
    let want: Vec<String> = asked
        .request
        .get("want")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|w| w.as_str().map(str::to_string))
        .collect();
    let auth = asked.request.get("to").and_then(auth_header);
    Outcome::fetched(status, response_headers(headers, &want, auth.as_deref()), body)
}

impl Host {
    /// Answers the fetch or the ask under `tag`. Past the most one command answers, it waits for the next command: every request
    /// gets an outcome.
    pub(super) fn answer_fetch(&mut self, tag: u32) {
        let Some(asked) = self.run.effect_of(tag).cloned() else {
            return;
        };
        self.take_effect_rows();
        if self.opening {
            self.files_out.held.push(tag);
            return;
        }
        // what was kept before this write was performed is said before its answer
        let asks = asked.effect.request == "Ask";
        if !asks && writes(&asked.request) {
            self.files_out.rows.append(&mut self.kept_rows);
        }
        self.files_out.fetches += 1;
        if self.files_out.fetches > MOST_REQUESTS {
            if self.files_out.fetches == MOST_REQUESTS + 1 {
                self.notes.push(format!(
                    "one command made more than {MOST_REQUESTS} fetches and asks; the rest are answered by the next command"
                ));
            }
            self.files_out.held.push(tag);
            return;
        }
        let queued = self.files_out.queued.get_mut(&asked.port).and_then(|q| q.pop_front());
        let outcome = match queued {
            Some(Outcome::Done) => done(&asked, 200, &[], Vec::new()),
            Some(Outcome::Answered(reply)) => answered(&asked, &reply.text, reply.truncated),
            Some(outcome) => outcome,
            None => match self
                .responses
                .as_mut()
                .map(|r| r.answer(asked.effect.request, &asked.request))
            {
                Some(Some(Answer::Done { status, headers, body })) => done(&asked, status, &headers, body),
                Some(Some(Answer::Reply { text, truncated })) => answered(&asked, &text, truncated),
                Some(Some(Answer::Answered(recorded))) => Outcome::Answered(recorded),
                Some(Some(Answer::Refused(why))) => Outcome::Refused(why),
                Some(Some(Answer::Failed(why))) => Outcome::Failed(why),
                Some(None) => {
                    let text = if asks {
                        ask_text(&asked.request)
                    } else {
                        fetch_text(&asked.request)
                    };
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
