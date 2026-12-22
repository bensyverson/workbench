//! `wb run --live` (bench/HOST.md `[host.live]`, `[host.live-models]`, `[host.live-tools]`): a fetch to an origin the
//! person named, an ask where they said `models` and a call to a server they named are performed by the transport and
//! the servers the caller gives. The core opens no connection, starts nothing and reads no file of its own.

use super::Page;
use super::host::Host;
use crate::session_run::{Judged, LiveReads, fetched};
use std::collections::BTreeMap;
use wb_base::{Value, canonical};
use wb_host::ask::{AnsweredBy, Fallback, preferred};
use wb_host::caller::{Listing, Reply as Called, ToolServer};
use wb_host::live::{Reply, Transport, perform};
use wb_host::model::{self, Absent, Models, Row};
use wb_host::secrets::Secrets;
use wb_host::{Destination, Stopped};
use wb_run::{Asked, Outcome, Refusal, blobs::MAX_BLOB_BYTES};

/// Writes the kept values' text where they are stored; the message when it cannot.
pub type KeptWriter = Box<dyn FnMut(&str) -> Result<(), String>>;

/// The requests a live run hands to its transport, when it says no other number: a Program that asks again with every
/// answer would else ask for as long as it is answered.
pub const MOST_LIVE_REQUESTS: u32 = 100;

/// What a run that calls out is given.
pub struct Live {
    /// The origins fetched for real.
    pub origins: Vec<String>,
    /// The settings' rows for asks, when models are asked for real.
    pub models: Option<Models>,
    /// The secrets of the endpoints and of the rows, each bound to its origin, and the servers' variables: every reply
    /// is searched for all of them.
    pub secrets: Secrets,
    /// The servers of tools whose calls are made for real, by the name a `Tool` says, each with its tools listed.
    pub servers: BTreeMap<String, Box<dyn ToolServer>>,
    pub transport: Box<dyn Transport>,
    /// Called with the store's text before a write leaves.
    pub keep: KeptWriter,
    /// The most requests handed to `transport` in the run; past it they are `.refused(why: .limited)`.
    pub most: u32,
}

impl Live {
    /// Which tools of the servers their listings say only read, to open the page with ([`Page::open_live`]).
    pub fn reads(&self) -> LiveReads {
        let reads = |server: &dyn ToolServer| {
            let names = server.names().into_iter();
            let vouched = names.filter(|name| server.listing(name) == Some(Listing::ReadsOnly));
            vouched.map(str::to_string).collect()
        };
        let servers = self.servers.iter();
        LiveReads(
            servers
                .map(|(name, server)| (name.clone(), reads(server.as_ref())))
                .collect(),
        )
    }
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn origin(request: &Value) -> &str {
    text(request.get("to").unwrap_or(&Value::Null), "origin")
}

fn to(request: &Value) -> &Value {
    request.get("to").unwrap_or(&Value::Null)
}

/// The `--policy` row that allows just the write `request`, a `Fetch` or an `Invoke`.
pub(super) fn policy_row(request: &Value) -> String {
    let quoted = |s: &str| canonical(&Value::string(s));
    let to = to(request);
    if Destination::of(to) == Some(Destination::Tool) {
        return format!(
            "{{\"request\": \"invoke\", \"server\": {}, \"tool\": {}}}",
            quoted(text(to, "server")),
            quoted(text(to, "name"))
        );
    }
    format!(
        "{{\"request\": \"fetch\", \"to\": {}, \"method\": {}, \"path\": {}}}",
        quoted(origin(request)),
        quoted(text(request, "method")),
        quoted(text(request, "path"))
    )
}

impl Page {
    /// Whether a run opened: a file that is refused has none, and no destinations to tell of.
    pub fn opened(&self) -> bool {
        self.host.run.live().is_some() || self.host.run.bench().is_some()
    }

    /// The destinations of the run as it was opened: the endpoints a request may go to.
    pub fn destinations(&self) -> Vec<Value> {
        self.host.run.destinations()
    }

    /// Performs what `live` names for real. Its servers are those the page was opened with ([`Page::open_live`]): any
    /// other is left out, as its calls were judged by the Program's word.
    pub fn with_live(mut self, mut live: Live) -> Page {
        live.servers.retain(|name, _| self.host.run.judges_live(name));
        self.host.live = Some(live);
        self
    }
}

fn refusal(why: Stopped) -> Refusal {
    match why {
        Stopped::NotOffered => Refusal::NotOffered,
        Stopped::Declined => Refusal::Declined,
        Stopped::TooLarge => Refusal::TooLarge,
        Stopped::Limited => Refusal::Limited,
    }
}

/// What the run makes of a tool call's reply.
fn said(reply: Called) -> Outcome {
    match reply {
        Called::Answered(result) => Outcome::Invoked(result),
        Called::Refused(why) => Outcome::Refused(refusal(why)),
        Called::Failed(why) => Outcome::Failed(why),
    }
}

/// What the run makes of a model's outcome, where `by` answered.
fn ran(outcome: model::Outcome, by: AnsweredBy) -> Outcome {
    match outcome {
        model::Outcome::Answered(mut answer) => {
            answer.by = by;
            Outcome::Answered(answer)
        }
        model::Outcome::Refused(why) => Outcome::Refused(refusal(why)),
        model::Outcome::Failed(why) => Outcome::Failed(why),
        model::Outcome::Absent(absent) => Outcome::Failed(absent.why().to_string()),
    }
}

/// What the run says of a fallback, from the row `from` to the row `to`.
fn fell_back(absent: &Absent, from: &str, to: &str) -> String {
    let why = match absent {
        Absent::NotSent(why) => format!("{why}, so nothing was sent"),
        Absent::NoSuchModel(_) => "the provider answered 404 (no such model, or a wrong `url`)".to_string(),
    };
    format!("settings row `{from}`: {why}; the row `{to}` was asked")
}

impl Host {
    /// Whether `asked` is performed: a fetch to an origin that is, an ask where models are, or a call to a server that
    /// is.
    pub(super) fn is_live(&self, asked: &Asked) -> bool {
        let Some(live) = &self.live else {
            return false;
        };
        match asked.effect.request {
            "Fetch" => live.origins.iter().any(|o| o == origin(&asked.request)),
            "Ask" => live.models.is_some(),
            "Invoke" => live.servers.contains_key(text(to(&asked.request), "server")),
            _ => false,
        }
    }

    /// Performs `asked`, judged `judged`, what may change something only once the store's file holds the kept values.
    /// `Err` when nothing is stored or sent, which a note says: an act of the script failed, or the run has sent its most.
    pub(super) fn perform_live(&mut self, asked: &Asked, judged: Judged) -> Result<Outcome, Refusal> {
        if self.script_failed {
            const SAID: &str = "a line of the script failed, so nothing is sent from there on: this request and those \
                                after it are `.refused(why: .notOffered)`";
            if !self.notes.iter().any(|n| n == SAID) {
                self.notes.push(SAID.to_string());
            }
            return Err(Refusal::NotOffered);
        }
        self.within_most()?;
        if asked.effect.request == "Ask" {
            return self.ask_live(asked);
        }
        let kept = self.store.as_ref().map(|s| format!("{}\n", canonical(s)));
        let Some(live) = self.live.as_mut() else {
            return Ok(Outcome::Refused(Refusal::NotOffered));
        };
        if judged != Judged::Passes
            && let Some(Err(why)) = kept.map(|text| (live.keep)(&text))
        {
            return Ok(Outcome::Failed(format!(
                "not performed: the values it may depend on were not stored ({why})"
            )));
        }
        if asked.effect.request == "Invoke" {
            let server = live.servers.get_mut(text(to(&asked.request), "server"));
            let Some(server) = server else {
                return Ok(Outcome::Refused(Refusal::NotOffered));
            };
            self.live_sent += 1;
            return Ok(said(server.call(&asked.request, judged.effect())));
        }
        let body = match asked.bytes(&["body"]) {
            Some(bytes) => bytes.to_vec(),
            None if text(&asked.request, "body").is_empty() => Vec::new(),
            None => return Ok(Outcome::Failed("the bytes are not held".to_string())),
        };
        self.live_sent += 1;
        Ok(
            match perform(
                live.transport.as_ref(),
                &asked.request,
                body,
                &live.secrets,
                MAX_BLOB_BYTES,
            ) {
                Reply::Done { status, headers, body } => fetched(asked, status, &headers, body),
                Reply::TooLarge => Outcome::Refused(Refusal::TooLarge),
                Reply::Failed(why) => Outcome::Failed(why),
            },
        )
    }
}

impl Host {
    /// The refusal of a request past the most the run sends.
    fn within_most(&mut self) -> Result<(), Refusal> {
        if let Some(most) = self.live.as_ref().map(|l| l.most)
            && self.live_sent >= most
        {
            if !std::mem::replace(&mut self.past_most, true) {
                self.notes.push(format!(
                    "one run performs at most {most} live requests: this one and those after it are \
                     `.refused(why: .limited)`; `--live-most <n>` changes it"
                ));
            }
            return Err(Refusal::Limited);
        }
        Ok(())
    }

    /// Asks the `Model`'s preferred row and, only where that one is known not to have answered and the model falls
    /// back, its tier's.
    fn ask_live(&mut self, asked: &Asked) -> Result<Outcome, Refusal> {
        let to = to(&asked.request);
        let tier = text(to, "tier");
        let prefer = preferred(to);
        let models = self.live.as_ref().and_then(|l| l.models.as_ref());
        let row = |key: &str| models.and_then(|m| m.get(key)).cloned();
        let first = prefer.and_then(row);
        let may_fall = prefer.is_none() || Fallback::of(to) == Fallback::Tier;
        let second = row(tier).filter(|_| may_fall);
        let Some(first) = first else {
            return Ok(match second {
                Some(row) => ran(self.send_ask(asked, &row), AnsweredBy::Tier),
                None => Outcome::Failed("the settings have no row for this model; nothing was sent".to_string()),
            });
        };
        match (self.send_ask(asked, &first), second) {
            (model::Outcome::Absent(absent), Some(second)) => {
                self.within_most()?;
                self.notes.push(fell_back(&absent, &first.key, &second.key));
                Ok(ran(self.send_ask(asked, &second), AnsweredBy::Tier))
            }
            (outcome, _) => Ok(ran(outcome, AnsweredBy::Preferred)),
        }
    }

    /// One request of an ask, counted as a fetch's is.
    fn send_ask(&mut self, asked: &Asked, row: &Row) -> model::Outcome {
        let Some(live) = &self.live else {
            return model::Outcome::Refused(Stopped::NotOffered);
        };
        self.live_sent += 1;
        model::perform(live.transport.as_ref(), &asked.request, row, &live.secrets)
    }
}
