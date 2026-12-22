//! The conversation with a local server, a line at a time: the start and listing, then each call.

use super::echo::Echoes;
use super::listing::{Pager, Tools};
use super::outcome::{self, nothing_sent};
use super::probe::{Era, Heard, Probe, Probed};
use super::rpc::{self, Answer, Incoming};
use super::{OpenError, modern, parse_outside, server};
use crate::caller::{Listing, Reply};
use crate::live::{Failure, LATE};
use crate::tool::ToolEffect;
use wb_base::Value;

/// What came in, as whatever carries the lines saw it.
pub enum Came<'a> {
    /// A line, without its newline.
    Line(&'a [u8]),
    /// `Limits::probe` passed since the first line.
    ProbeOver,
    /// A line passed [`super::MOST_REPLY`]: the server is to be ended.
    TooLong,
    /// The server ended.
    Ended,
    /// `Limits::start` or `Limits::call` passed.
    Late,
}

/// What to do about it, in order.
pub enum Step<T> {
    /// Write this line, adding the newline.
    Send(String),
    /// End the process and start it again.
    Restart,
    /// The end: nothing more is said after it.
    Done(T),
}

pub trait Talk {
    type Done;
    fn feed(&mut self, came: Came) -> Vec<Step<Self::Done>>;
}

/// What a line holds.
#[allow(clippy::large_enum_variant, reason = "it is read once and taken apart")]
enum Line {
    /// The message, as written and as read.
    Message(Value, Incoming),
    /// It starts as a JSON-RPC message does and is not JSON this place reads.
    Broken,
    /// No message, as a banner is.
    Noise,
}

fn read(line: &[u8]) -> Line {
    let Some(message) = std::str::from_utf8(line).ok().and_then(parse_outside) else {
        const MARK: &[u8] = b"\"jsonrpc\"";
        let meant = line.starts_with(b"{") && line.windows(MARK.len()).any(|w| w == MARK);
        return match meant {
            true => Line::Broken,
            false => Line::Noise,
        };
    };
    match rpc::read(&message) {
        Some(read) => Line::Message(message, read),
        None => Line::Noise,
    }
}

/// Whether a reply holds a secret's value, in its bytes or in a text of it.
fn held(echoes: &Echoes, line: &[u8], message: &Value) -> bool {
    echoes.in_bytes(line) || echoes.in_value(message)
}

enum Phase {
    Probing(Probe),
    Listing { era: Era, id: u64, pager: Pager },
    Over,
}

/// The start of a local server, up to its tools listed.
pub struct Opening<'a> {
    server: String,
    echoes: &'a Echoes,
    ids: u64,
    phase: Phase,
}

fn params<const N: usize>(era: Era, entries: [(&str, Value); N]) -> Value {
    match era {
        Era::Modern => modern::params(entries),
        Era::Legacy(_) => Value::object(entries),
    }
}

impl<'a> Opening<'a> {
    /// The start of the server `server`, and the first line to write.
    pub fn new(server: &str, echoes: &'a Echoes) -> (Opening<'a>, String) {
        let mut ids = 0;
        let (probe, line) = Probe::new(&mut ids);
        let opening = Opening {
            server: server.to_string(),
            echoes,
            ids,
            phase: Phase::Probing(probe),
        };
        (opening, line)
    }

    fn fail(&mut self, why: &str) -> Vec<Step<Result<Opened, OpenError>>> {
        self.phase = Phase::Over;
        let why = format!("the server `{}`: {why}", self.server);
        vec![Step::Done(Err(OpenError::Server(why)))]
    }

    /// A broken line while something was asked: its answer, as far as anyone can tell.
    fn broken(&mut self, line: &[u8], why: &str) -> Vec<Step<Result<Opened, OpenError>>> {
        match self.echoes.in_bytes(line) {
            true => self.fail(super::echo::ECHOED),
            false => self.fail(why),
        }
    }

    fn list(&mut self, era: Era, cursor: Option<String>, pager: Pager) -> Step<Result<Opened, OpenError>> {
        self.ids += 1;
        let params = match cursor {
            Some(cursor) => params(era, [("cursor", Value::string(cursor))]),
            None => params(era, []),
        };
        self.phase = Phase::Listing {
            era,
            id: self.ids,
            pager,
        };
        Step::Send(rpc::request(self.ids, "tools/list", params))
    }

    fn probed(&mut self, mut probe: Probe, heard: Heard) -> Vec<Step<Result<Opened, OpenError>>> {
        let mut out = Vec::new();
        for probed in probe.heard(heard, &mut self.ids) {
            match probed {
                Probed::Send(line) => out.push(Step::Send(line)),
                Probed::Restart => out.push(Step::Restart),
                Probed::Decided(era) => {
                    out.push(self.list(era, None, Pager::default()));
                    return out;
                }
                Probed::Refused(why) => return self.fail(&why),
            }
        }
        self.phase = Phase::Probing(probe);
        out
    }

    fn page(&mut self, era: Era, id: u64, mut pager: Pager, line: &[u8]) -> Vec<Step<Result<Opened, OpenError>>> {
        let (message, answer) = match read(line) {
            Line::Message(message, Incoming::Reply { id: said, answer }) if said == rpc::id_value(id) => {
                (message, answer)
            }
            Line::Broken => return self.broken(line, super::listing::UNREADABLE),
            other => {
                self.phase = Phase::Listing { era, id, pager };
                return match other {
                    Line::Message(_, Incoming::Request { id, method }) if matches!(era, Era::Legacy(_)) => {
                        vec![Step::Send(rpc::to_their_request(id, &method))]
                    }
                    _ => Vec::new(),
                };
            }
        };
        if held(self.echoes, line, &message) {
            return self.fail(super::echo::ECHOED);
        }
        let result = match answer {
            Answer::Result(result) => result,
            Answer::Error { code: Some(code), .. } => {
                return self.fail(&format!("it answered the listing with the JSON-RPC error {code}"));
            }
            _ => return self.fail(super::listing::UNREADABLE),
        };
        match pager.take(&result, line.len()) {
            Ok(Some(cursor)) => vec![self.list(era, Some(cursor), pager)],
            Ok(None) => {
                self.phase = Phase::Over;
                let opened = Opened {
                    server: self.server.clone(),
                    era,
                    ids: self.ids,
                    tools: pager.finish(),
                };
                vec![Step::Done(Ok(opened))]
            }
            Err(why) => self.fail(why),
        }
    }
}

impl Talk for Opening<'_> {
    type Done = Result<Opened, OpenError>;

    fn feed(&mut self, came: Came) -> Vec<Step<Self::Done>> {
        let phase = std::mem::replace(&mut self.phase, Phase::Over);
        if matches!(phase, Phase::Over) {
            return Vec::new();
        }
        match (came, phase) {
            (Came::Late, _) => self.fail(LATE),
            (Came::TooLong, _) => self.fail("it wrote a line past the most this place takes"),
            (Came::Line(line), Phase::Probing(probe)) => match read(line) {
                Line::Message(message, read) => {
                    if matches!(read, Incoming::Reply { .. }) && held(self.echoes, line, &message) {
                        return self.fail(super::echo::ECHOED);
                    }
                    self.probed(probe, Heard::Message(read))
                }
                Line::Broken => self.broken(line, "its reply did not read"),
                Line::Noise => {
                    self.phase = Phase::Probing(probe);
                    Vec::new()
                }
            },
            (Came::Line(line), Phase::Listing { era, id, pager }) => self.page(era, id, pager, line),
            (Came::ProbeOver, Phase::Probing(probe)) => self.probed(probe, Heard::Quiet),
            (Came::Ended, Phase::Probing(probe)) => self.probed(probe, Heard::Ended),
            (Came::Ended, _) => self.fail("it ended while starting"),
            (Came::ProbeOver, phase) => {
                self.phase = phase;
                Vec::new()
            }
            (_, Phase::Over) => Vec::new(),
        }
    }
}

/// A local server that has listed its tools.
pub struct Opened {
    server: String,
    era: Era,
    /// The last id used: none is used twice.
    ids: u64,
    tools: Tools,
}

impl Opened {
    pub fn listing(&self, tool: &str) -> Option<Listing> {
        self.tools.listing(tool)
    }

    pub fn names(&self) -> Vec<&str> {
        self.tools.names()
    }

    /// The call of `request` and the line that makes it; `Err` with the outcome of one that does not leave.
    pub fn call<'a>(
        &mut self,
        request: &Value,
        effect: ToolEffect,
        echoes: &'a Echoes,
    ) -> Result<(Call<'a>, String), Reply> {
        let (name, arguments) = server::asked(request, &self.server, &self.tools)?;
        self.ids += 1;
        let params = params(self.era, [("name", Value::string(name)), ("arguments", arguments)]);
        let call = Call {
            server: self.server.clone(),
            legacy: matches!(self.era, Era::Legacy(_)),
            id: self.ids,
            effect,
            echoes,
            over: false,
        };
        Ok((call, rpc::request(self.ids, "tools/call", params)))
    }

    /// The outcome of a call where the server has ended: it is not started again.
    pub fn ended() -> Reply {
        nothing_sent("the server had ended")
    }
}

/// One call that was written.
pub struct Call<'a> {
    server: String,
    legacy: bool,
    id: u64,
    effect: ToolEffect,
    echoes: &'a Echoes,
    over: bool,
}

impl Call<'_> {
    fn done(&mut self, came: outcome::Came) -> Vec<Step<Reply>> {
        self.over = true;
        vec![Step::Done(outcome::reply(came, self.effect, &self.server))]
    }

    fn unanswered(&mut self, why: &str) -> Vec<Step<Reply>> {
        self.done(outcome::Came::Transport(Failure::Unknown(why.to_string())))
    }

    fn line(&mut self, line: &[u8]) -> Vec<Step<Reply>> {
        match read(line) {
            Line::Message(message, Incoming::Reply { id, answer }) if id == rpc::id_value(self.id) => {
                let held = held(self.echoes, line, &message);
                self.done(match answer {
                    _ if held => outcome::Came::Echoed,
                    Answer::Result(result) => outcome::Came::Result(result),
                    Answer::Error { code, .. } => outcome::Came::Error(code),
                    Answer::Neither => outcome::Came::Unreadable,
                })
            }
            Line::Broken if self.echoes.in_bytes(line) => self.done(outcome::Came::Echoed),
            Line::Broken => self.done(outcome::Came::Unreadable),
            Line::Message(_, Incoming::Request { id, method }) if self.legacy => {
                vec![Step::Send(rpc::to_their_request(id, &method))]
            }
            _ => Vec::new(),
        }
    }
}

impl Talk for Call<'_> {
    type Done = Reply;

    fn feed(&mut self, came: Came) -> Vec<Step<Reply>> {
        if self.over {
            return Vec::new();
        }
        match came {
            Came::Line(line) => self.line(line),
            Came::ProbeOver => Vec::new(),
            Came::TooLong => self.done(outcome::Came::Transport(Failure::TooLarge)),
            Came::Ended => self.unanswered("the server ended before it answered"),
            Came::Late => {
                let params = Value::object([("requestId", rpc::id_value(self.id))]);
                let cancelled = rpc::notification("notifications/cancelled", Some(params));
                let mut out = vec![Step::Send(cancelled)];
                out.extend(self.done(outcome::Came::Transport(Failure::TimedOut)));
                out
            }
        }
    }
}
