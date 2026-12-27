//! What a `Fetch` must be before any place may perform it (bench/HOST.md `[host.endpoint]`, `[host.fetch-request]`,
//! `[host.response-headers]`). Pure: a request is judged against the endpoints the build made, and a place attaches
//! nothing to one this refuses. No message repeats a value of the request: a Program computed it, and a bad secret
//! name may be a pasted key.

use crate::Destination;
use crate::limit::{Limit, without_limit};
use crate::tool::ToolEffect;
use wb_base::{Value, canonical};

/// The most response headers an outcome carries (the request's own cap is the same).
const MOST_HEADERS: usize = 32;

/// The longest secret name.
const LONGEST_SECRET_NAME: usize = 64;

/// The response headers every outcome keeps, lowercase.
const KEPT: [&str; 8] = [
    "cache-control",
    "content-length",
    "content-type",
    "date",
    "etag",
    "last-modified",
    "location",
    "retry-after",
];

/// Response headers that hold a credential: kept by no request, wanted or not.
const NEVER_KEPT: [&str; 6] = [
    "authorization",
    "cookie",
    "proxy-authorization",
    "proxy-authenticate",
    "set-cookie",
    "set-cookie2",
];

/// Request headers the host alone sets, or that would change where a request goes or what it does.
const RESERVED: [&str; 28] = [
    // a compressed reply would get an echoed secret past the search
    "accept-encoding",
    "authorization",
    "connection",
    "content-length",
    "cookie",
    "cookie2",
    "expect",
    "forwarded",
    "host",
    "keep-alive",
    "origin",
    "referer",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "x-http-method",
    "x-http-method-override",
    "x-method-override",
    "x-original-url",
    // servers and proxies that take the path or the host from these
    "x-backend-host",
    "x-host",
    "x-http-host-override",
    "x-original-host",
    "x-original-uri",
    "x-override-url",
    "x-rewrite-uri",
    "x-rewrite-url",
];

/// The prefixes of the same.
const RESERVED_PREFIXES: [&str; 3] = ["proxy-", "sec-", "x-forwarded-"];

/// Request headers refused only where a secret is sent: part of an echoed secret passes the search.
const PARTIAL: [&str; 2] = ["if-range", "range"];

/// A server behind CGI reads `_` as `-`, and may trim the name.
fn normal(lower: &str) -> String {
    lower.trim().replace('_', "-")
}

fn reserved(lower: &str) -> bool {
    let name = normal(lower);
    RESERVED.contains(&name.as_str()) || RESERVED_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// A header's name: an HTTP token.
fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// Why `origin` is no `https://<host>[:<port>]` written the one way (`http` for this machine alone).
pub fn origin_problem(origin: &str) -> Option<&'static str> {
    const SHAPE: &str = "an origin is `https://<host>` or `https://<host>:<port>`, lowercase, with nothing after it";
    let (secure, rest) = match (origin.strip_prefix("https://"), origin.strip_prefix("http://")) {
        (Some(rest), _) => (true, rest),
        (None, Some(rest)) => (false, rest),
        (None, None) => return Some(SHAPE),
    };
    // a path or a user: said before a `:` in either is taken for a port
    if rest.contains(['/', '@']) {
        return Some(SHAPE);
    }
    let (host, port) = match rest.strip_prefix("[::1]") {
        Some(after) => ("[::1]", after),
        None => rest.split_at(rest.find(':').unwrap_or(rest.len())),
    };
    let label = |l: &str| {
        !l.is_empty()
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    if host != "[::1]" && !host.split('.').all(label) {
        return Some(SHAPE);
    }
    if !port.is_empty() {
        let Some(digits) = port.strip_prefix(':') else {
            return Some(SHAPE);
        };
        let plain = digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
        match digits.parse::<u16>() {
            Ok(n) if plain && n != if secure { 443 } else { 80 } => {}
            _ => return Some("a port is a number from 1 to 65535, left out when it is the scheme's own"),
        }
    }
    if !secure && !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
        return Some("`http` is for this machine alone (`localhost`, `127.0.0.1`, `[::1]`): write `https`");
    }
    None
}

/// Why `path` is no path on the endpoint's own origin. The URL is the origin followed by the path, so a path that
/// starts with one `/` can name no other host.
fn path_problem(path: &str) -> Option<&'static str> {
    if !path.starts_with('/') || path.starts_with("//") {
        return Some("a path starts with one `/`");
    }
    if path.chars().any(|c| c.is_control() || matches!(c, '\\' | '?' | '#')) {
        return Some("a path has no `\\`, `?`, `#` or control character; give the query in `query`");
    }
    let b = path.as_bytes();
    let hex = |i: usize| b.get(i).is_some_and(u8::is_ascii_hexdigit);
    if (0..b.len()).any(|i| b[i] == b'%' && !(hex(i + 1) && hex(i + 2))) {
        return Some("a `%` in a path starts two hex digits");
    }
    // a browser resolves these before it sends, so the path read would not be the path asked for
    let dots = |s: &str| matches!(s.to_ascii_lowercase().replace("%2e", ".").as_str(), "." | "..");
    if path.split('/').any(dots) {
        return Some("a path has no `.` or `..` segment, `%2e` for a dot too; write the path as it is to be asked");
    }
    None
}

fn secret_of(case: &Value) -> &str {
    let name = case.get("key").and_then(|k| k.get("name"));
    name.and_then(Value::as_str).unwrap_or("")
}

/// What an endpoint's `auth` says: the secret's name, and the header that carries it.
pub(crate) fn auth_of(auth: &Value) -> (Option<&str>, Option<&str>) {
    if let Some(case) = auth.get("bearer") {
        return (Some(secret_of(case)), None);
    }
    if let Some(case) = auth.get("header") {
        let header = case.get("name").and_then(Value::as_str).unwrap_or("");
        return (Some(secret_of(case)), Some(header));
    }
    (None, None)
}

/// Whether `endpoint`'s requests carry a secret.
pub(crate) fn sends_secret(endpoint: &Value) -> bool {
    auth_of(endpoint.get("auth").unwrap_or(&Value::Null)).0.is_some()
}

/// The header of `endpoint`'s auth, lowercase, when it names its own.
pub fn auth_header(endpoint: &Value) -> Option<String> {
    let (_, header) = auth_of(endpoint.get("auth")?);
    header.map(str::to_ascii_lowercase)
}

/// Why `name` is no secret's name.
pub fn secret_name_problem(name: &str) -> Option<&'static str> {
    let plain = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    (name.is_empty() || name.len() > LONGEST_SECRET_NAME || !plain)
        .then_some("a secret's name is 1 to 64 letters, digits, `_` or `-`: the name, never the value")
}

/// Why an `Endpoint` constant cannot be called.
pub fn endpoint_problem(endpoint: &Value) -> Option<&'static str> {
    let origin = endpoint.get("origin").and_then(Value::as_str).unwrap_or("");
    if let Some(why) = origin_problem(origin) {
        return Some(why);
    }
    let (secret, header) = auth_of(endpoint.get("auth").unwrap_or(&Value::Null));
    if let Some(why) = secret.and_then(secret_name_problem) {
        return Some(why);
    }
    if let Some(h) = header {
        let lower = h.to_ascii_lowercase();
        if !is_token(h) || (lower != "authorization" && reserved(&lower)) {
            return Some("an auth header is a header name the host does not set itself");
        }
    }
    Limit::of(endpoint).problem()
}

/// An origin a Program may call and the secret it is sent there, if any: what a person reads before running it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scope {
    pub origin: String,
    /// The secret's name.
    pub secret: Option<String>,
    /// The header that carries it, when it is not `Authorization: Bearer`.
    pub header: Option<String>,
    pub limit: Limit,
}

impl std::fmt::Display for Scope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.origin)?;
        if let Some(secret) = &self.secret {
            write!(f, " secret {secret}")?;
        }
        if let Some(header) = &self.header {
            write!(f, " in header {header}")?;
        }
        if !self.limit.is_none() {
            write!(f, ", {}", self.limit)?;
        }
        Ok(())
    }
}

/// The scopes of the endpoints a place would call, sorted, each once. One `endpoint_problem` refuses is left out:
/// its values are not to be repeated.
pub fn scopes(destinations: &[Value]) -> Vec<Scope> {
    let mut out: Vec<Scope> = destinations
        .iter()
        .filter(|e| endpoint_problem(e).is_none())
        .map(|e| {
            let (secret, header) = auth_of(e.get("auth").unwrap_or(&Value::Null));
            Scope {
                origin: e.get("origin").and_then(Value::as_str).unwrap_or("").to_string(),
                secret: secret.map(str::to_string),
                header: header.map(str::to_string),
                limit: Limit::of(e),
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Whether `list` covers the destination `dest`: it holds one equal to it in all but the limit, by what it says (a list
/// read back from a log has its fields in another order), whose limit is no tighter than `dest`'s.
pub fn holds_destination(list: &[Value], dest: &Value) -> bool {
    let (text, limit) = (canonical(&without_limit(dest)), Limit::of(dest));
    list.iter()
        .any(|e| canonical(&without_limit(e)) == text && limit.no_looser_than(Limit::of(e)))
}

/// Why no place may perform `request` (a `Fetch` as the log writes it, its body `body_len` bytes), when `destinations`
/// are the destinations of the build the run opened with. `None`: it may be performed.
pub fn request_problem(request: &Value, destinations: &[Value], body_len: usize) -> Option<String> {
    let to = request.get("to").unwrap_or(&Value::Null);
    // the whole endpoint but its limit, so a constant's secret is sent to that constant's origin and nowhere else
    if !holds_destination(destinations, to) {
        return Some(
            "`to` is none of the endpoints this run may call: the endpoint (a `limit` raised or removed too) changed after the run opened, or was not \
             made in a top-level `let`. `wb check` lists them. To call another: in the page, edit the text and press Run \
             anyway on the card; headless, run it again"
                .to_string(),
        );
    }
    if let Some(why) = endpoint_problem(to) {
        return Some(format!("the endpoint is refused: {why}"));
    }
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    if let Some(why) = path_problem(&text(request, "path")) {
        return Some(why.to_string());
    }
    let own = auth_header(to);
    let secret = sends_secret(to);
    for h in request.get("headers").and_then(Value::as_array).unwrap_or_default() {
        let (name, value) = (text(h, "name"), text(h, "value"));
        let lower = name.to_ascii_lowercase();
        if !is_token(&name) {
            return Some("a header's name is an HTTP token".to_string());
        }
        if reserved(&lower) || own.as_deref() == Some(lower.as_str()) {
            return Some("a header the host sets, or that changes where a request goes, is not the Program's".into());
        }
        if secret && PARTIAL.contains(&normal(&lower).as_str()) {
            return Some("an endpoint with an `auth` is asked for no part of a response: leave out `Range`".into());
        }
        // a browser sends a header as Latin-1 and `curl` as UTF-8: past ASCII, other bytes than were shown would leave
        if !value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b)) {
            return Some(format!(
                "the header `{name}`: its value is visible ASCII characters, spaces and tabs"
            ));
        }
    }
    if body_len > 0 && matches!(request.get("method").and_then(Value::as_str), Some("get" | "head")) {
        return Some("a GET or a HEAD has no body".to_string());
    }
    None
}

/// Whether performing `request` changes something: any method but GET and HEAD, any call of a tool that does not say
/// it `reads`, and no `Ask` of a model, which is a read (`[host.ask]`). A request of a kind not known here changes
/// something.
pub fn writes(request: &Value) -> bool {
    let to = request.get("to").unwrap_or(&Value::Null);
    match Destination::of(to) {
        Some(Destination::Model) => false,
        Some(Destination::Tool) => ToolEffect::of(to) != ToolEffect::Reads,
        Some(Destination::Endpoint) | None => {
            !matches!(request.get("method").and_then(Value::as_str), Some("get" | "head"))
        }
    }
}

/// The headers of a response an outcome carries: the usual ones and those `want` names, names lowercased, in order,
/// at most 32; never one that holds a credential, nor the one the endpoint's auth fills (`auth_header`).
pub fn response_headers(all: &[(String, String)], want: &[String], auth_header: Option<&str>) -> Vec<(String, String)> {
    all.iter()
        .map(|(n, v)| (n.to_ascii_lowercase(), v.clone()))
        .filter(|(n, _)| {
            (KEPT.contains(&n.as_str()) || want.iter().any(|w| w.eq_ignore_ascii_case(n)))
                && !NEVER_KEPT.contains(&n.as_str())
                && auth_header != Some(n.as_str())
        })
        .take(MOST_HEADERS)
        .collect()
}
