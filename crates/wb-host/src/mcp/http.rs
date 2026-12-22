//! A remote server: each message one POST by the run's [`Transport`], its reply read whole.

use super::echo::{ECHOED, Echoes};
use super::listing::{Pager, Tools};
use super::outcome;
use super::rpc::{self, Answer, Incoming};
use super::{Limits, MOST_REPLY, OpenError, Server, events, legacy, modern, params, parse_outside, server};
use crate::caller::{Listing, Reply};
use crate::live::{Failure, LATE, Method, Request, Response, Transport, Unanswered, exchange, own_headers};
use crate::secrets::Secrets;
use crate::tool::ToolEffect;
use crate::{origin_problem, secret_name_problem};
use std::time::Duration;
use wb_base::Value;

/// The longest session id that is kept.
const MOST_SESSION: usize = 1024;

/// What a settings row says of a remote server.
pub struct RemoteRow<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub origin: &'a str,
    /// The name of the secret sent as `Authorization: Bearer`.
    pub secret: Option<&'a str>,
}

/// A remote server that has listed its tools. Dropping it ends its session, where it gave one.
pub struct Remote {
    transport: Box<dyn Transport>,
    name: String,
    url: String,
    /// The `Authorization` header's value.
    bearer: Option<String>,
    secrets: Secrets,
    echoes: Echoes,
    limits: Limits,
    speaking: Speaking,
    session: Option<String>,
    /// The server answered 404 to the session: the next call opens another.
    dropped: bool,
    ids: u64,
    tools: Tools,
}

/// The value of the header `name`.
fn header<'r>(response: &'r Response, name: &str) -> Option<&'r str> {
    let found = response
        .headers
        .iter()
        .find(|(n, _)| n.trim().eq_ignore_ascii_case(name));
    found.map(|(_, v)| v.trim())
}

fn json(bytes: &[u8]) -> Option<Value> {
    parse_outside(std::str::from_utf8(bytes).ok()?)
}

/// The reply to the request `id` in a response's body, one JSON message or an event stream that holds it, with the
/// message it came in.
fn reply_in(response: &Response, id: u64) -> Option<(Value, Answer)> {
    let ours = |message: Value| match rpc::read(&message)? {
        Incoming::Reply { id: said, answer } if said == rpc::id_value(id) => Some((message, answer)),
        _ => None,
    };
    let kind = header(response, "content-type").unwrap_or("application/json");
    let kind = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match kind.as_str() {
        "application/json" => ours(json(&response.body)?),
        "text/event-stream" => {
            let events = events::data(&response.body);
            events.iter().find_map(|data| ours(parse_outside(data)?))
        }
        _ => None,
    }
}

/// The code of the JSON-RPC error a refusal's body is.
fn error_code(response: &Response) -> Option<i64> {
    let body = json(&response.body)?;
    match rpc::error_of(body.get("error")?) {
        Answer::Error { code, .. } => code,
        _ => None,
    }
}

/// Whether a legacy server's answer says that it does not know the session: 404, as the spec has it, or 400 with an
/// error under no request's id, as servers built on an old sample answer.
fn forgot(response: &Response) -> bool {
    let unaddressed = || {
        json(&response.body)
            .is_some_and(|body| body.get("error").is_some() && body.get("id").is_none_or(|id| *id == Value::Null))
    };
    response.status == 404 || response.status == 400 && unaddressed()
}

/// Which messages the server is sent.
#[derive(Clone, Copy)]
enum Speaking {
    Modern,
    /// Within the handshake, before a version is settled.
    Handshake,
    Legacy(&'static str),
}

/// Why the start of a server stopped.
enum Stop {
    /// An answer of this status that says the server may be a legacy one.
    Legacy(u16),
    Failed(String),
}

impl Remote {
    /// Reaches the server of `row` and lists its tools. `secrets` are all the run holds, searched for in every reply;
    /// `elapsed` is the time since this was asked, by which `limits.start` is one time for every request of it.
    pub fn open(
        row: RemoteRow,
        transport: Box<dyn Transport>,
        secrets: Secrets,
        limits: Limits,
        elapsed: &dyn Fn() -> Duration,
    ) -> Result<Remote, OpenError> {
        let name = row.name.to_string();
        let binds = |why: &str| OpenError::Binds(format!("the server `{name}`: {why}"));
        if let Some(why) = origin_problem(row.origin) {
            return Err(binds(why));
        }
        let under = row.url.strip_prefix(row.origin);
        let under = under.is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?']));
        if !under || !row.url.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(binds("its `url` is not one of its origin"));
        }
        let bearer = match row.secret {
            None => None,
            Some(secret) if secret_name_problem(secret).is_some() => return Err(binds("`secret` is no name")),
            Some(secret) => match secrets.value_for(secret, row.origin) {
                Some(value) => Some(format!("Bearer {value}")),
                None => return Err(binds("no secret is bound to its origin")),
            },
        };
        let mut remote = Remote {
            transport,
            name: name.clone(),
            url: row.url.to_string(),
            bearer,
            echoes: Echoes::new(secrets.clone(), Vec::new()),
            secrets,
            limits,
            speaking: Speaking::Modern,
            session: None,
            dropped: false,
            ids: 0,
            tools: Tools::default(),
        };
        remote
            .start(elapsed)
            .map_err(|why| OpenError::Server(format!("the server `{name}`: {why}")))?;
        Ok(remote)
    }

    fn request(&self, method: Method, era: Vec<(String, String)>, body: String, time: Duration) -> Request {
        let mut headers = vec![
            ("content-type".to_string(), "application/json".to_string()),
            ("accept".to_string(), "application/json, text/event-stream".to_string()),
        ];
        headers.extend(era);
        if let Some(session) = &self.session {
            headers.push(("Mcp-Session-Id".to_string(), session.clone()));
        }
        if let Some(bearer) = &self.bearer {
            headers.push(("Authorization".to_string(), bearer.clone()));
        }
        own_headers(&mut headers, self.bearer.is_some());
        Request {
            method,
            url: self.url.clone(),
            headers,
            body: body.into_bytes(),
            most: MOST_REPLY as u64,
            time,
        }
    }

    /// The headers of a message of the kind the server is.
    fn era_headers(&self, method: &str, name: Option<&str>) -> Vec<(String, String)> {
        match self.speaking {
            Speaking::Modern => modern::headers(method, name),
            Speaking::Handshake => Vec::new(),
            Speaking::Legacy(version) => vec![("MCP-Protocol-Version".to_string(), version.to_string())],
        }
    }

    fn params<const N: usize>(&self, entries: [(&str, Value); N]) -> Value {
        match self.speaking {
            Speaking::Modern => modern::params(entries),
            Speaking::Handshake | Speaking::Legacy(_) => Value::object(entries),
        }
    }

    /// Whether a response's body is JSON that holds a secret's value once decoded.
    fn held(&self, response: &Response) -> bool {
        json(&response.body).is_some_and(|body| self.echoes.in_value(&body))
    }

    fn post(&self, request: &Request) -> Result<Response, Unanswered> {
        exchange(&*self.transport, request, &self.secrets, self.bearer.is_some())
    }

    /// Sends one message of the start, within what is left of its time.
    fn starting(&self, method: &str, body: String, elapsed: &dyn Fn() -> Duration) -> Result<Response, Stop> {
        let left = self.limits.start.checked_sub(elapsed()).filter(|d| !d.is_zero());
        let left = left.ok_or_else(|| Stop::Failed(LATE.to_string()))?;
        let request = self.request(Method::Post, self.era_headers(method, None), body, left);
        self.post(&request).map_err(|e| {
            Stop::Failed(match e {
                Unanswered::Held(why) => why.to_string(),
                Unanswered::Failure(Failure::NotSent(why) | Failure::Unknown(why)) => why,
                Unanswered::Failure(Failure::TimedOut) => LATE.to_string(),
                Unanswered::Failure(Failure::TooLarge) => "its reply passed the most this place takes".into(),
                Unanswered::Failure(Failure::RequestTooLarge) => "the request is past what is sent".into(),
            })
        })
    }

    /// The result of the request `id` of the start, and the response it came in.
    fn answered(&self, response: Response, id: u64) -> Result<(Value, Response), Stop> {
        let code = |code: i64| format!("it answered with the JSON-RPC error {code}");
        if self.held(&response) {
            return Err(Stop::Failed(ECHOED.to_string()));
        }
        let failed = match response.status {
            200 => match reply_in(&response, id) {
                Some((message, _)) if self.echoes.in_value(&message) => ECHOED.to_string(),
                Some((_, Answer::Result(result))) => return Ok((result, response)),
                // the first answer of all, before anything says that the server is modern
                Some((_, Answer::Error { code: c, .. })) if id == 1 && !c.is_some_and(modern::is_error_code) => {
                    return Err(Stop::Legacy(response.status));
                }
                Some((_, Answer::Error { code: Some(c), .. })) => code(c),
                _ => "its reply did not read".to_string(),
            },
            401 | 403 => "it refused the key, or wants a person to sign in, which `wb` does not do".to_string(),
            status @ (400 | 404 | 405) => match error_code(&response).filter(|c| modern::is_error_code(*c)) {
                Some(c) if status == 400 => code(c),
                _ => return Err(Stop::Legacy(status)),
            },
            status => format!("it answered with status {status}"),
        };
        Err(Stop::Failed(failed))
    }

    /// Every page of the listing.
    fn list(&mut self, elapsed: &dyn Fn() -> Duration) -> Result<(), Stop> {
        let mut pager = match self.speaking {
            Speaking::Modern => Pager::marked(),
            Speaking::Handshake | Speaking::Legacy(_) => Pager::default(),
        };
        let mut cursor: Option<String> = None;
        loop {
            self.ids += 1;
            let params = match cursor.take() {
                Some(cursor) => self.params([("cursor", Value::string(cursor))]),
                None => self.params([]),
            };
            let body = rpc::request(self.ids, "tools/list", params);
            let response = self.starting("tools/list", body, elapsed)?;
            let (result, response) = self.answered(response, self.ids)?;
            let failed = |why: &str| Stop::Failed(why.to_string());
            cursor = pager.take(&result, response.body.len()).map_err(failed)?;
            if cursor.is_none() {
                self.tools = pager.finish();
                return Ok(());
            }
        }
    }

    fn handshake(&mut self, elapsed: &dyn Fn() -> Duration) -> Result<(), Stop> {
        self.speaking = Speaking::Handshake;
        self.ids += 1;
        let body = rpc::request(self.ids, "initialize", legacy::initialize_params());
        let response = self.starting("initialize", body, elapsed)?;
        let (result, response) = self.answered(response, self.ids)?;
        let unspoken = || Stop::Failed("it speaks no version of MCP that this client does".to_string());
        let version = legacy::version_of(&result).ok_or_else(unspoken)?;
        if let Some(session) = header(&response, "mcp-session-id") {
            let visible = session.bytes().all(|b| b.is_ascii_graphic());
            if session.is_empty() || session.len() > MOST_SESSION || !visible {
                return Err(Stop::Failed("the session id it gave is none".to_string()));
            }
            self.session = Some(session.to_string());
        }
        self.speaking = Speaking::Legacy(version);
        let body = rpc::notification(legacy::INITIALIZED, None);
        match self.starting(legacy::INITIALIZED, body, elapsed)?.status {
            200..=299 => Ok(()),
            status => Err(Stop::Failed(format!("it answered with status {status}"))),
        }
    }

    fn start(&mut self, elapsed: &dyn Fn() -> Duration) -> Result<(), String> {
        let neither = |stop| match stop {
            Stop::Failed(why) => why,
            Stop::Legacy(_) => "it refused both a modern request and `initialize`".to_string(),
        };
        match self.list(elapsed) {
            Err(Stop::Legacy(_)) => {
                self.handshake(elapsed).map_err(neither)?;
                self.list(elapsed).map_err(|stop| match stop {
                    Stop::Failed(why) => why,
                    Stop::Legacy(status) => format!("it answered the listing with status {status}"),
                })
            }
            end => end.map_err(neither),
        }
    }

    /// Opens a session in a dropped one's place; the listing, and what was judged by it, stands.
    fn renew(&mut self) -> Result<(), Reply> {
        self.session = None;
        // half the start's time for `initialize`, and half for its notification
        let half = self.limits.start / 2;
        self.handshake(&move || half).map_err(|stop| {
            let why = match stop {
                Stop::Failed(why) => why,
                Stop::Legacy(status) => format!("it answered with status {status}"),
            };
            outcome::nothing_sent(&format!("no new session: {why}"))
        })?;
        self.dropped = false;
        Ok(())
    }

    /// Tells a legacy server that nobody waits for the request `id`, and reads nothing of what it says.
    fn cancel(&self, id: u64) {
        let params = Value::object([("requestId", rpc::id_value(id))]);
        let body = rpc::notification("notifications/cancelled", Some(params));
        let headers = self.era_headers("", None);
        let _ = self
            .transport
            .send(&self.request(Method::Post, headers, body, self.limits.end));
    }

    fn called(&mut self, request: &Value) -> Result<outcome::Came, Reply> {
        let (name, arguments) = server::asked(request, &self.name, &self.tools)?;
        let name = name.to_string();
        let name = name.as_str();
        if self.dropped {
            self.renew()?;
        }
        let mut headers = self.era_headers("tools/call", Some(name));
        let marked = params::headers(self.tools.marks(name), &arguments);
        headers.extend(
            marked.ok_or_else(|| outcome::nothing_sent("an argument the server wants as a header cannot be one"))?,
        );
        self.ids += 1;
        let entries = [("name", Value::string(name)), ("arguments", arguments)];
        let params = self.params(entries);
        let body = rpc::request(self.ids, "tools/call", params);
        let request = self.request(Method::Post, headers, body, self.limits.call);
        let posted = self.post(&request);
        if matches!(self.speaking, Speaking::Legacy(_)) {
            match &posted {
                Err(Unanswered::Failure(Failure::TimedOut)) => self.cancel(self.ids),
                Ok(response) if self.session.is_some() && forgot(response) => {
                    self.session = None;
                    self.dropped = true;
                }
                _ => {}
            }
        }
        Ok(match posted {
            Err(Unanswered::Held(why)) => outcome::Came::Held(why),
            Err(Unanswered::Failure(failure)) => outcome::Came::Transport(failure),
            Ok(response) if self.held(&response) => outcome::Came::Echoed,
            Ok(response) if response.status == 200 => match reply_in(&response, self.ids) {
                Some((message, _)) if self.echoes.in_value(&message) => outcome::Came::Echoed,
                Some((_, Answer::Result(result))) => outcome::Came::Result(result),
                Some((_, Answer::Error { code, .. })) => outcome::Came::Error(code),
                _ => outcome::Came::Unreadable,
            },
            Ok(response) => match (response.status, error_code(&response)) {
                (status @ (401 | 403 | 429), _) | (status, None) => outcome::Came::Status(status),
                (_, code) => outcome::Came::Error(code),
            },
        })
    }
}

impl Server for Remote {
    fn listing(&self, tool: &str) -> Option<Listing> {
        self.tools.listing(tool)
    }

    fn names(&self) -> Vec<&str> {
        self.tools.names()
    }

    fn call(&mut self, request: &Value, effect: ToolEffect) -> Reply {
        match self.called(request) {
            Ok(came) => outcome::reply(came, effect, &self.name),
            Err(reply) => reply,
        }
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        if self.session.is_none() {
            return;
        }
        let headers = self.era_headers("", None);
        let request = self.request(Method::Delete, headers, String::new(), self.limits.end);
        // nobody reads the answer
        let _ = self.transport.send(&request);
    }
}
