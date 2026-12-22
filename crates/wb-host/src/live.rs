//! A live fetch (bench/HOST.md `[host.live]`): the transport's trait, the URL and headers of a judged `Fetch`, and
//! what comes of the reply. Pure: a transport sends. `Request`, `Response` and `Transport` know nothing of a `Fetch`,
//! so that a model's provider can use them.

use crate::secrets::Secrets;
use crate::{auth_of, sends_secret};
use std::time::Duration;
use wb_base::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    /// The method as the request line says it.
    pub fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Head => "HEAD",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }

    /// Whether it asks for no change.
    pub fn reads(self) -> bool {
        matches!(self, Method::Get | Method::Head)
    }

    pub(crate) fn of(case: &str) -> Option<Method> {
        Some(match case {
            "get" => Method::Get,
            "head" => Method::Head,
            "post" => Method::Post,
            "put" => Method::Put,
            "patch" => Method::Patch,
            "delete" => Method::Delete,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: Method,
    /// Encoded: sent as it is written here.
    pub url: String,
    /// Sent in order. A secret may be among the values.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The most bytes of a response body to take.
    pub most: u64,
    /// The longest the whole exchange may take.
    pub time: Duration,
}

/// The time a `Fetch` has.
pub const FETCH_TIME: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// Every byte the server said before and after the body, for the echo search.
    pub head: Vec<u8>,
    pub body: Vec<u8>,
}

/// Why there is no response. The words are the kit's: what a server or a child says is never in them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Nothing was sent.
    NotSent(String),
    /// It may have been sent, and done.
    Unknown(String),
    /// Its time ran out: as `Unknown`, and the other side may be at it still.
    TimedOut,
    /// The response's body passed `most`: it was sent.
    TooLarge,
    /// The request is past what this transport sends: nothing was sent.
    RequestTooLarge,
}

/// How `Failure::TimedOut` is said.
pub const LATE: &str = "no answer in time";

pub trait Transport {
    /// Sends `request` once, following no redirect. It returns: a transport has its own time limits.
    fn send(&self, request: &Request) -> Result<Response, Failure>;
}

/// What came of a live `Fetch`.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Done {
        status: u16,
        /// All of them: `[host.response-headers]` is applied to the outcome.
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    /// `.refused(why: .tooLarge)`: a read's response, or a request that never left.
    TooLarge,
    Failed(String),
}

/// `text` with every byte but the unreserved ones and `keep` as `%XX`.
fn encode(text: &str, keep: &[u8], out: &mut String) {
    for &b in text.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || keep.contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
}

pub(crate) fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn pairs<'v>(fetch: &'v Value, key: &str) -> impl Iterator<Item = (&'v str, &'v str)> {
    let list = fetch.get(key).and_then(Value::as_array).unwrap_or_default();
    list.iter().map(|p| (text(p, "name"), text(p, "value")))
}

/// The URL: the endpoint's origin, the path and the query. A `%` of the path was judged to start two hex digits and is
/// kept; `/` and the characters a path may hold as they are stay, everything else is encoded.
pub(crate) fn url_of(fetch: &Value) -> String {
    let mut url = text(fetch.get("to").unwrap_or(&Value::Null), "origin").to_string();
    encode(text(fetch, "path"), b"/%!$&'()*+,;=:@", &mut url);
    for (i, (name, value)) in pairs(fetch, "query").enumerate() {
        url.push(if i == 0 { '?' } else { '&' });
        encode(name, b"", &mut url);
        url.push('=');
        encode(value, b"", &mut url);
    }
    url
}

/// The Program's headers of a judged `Fetch`, in order.
pub(crate) fn headers_of(fetch: &Value) -> Vec<(String, String)> {
    pairs(fetch, "headers")
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect()
}

/// What an endpoint's auth fills a request with, the secret's value apart.
pub(crate) struct Fill<'v> {
    pub secret: &'v str,
    pub header: &'v str,
    /// What goes before the value in the header.
    pub before: &'static str,
}

/// `None` where the endpoint of `fetch` is sent no secret.
pub(crate) fn fill_of(fetch: &Value) -> Option<Fill<'_>> {
    let auth = fetch.get("to").and_then(|to| to.get("auth")).unwrap_or(&Value::Null);
    let (secret, header) = auth_of(auth);
    Some(Fill {
        secret: secret?,
        header: header.unwrap_or("Authorization"),
        before: if header.is_some() { "" } else { "Bearer " },
    })
}

/// The request of a `Fetch` the run judged, its endpoint's secret attached: `Err` with why nothing may be sent.
pub fn request_of(fetch: &Value, body: Vec<u8>, secrets: &Secrets, most: u64) -> Result<Request, &'static str> {
    let method = Method::of(text(fetch, "method")).ok_or("the method is none; nothing was sent")?;
    let to = fetch.get("to").unwrap_or(&Value::Null);
    let mut headers = headers_of(fetch);
    let fill = fill_of(fetch);
    if let Some(fill) = &fill {
        let value = secrets
            .value_for(fill.secret, text(to, "origin"))
            .ok_or("no secret is bound to this origin; nothing was sent")?;
        headers.push((fill.header.to_string(), format!("{}{value}", fill.before)));
    }
    own_headers(&mut headers, fill.is_some());
    Ok(Request {
        method,
        url: url_of(fetch),
        headers,
        body,
        most,
        time: FETCH_TIME,
    })
}

/// The headers every request has, whatever sends it.
pub(crate) fn own_headers(headers: &mut Vec<(String, String)>, carries_secret: bool) {
    // a reply encoded unasked could not be searched for the secret
    if carries_secret {
        headers.push(("accept-encoding".to_string(), "identity".to_string()));
    }
    if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("user-agent")) {
        let ua = concat!("wb/", env!("CARGO_PKG_VERSION"));
        headers.push(("user-agent".to_string(), ua.to_string()));
    }
}

/// Whether `headers` say the body is not the bytes the server meant.
fn encoded(headers: &[(String, String)]) -> bool {
    headers
        .iter()
        .any(|(n, v)| n.trim().eq_ignore_ascii_case("content-encoding") && !v.trim().eq_ignore_ascii_case("identity"))
}

pub(crate) const PAST: &str = "the response body passed the most this place takes";

/// Why nothing of a response came to be read.
pub(crate) enum Unanswered {
    Failure(Failure),
    /// A response came and nothing of it is kept, for this reason.
    Held(&'static str),
}

pub(crate) const ECHOED: &str = "the response held the secret";

/// Sends `request` once and gives back a response that may be read: one within `most`, that holds no secret's value
/// and, where the request carried one, that could be searched for it.
pub(crate) fn exchange(
    transport: &dyn Transport,
    request: &Request,
    secrets: &Secrets,
    carries_secret: bool,
) -> Result<Response, Unanswered> {
    let r = transport.send(request).map_err(Unanswered::Failure)?;
    if r.body.len() as u64 > request.most {
        return Err(Unanswered::Failure(Failure::TooLarge));
    }
    let echoed = secrets.found_in(&r.head)
        || secrets.found_in(&r.body)
        || r.headers
            .iter()
            .any(|(n, v)| secrets.found_in(n.as_bytes()) || secrets.found_in(v.as_bytes()));
    if echoed {
        return Err(Unanswered::Held(ECHOED));
    }
    if carries_secret && !r.body.is_empty() && encoded(&r.headers) {
        return Err(Unanswered::Held(
            "the response was encoded, so it could not be searched for the secret",
        ));
    }
    Ok(r)
}

/// Sends a judged `Fetch` and says what came of it. A response that holds a secret's value, or that cannot be searched
/// for one the request carried, is failed and nothing of it is kept.
pub fn perform(transport: &dyn Transport, fetch: &Value, body: Vec<u8>, secrets: &Secrets, most: u64) -> Reply {
    let request = match request_of(fetch, body, secrets, most) {
        Ok(request) => request,
        Err(why) => return Reply::Failed(why.to_string()),
    };
    let write = !request.method.reads();
    let failed = |why: &str, then: &str| {
        Reply::Failed(if write {
            format!("{why}; {then}")
        } else {
            why.to_string()
        })
    };
    let carries_secret = sends_secret(fetch.get("to").unwrap_or(&Value::Null));
    match exchange(transport, &request, secrets, carries_secret) {
        Ok(r) => Reply::Done {
            status: r.status,
            headers: r.headers,
            body: r.body,
        },
        Err(Unanswered::Held(why)) => failed(why, "it was sent"),
        Err(Unanswered::Failure(Failure::NotSent(why))) => Reply::Failed(why),
        Err(Unanswered::Failure(Failure::Unknown(why))) => failed(&why, "it may have been done"),
        Err(Unanswered::Failure(Failure::TimedOut)) => failed(LATE, "it may have been done"),
        Err(Unanswered::Failure(Failure::TooLarge)) if write => failed(PAST, "it may have been done"),
        Err(Unanswered::Failure(Failure::TooLarge | Failure::RequestTooLarge)) => Reply::TooLarge,
    }
}
