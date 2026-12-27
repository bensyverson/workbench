//! A plain page's fetch (bench/HOST.md `[host.page-fetch]`): the call the page's browser is given, and what its answer
//! comes to. Pure: the page sends and says what happened; the words are the kit's. The secret's value is the page's
//! alone, so a call names the secret and never holds it.

use crate::line;
use crate::live::{ECHOED, FETCH_TIME, Method, PAST, fill_of, headers_of, text, url_of};
use wb_base::{Value, base64, canonical, parse};

/// The origin and the secret's name of the key a judged `Fetch` is sent with: `None` where it is sent none.
pub fn key_of(fetch: &Value) -> Option<(&str, &str)> {
    let fill = fill_of(fetch)?;
    Some((text(fetch.get("to")?, "origin"), fill.secret))
}

/// The call of a judged `Fetch` of a run of `file`, with its `body`, as JSON; the page takes no more than `most`
/// bytes of a response's body. `None` when its method is none.
pub fn call(fetch: &Value, file: &str, body: &[u8], most: u64) -> Option<String> {
    let method = Method::of(text(fetch, "method"))?;
    let headers = headers_of(fetch)
        .into_iter()
        .map(|(n, v)| Value::Array(vec![Value::string(n), Value::string(v)]))
        .collect();
    let mut call = vec![
        ("method", Value::string(method.name())),
        ("url", Value::string(url_of(fetch))),
        ("headers", Value::Array(headers)),
        ("body", Value::string(base64::encode(body))),
        ("most", Value::Number(most as f64)),
        ("ms", Value::Number(FETCH_TIME.as_millis() as f64)),
    ];
    if let Some(fill) = fill_of(fetch) {
        let (origin, _) = key_of(fetch)?;
        let auth = [
            ("header", Value::string(fill.header)),
            ("before", Value::string(fill.before)),
            // a key is held for one file
            ("file", Value::string(file)),
            ("origin", Value::string(origin)),
            ("secret", Value::string(fill.secret)),
        ];
        call.push(("auth", Value::object(auth)));
    }
    Some(canonical(&Value::object(call)))
}

/// What came of a page's fetch.
#[derive(Clone, Debug, PartialEq)]
pub enum Came {
    Done {
        status: u16,
        /// All the browser gave: `[host.response-headers]` is applied to the outcome.
        headers: Vec<(String, String)>,
    },
    /// `.failed`, and nothing was sent.
    Unsent(String),
    /// As `Unsent`, and the editor core did not take the request as remembered, so it has tallied nothing.
    Unrecorded(String),
    /// `.refused(why: .declined)`: no key was held when it was to leave. Nothing was sent.
    NoKey,
    /// `.refused(why: .tooLarge)`: a read's response.
    TooLarge,
    /// `.failed`: it may have left.
    Failed(String),
}

const UNREAD: &str = "the server could not be reached, or does not let a page call it";
const REDIRECT: &str = "the server answered with a redirect, and a browser does not say where it leads";
const TIME: &str = "the time limit passed";
const BROKEN: &str = "the response body stopped before its end";
const UNREADABLE: &str = "the page's answer could not be read";
const MAY: &str = "it may have been done";
const SENT: &str = "it was sent";

/// What the page said of the call of `fetch`: `reply` is its JSON (`{"status", "headers"}`, or `{"why"}`), `body` the
/// bytes it gave beside it, `most` what the call let it take.
pub fn came(fetch: &Value, reply: &str, body: u64, most: u64) -> Came {
    // what is not known to have been a read may have changed something
    let write = !Method::of(text(fetch, "method")).is_some_and(Method::reads);
    let failed = |why: &str, then: &str| {
        Came::Failed(match write {
            true => format!("{why}; {then}"),
            false => why.to_string(),
        })
    };
    let too_large = || match write {
        true => failed(PAST, MAY),
        false => Came::TooLarge,
    };
    let Ok(reply) = parse(reply) else {
        return failed(UNREADABLE, MAY);
    };
    let Some(why) = reply.get("why") else {
        return match response(&reply) {
            Some(_) if body > most => too_large(),
            Some((status, headers)) => Came::Done { status, headers },
            None => failed(UNREADABLE, MAY),
        };
    };
    match why.as_str().unwrap_or("") {
        "unsent" => match unsent(fetch, &reply) {
            Some(why) => Came::Unsent(why),
            None => failed(UNREADABLE, MAY),
        },
        "unread" => failed(UNREAD, MAY),
        "redirect" => failed(REDIRECT, SENT),
        "time" => failed(TIME, MAY),
        "broken" => failed(BROKEN, MAY),
        "tooLarge" => too_large(),
        "echo" => failed(ECHOED, SENT),
        "noKey" => Came::NoKey,
        "not_remembered" => Came::Unrecorded("the request could not be recorded first; nothing was sent".to_string()),
        _ => failed(UNREADABLE, MAY),
    }
}

fn response(reply: &Value) -> Option<(u16, Vec<(String, String)>)> {
    let status = reply.get("status").and_then(Value::as_f64)?;
    if status.fract() != 0.0 || !(100.0..=999.0).contains(&status) {
        return None;
    }
    let headers = reply.get("headers").and_then(Value::as_array)?;
    let headers = headers
        .iter()
        .filter_map(|p| match p.as_array()? {
            [name, value] => Some((name.as_str()?.to_owned(), value.as_str()?.to_owned())),
            _ => None,
        })
        .collect();
    Some((status as u16, headers))
}

/// Why nothing was sent: the browser would have dropped or changed a header, or read the URL another way.
fn unsent(fetch: &Value, reply: &Value) -> Option<String> {
    let what = match reply.get("header").and_then(Value::as_str) {
        Some(header) => format!("the header `{}`", line(header)),
        None => {
            reply.get("url")?;
            format!("the URL `{}`", line(&url_of(fetch)))
        }
    };
    Some(format!(
        "the browser would not send {what} as it is written; nothing was sent"
    ))
}
