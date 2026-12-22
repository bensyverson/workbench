//! The artifact's `sample` as an `Ask` speaks it (bench/HOST.md `[host.ask]`): what it is given, and how what it says
//! is read. The page's JavaScript calls it and hands back what it said; everything else is decided here. What comes
//! back is outside text, so nothing in it is trusted to have the shape it should.

use crate::Stopped;
use crate::ask::{Answer, Fallback, Source, Tier, reply_text};
use crate::asker::{ModelAsker, Reply};
use wb_base::{Value, canonical, parse};

/// How long a place may keep a stored answer, in milliseconds: an hour.
const STORED_MS: u32 = 3_600_000;

/// Led with where a list of turns would start from the assistant, which `sample` refuses.
pub(crate) const LEFT_OUT: &str = "Earlier messages of this conversation were left out.";

pub(crate) const JSON_ONLY: &str = "Reply with one JSON value and nothing else.";

/// The most bytes of an error's code an outcome repeats.
const MOST_CODE: usize = 64;

/// What the outcome says where the place's answer cannot be read.
const UNREADABLE: &str = "the place's answer did not read";

/// The artifact's `sample`.
pub(crate) struct Sample;

impl ModelAsker for Sample {
    /// `sample` names no model, so one that must not fall back has nobody to ask here.
    fn refused(&self, request: &Value) -> Option<Stopped> {
        let to = request.get("to").unwrap_or(&Value::Null);
        (Fallback::of(to) == Fallback::Refuse).then_some(Stopped::NotOffered)
    }

    fn call(&self, request: &Value, stored: bool) -> String {
        call(request, stored)
    }

    fn read(&self, request: &Value, reply: &str) -> Reply {
        read(request, reply)
    }
}

fn tier_word(tier: Tier) -> &'static str {
    match tier {
        Tier::Fast => "quick",
        Tier::Balanced => "default",
        Tier::Best => "complex",
    }
}

fn str_of<'v>(v: &'v Value, key: &str) -> &'v str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn asked_tier(request: &Value) -> Tier {
    let word = request.get("to").map_or("", |to| str_of(to, "tier"));
    Tier::parse(word).unwrap_or(Tier::Balanced)
}

fn turn(role: &str, content: &str) -> Value {
    Value::object([("role", Value::string(role)), ("content", Value::string(content))])
}

/// The `input`, `options` and `requires` of the call for `request` (an `Ask` the run judged), as JSON. `stored` says an
/// equal ask was made before by a run an edit has restarted, so the answer kept for it will do. `requires` names what
/// `limits()` must say the place has.
fn call(request: &Value, stored: bool) -> String {
    let messages = request.get("messages").and_then(Value::as_array).unwrap_or_default();
    let mut input = Vec::new();
    let system = str_of(request, "system");
    if !system.trim().is_empty() {
        input.push(turn("user", system));
    }
    if str_of(request, "format") == "json" {
        input.push(turn("user", JSON_ONLY));
    }
    if input.is_empty() && messages.first().is_some_and(|m| str_of(m, "from") == "assistant") {
        input.push(turn("user", LEFT_OUT));
    }
    input.extend(messages.iter().map(|m| {
        let role = if str_of(m, "from") == "assistant" {
            "assistant"
        } else {
            "user"
        };
        turn(role, str_of(m, "text"))
    }));

    let search = matches!(
        request.get("to").and_then(|to| to.get("search")),
        Some(Value::Bool(true))
    );
    // `sample` does not say that the search flag is part of what it stores an answer by, so a searching ask stores none
    let cache = if search {
        Value::Bool(false)
    } else {
        let mut cache = vec![("gcTime", Value::Number(f64::from(STORED_MS)))];
        if !stored {
            cache.push(("refresh", Value::Bool(true)));
        }
        Value::object(cache)
    };
    let mut options = vec![
        ("modelTier", Value::string(tier_word(asked_tier(request)))),
        ("cache", cache),
    ];
    if search {
        options.push(("webSearch", Value::Bool(true)));
    }
    let requires = search.then(|| Value::string("webSearch")).into_iter().collect();
    canonical(&Value::object([
        ("input", Value::Array(input)),
        ("options", Value::object(options)),
        ("requires", Value::Array(requires)),
    ]))
}

fn failed_code(error: &Value) -> Reply {
    let code = str_of(error, "code");
    match code {
        "not_granted" => Reply::Refused(Stopped::Declined),
        "sampling_disabled" | "not_declared" | "capability_disabled" | "capability_removed" => {
            Reply::Refused(Stopped::NotOffered)
        }
        "prompt_too_large" => Reply::Refused(Stopped::TooLarge),
        "rate_limited" => Reply::Refused(Stopped::Limited),
        // the words of every other code, unless it is no code at all
        _ if !code.is_empty()
            && code.len() <= MOST_CODE
            && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') =>
        {
            Reply::Failed(code.to_owned())
        }
        _ => Reply::Failed("the place failed, and did not say how".to_owned()),
    }
}

fn result(request: &Value, result: &Value) -> Option<Answer> {
    let text = result.get("text")?.as_str()?;
    let tier = match str_of(result, "modelTierApplied") {
        "quick" => Tier::Fast,
        "default" => Tier::Balanced,
        "complex" => Tier::Best,
        _ => asked_tier(request),
    };
    let truncated = matches!(result.get("truncated"), Some(Value::Bool(true)));
    let mut answer = Answer::new(reply_text(request, text), truncated, tier);
    let sources = result.get("sources").and_then(Value::as_array).unwrap_or_default();
    answer.sources = sources
        .iter()
        .filter_map(|s| {
            Some(Source {
                url: s.get("url")?.as_str()?.to_owned(),
                title: str_of(s, "title").to_owned(),
            })
        })
        .collect();
    Some(answer)
}

/// What the page said came of the call for `request`: `{"result": …}` as `sample` gave it, `{"error": …}` as it was
/// rejected, or `{"missing": …}` where the page had no `sample`, or one without what the call requires.
fn read(request: &Value, reply: &str) -> Reply {
    let unreadable = || Reply::Failed(UNREADABLE.to_owned());
    let Ok(said) = parse(reply) else {
        return unreadable();
    };
    if said.get("missing").is_some() {
        return Reply::Refused(Stopped::NotOffered);
    }
    if let Some(error) = said.get("error") {
        return failed_code(error);
    }
    let answer = said.get("result").and_then(|r| result(request, r));
    answer.map_or_else(unreadable, Reply::Answered)
}
