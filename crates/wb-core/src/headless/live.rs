//! `wb run --live` (bench/HOST.md `[host.live]`): a fetch to an origin the person named is performed by the transport
//! the caller gives. The core opens no connection and reads no file of its own.

use super::Page;
use super::host::Host;
use crate::session_run::fetched;
use wb_base::{Value, canonical};
use wb_host::live::{Reply, Transport, perform};
use wb_host::secrets::Secrets;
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
    /// Their endpoints' secrets, each bound to its origin.
    pub secrets: Secrets,
    pub transport: Box<dyn Transport>,
    /// Called with the store's text before a write leaves.
    pub keep: KeptWriter,
    /// The most requests handed to `transport` in the run; past it they are `.refused(why: .limited)`.
    pub most: u32,
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn origin(request: &Value) -> &str {
    text(request.get("to").unwrap_or(&Value::Null), "origin")
}

/// The `--policy` row that allows just the write `request`.
pub(super) fn policy_row(request: &Value) -> String {
    let quoted = |s: &str| canonical(&Value::string(s));
    format!(
        "{{\"request\": \"fetch\", \"to\": {}, \"method\": {}, \"path\": {}}}",
        quoted(origin(request)),
        quoted(text(request, "method")),
        quoted(text(request, "path"))
    )
}

impl Page {
    /// The destinations of the run as it was opened: the endpoints a request may go to.
    pub fn destinations(&self) -> Vec<Value> {
        self.host.run.destinations()
    }

    /// Performs the fetches to `live.origins` for real.
    pub fn with_live(mut self, live: Live) -> Page {
        self.host.live = Some(live);
        self
    }
}

impl Host {
    /// Whether `asked` is a fetch to an origin that is performed.
    pub(super) fn is_live(&self, asked: &Asked) -> bool {
        let origins = self.live.as_ref().map_or(&[][..], |l| &l.origins);
        asked.effect.request == "Fetch" && origins.iter().any(|o| o == origin(&asked.request))
    }

    /// Performs the fetch `asked`, a write only once the store's file holds the kept values. `Err` when nothing is
    /// stored or sent, which a note says: an act of the script failed, or the run has sent its most.
    pub(super) fn perform_live(&mut self, asked: &Asked) -> Result<Outcome, Refusal> {
        if self.script_failed {
            const SAID: &str = "a line of the script failed, so nothing is sent from there on: this request and those \
                                after it are `.refused(why: .notOffered)`";
            if !self.notes.iter().any(|n| n == SAID) {
                self.notes.push(SAID.to_string());
            }
            return Err(Refusal::NotOffered);
        }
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
        let kept = self.store.as_ref().map(|s| format!("{}\n", canonical(s)));
        let Some(live) = self.live.as_mut() else {
            return Ok(Outcome::Refused(Refusal::NotOffered));
        };
        if wb_host::writes(&asked.request)
            && let Some(Err(why)) = kept.map(|text| (live.keep)(&text))
        {
            return Ok(Outcome::Failed(format!(
                "not performed: the values it may depend on were not stored ({why})"
            )));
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
