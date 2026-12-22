//! A model outside the place that runs the page (bench/HOST.md `[host.live]`): an `Ask` and a settings row
//! become a request, and its response an outcome. Pure: a transport sends.

mod chat;
mod messages;
mod row;
mod thinking;
mod turns;

use crate::Stopped;
use crate::ask::{Answer, Tier, is_model_name, reply_text};
use crate::live::{
    ECHOED, Failure, LATE, Method, PAST, Request, Response, Transport, Unanswered, exchange, own_headers,
};
use crate::mcp::parse_outside;
use crate::secrets::Secrets;
use std::time::Duration;
use turns::Turns;
use wb_base::{Value, canonical};

pub use row::{Api, Models, Row};
pub(crate) use row::{base_of, rows_of};

/// How long an answer may take.
pub const ASK_TIME: Duration = Duration::from_secs(600);

/// The most bytes of a provider's reply that are taken.
pub const MOST_REPLY: u64 = 4 * 1024 * 1024;

/// The most bytes of an error's code an outcome repeats.
const MOST_CODE: usize = 64;

const DECLINED: &str = "the model declined to answer";
const UNREADABLE: &str = "the provider's reply did not read";

/// One request format. A third is one file and one word of the settings.
pub(crate) trait Format {
    /// What is added to a row's base.
    fn path(&self) -> &'static str;
    /// The headers of its own.
    fn headers(&self) -> &'static [(&'static str, &'static str)];
    fn body(&self, model: &str, turns: Turns) -> Value;
    /// What a reply with status 200 says; `None` when it does not read.
    fn read(&self, reply: &Value) -> Option<Said>;
}

/// What a provider's reply says, before the kit has bounded any of it.
pub(crate) enum Said {
    Text {
        text: String,
        truncated: bool,
        tokens_in: Option<u32>,
        tokens_out: Option<u32>,
    },
    Declined,
    /// An error, with the part of the reply that holds it.
    Error(Value),
}

/// A token count, if `v` is one.
fn count(v: Option<&Value>) -> Option<u32> {
    let n = v?.as_f64()?;
    (n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n)).then_some(n as u32)
}

/// What came of asking one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Answered(Answer),
    Refused(Stopped),
    Failed(String),
    /// The row's model is known not to have answered: another may be asked.
    Absent(Absent),
}

/// How it is known, each with the outcome's words where no other model may be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Absent {
    /// Nothing was sent.
    NotSent(String),
    /// The request left, and the provider said it has no such model.
    NoSuchModel(String),
}

impl Absent {
    pub fn why(&self) -> &str {
        match self {
            Absent::NotSent(why) | Absent::NoSuchModel(why) => why,
        }
    }
}

/// The request for `ask` (an `Ask` as the log writes it, judged by [`crate::ask::problem`]) to `row`; `Err` with the
/// outcome of one that does not leave.
pub fn request_of(ask: &Value, row: &Row, secrets: &Secrets) -> Result<Request, Outcome> {
    let searches = ask.get("to").and_then(|to| to.get("search"));
    if matches!(searches, Some(Value::Bool(true))) {
        return Err(Outcome::Refused(Stopped::NotOffered));
    }
    let format = row.api.format();
    let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
    headers.extend(format.headers().iter().map(|(n, v)| (n.to_string(), v.to_string())));
    if let Some(name) = &row.secret {
        // not `Absent`: a key that is missing must be seen, not papered over by another model
        let value = secrets.value_for(name, &row.origin).ok_or_else(|| {
            Outcome::Failed(format!(
                "no secret is bound to the origin of settings row `{}`; nothing was sent",
                row.key
            ))
        })?;
        headers.push(("Authorization".to_string(), format!("Bearer {value}")));
    }
    own_headers(&mut headers, row.secret.is_some());
    Ok(Request {
        method: Method::Post,
        url: format!("{}{}", row.url, format.path()),
        headers,
        body: canonical(&format.body(&row.model, Turns::of(ask))).into_bytes(),
        most: MOST_REPLY,
        time: ASK_TIME,
    })
}

/// Sends `ask` to `row` once and says what came of it.
pub fn perform(transport: &dyn Transport, ask: &Value, row: &Row, secrets: &Secrets) -> Outcome {
    let request = match request_of(ask, row, secrets) {
        Ok(request) => request,
        Err(outcome) => return outcome,
    };
    let outcome = match exchange(transport, &request, secrets, row.secret.is_some()) {
        Ok(response) => outcome_of(ask, row, &response),
        Err(Unanswered::Held(why)) => Outcome::Failed(why.to_string()),
        Err(Unanswered::Failure(Failure::NotSent(why))) => Outcome::Absent(Absent::NotSent(why)),
        Err(Unanswered::Failure(Failure::Unknown(why))) => Outcome::Failed(why),
        Err(Unanswered::Failure(Failure::TimedOut)) => Outcome::Failed(LATE.to_string()),
        Err(Unanswered::Failure(Failure::TooLarge)) => Outcome::Failed(PAST.to_string()),
        Err(Unanswered::Failure(Failure::RequestTooLarge)) => Outcome::Refused(Stopped::TooLarge),
    };
    // the bytes were searched; what is read out of JSON may spell what they did not
    let read: Vec<&str> = match &outcome {
        Outcome::Answered(a) => vec![&a.text, &a.model],
        Outcome::Failed(why) => vec![why],
        Outcome::Absent(absent) => vec![absent.why()],
        Outcome::Refused(_) => Vec::new(),
    };
    match read.iter().any(|t| secrets.found_in(t.as_bytes())) {
        true => Outcome::Failed(ECHOED.to_string()),
        false => outcome,
    }
}

/// The error's code or type, the first that is a short word: all of a provider's error an outcome may repeat.
fn code_of(reply: &Value) -> Option<&str> {
    let error = reply.get("error")?;
    let word = |key: &str| {
        let text = error.get(key)?.as_str()?;
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
        ((1..=MOST_CODE).contains(&text.len()) && text.bytes().all(plain)).then_some(text)
    };
    word("code").or_else(|| word("type"))
}

/// Whether the error says the ask is past what the model takes.
fn context_exceeded(reply: &Value) -> bool {
    let is = |key: &str, word: &str| {
        let said = reply.get("error").and_then(|e| e.get(key)).and_then(Value::as_str);
        said == Some(word)
    };
    is("code", "context_length_exceeded") || is("type", "exceed_context_size_error")
}

fn with_code(mut why: String, reply: &Value) -> String {
    if let Some(code) = code_of(reply) {
        why.push_str(&format!(" (`{code}`)"));
    }
    why
}

fn outcome_of(ask: &Value, row: &Row, response: &Response) -> Outcome {
    let reply = std::str::from_utf8(&response.body).ok().and_then(parse_outside);
    let error = reply.as_ref().unwrap_or(&Value::Null);
    let key = &row.key;
    match response.status {
        200 => answered(ask, row, reply.as_ref()),
        400 if context_exceeded(error) => Outcome::Refused(Stopped::TooLarge),
        413 => Outcome::Refused(Stopped::TooLarge),
        429 => Outcome::Refused(Stopped::Limited),
        401 | 403 => Outcome::Failed(match row.secret {
            Some(_) => format!("the provider refused the key of settings row `{key}`"),
            None => format!("the provider wants a key, and settings row `{key}` names no secret"),
        }),
        404 => Outcome::Absent(Absent::NoSuchModel(with_code(
            format!("the provider has no such model, or the `url` is wrong (settings row `{key}`)"),
            error,
        ))),
        status => Outcome::Failed(with_code(format!("the provider answered with status {status}"), error)),
    }
}

/// What a 200 comes to.
fn answered(ask: &Value, row: &Row, reply: Option<&Value>) -> Outcome {
    let unreadable = || Outcome::Failed(UNREADABLE.to_string());
    let Some(reply) = reply else {
        return unreadable();
    };
    match row.api.format().read(reply) {
        None => unreadable(),
        Some(Said::Declined) => Outcome::Failed(DECLINED.to_string()),
        Some(Said::Error(holder)) => Outcome::Failed(with_code(
            "the provider answered 200 with an error".to_string(),
            &holder,
        )),
        Some(Said::Text {
            text,
            truncated,
            tokens_in,
            tokens_out,
        }) => {
            let asked = ask.get("to").and_then(|to| to.get("tier")).and_then(Value::as_str);
            let tier = asked.and_then(Tier::parse).unwrap_or(Tier::Balanced);
            let mut answer = Answer::new(reply_text(ask, &text), truncated, tier);
            let name = reply.get("model").and_then(Value::as_str);
            answer.model = name.filter(|n| is_model_name(n)).unwrap_or_default().to_string();
            answer.tokens_in = tokens_in;
            answer.tokens_out = tokens_out;
            Outcome::Answered(answer)
        }
    }
}
