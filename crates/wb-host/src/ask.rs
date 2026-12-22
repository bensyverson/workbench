//! What an `Ask` must be before any place may perform it, what its reply reads as, and how a card names a model
//! (bench/HOST.md `[host.model]`, `[host.ask]`). Pure, so every place that asks a model judges alike. No message
//! repeats a value of the request.

use crate::limit::Limit;
use wb_base::{Value, parse};

/// The most bytes of text an ask carries in all: `system` and every message.
pub const MOST_TEXT: usize = 256 * 1024;

/// The most sources an `Answer` holds (`host`'s `[Source max 16]`).
const MOST_SOURCES: usize = 16;

/// How strong a model is asked for: `host`'s `Tier`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Fast,
    Balanced,
    Best,
}

impl Tier {
    /// The `Tier` member's name.
    pub fn word(self) -> &'static str {
        match self {
            Tier::Fast => "fast",
            Tier::Balanced => "balanced",
            Tier::Best => "best",
        }
    }

    pub fn parse(word: &str) -> Option<Tier> {
        [Tier::Fast, Tier::Balanced, Tier::Best]
            .into_iter()
            .find(|t| t.word() == word)
    }
}

/// Why no place may perform an ask: the outcome it gets instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// `.failed(why: …)`.
    Failed(String),
    /// `.refused(why: .tooLarge)`.
    TooLarge,
}

fn text_of<'v>(v: &'v Value, key: &str) -> &'v str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Why no place would ask the model `to`: its limit.
pub fn model_problem(to: &Value) -> Option<&'static str> {
    Limit::of(to).problem()
}

/// Why no place may perform `request` (an `Ask` as the log writes it), when `destinations` are what the run may call.
/// `None`: it may be performed.
pub fn problem(request: &Value, destinations: &[Value]) -> Option<Stop> {
    let fail = |why: &str| Some(Stop::Failed(why.to_string()));
    let to = request.get("to").unwrap_or(&Value::Null);
    // the whole model but its limit, so neither a higher tier nor a search passes for one the run opened with
    if !crate::net::holds_destination(destinations, to) {
        return fail(
            "`to` is none of the models this run may ask: the model (a `limit` raised or removed too) changed after the run opened, or was not made in a \
             top-level `let`. `wb check` lists them. To ask another: in the page, edit the text and press Run anyway on \
             the card; headless, run it again",
        );
    }
    if let Some(why) = model_problem(to) {
        return fail(&format!("the model is refused: {why}"));
    }
    let messages = request.get("messages").and_then(Value::as_array).unwrap_or_default();
    let Some(last) = messages.last() else {
        return fail("an ask has no messages: push at least one, the last from `.user`");
    };
    if messages.iter().any(|m| text_of(m, "text").trim().is_empty()) {
        return fail("a message of an ask is empty, or only white space");
    }
    if text_of(last, "from") != "user" {
        return fail("the last message of an ask is from `.user`");
    }
    let all: usize = messages.iter().map(|m| text_of(m, "text").len()).sum();
    (all + text_of(request, "system").len() > MOST_TEXT).then_some(Stop::TooLarge)
}

/// The text of the one JSON value `reply` holds: the whole of it; else from its first `{` or `[` to its last `}` or
/// `]`, unless its one code fence holds a value those are inside; else what that fence holds. A reply that holds none
/// comes back as it is. Always a slice of `reply`, so nothing is read as said that was not.
pub fn json_reply(reply: &str) -> &str {
    let value = |text: &str| parse(text).is_ok();
    let whole = reply.trim();
    if value(whole) {
        return whole;
    }
    let span = reply.find(['{', '[']).zip(reply.rfind(['}', ']']));
    let span = span.filter(|&(from, to)| from < to && value(&reply[from..=to]));
    let fence = fenced(reply).filter(|(_, inner)| value(inner.trim()));
    match (span, fence) {
        // the value is in the fence, not the fence in the value: brackets in a fenced string are no value
        (Some((from, to)), Some((inside, inner))) if inside.contains(&from) && inside.contains(&to) => inner.trim(),
        (Some((from, to)), _) => &reply[from..=to],
        (None, Some((_, inner))) => inner.trim(),
        (None, None) => reply,
    }
}

/// Where the inside of the only code fence of `reply` lies, and what it holds without the word that names its
/// language.
fn fenced(reply: &str) -> Option<(std::ops::Range<usize>, &str)> {
    const FENCE: &str = "```";
    let mut marks = reply.match_indices(FENCE).map(|(at, _)| at);
    let (open, close) = (marks.next()?, marks.next()?);
    if marks.next().is_some() {
        return None;
    }
    let inside = open + FENCE.len()..close;
    let inner = &reply[inside.clone()];
    let inner = match inner.split_once('\n') {
        Some((word, rest)) if word.trim().chars().all(char::is_alphanumeric) => rest,
        _ => inner,
    };
    Some((inside, inner))
}

/// `answer.text` for `reply` to `request`: the JSON value's text where the request wants `.json`.
pub fn reply_text(request: &Value, reply: &str) -> String {
    match text_of(request, "format") {
        "json" => json_reply(reply).to_string(),
        _ => reply.to_string(),
    }
}

/// A page a searching model read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// `host`'s `Answer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// The model was cut short.
    pub truncated: bool,
    /// The tier that answered.
    pub tier: Tier,
    /// The model's name; empty where the place does not say.
    pub model: String,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub sources: Vec<Source>,
}

impl Answer {
    /// An answer of which the place says no more than these.
    pub fn new(text: String, truncated: bool, tier: Tier) -> Answer {
        Answer {
            text,
            truncated,
            tier,
            model: String::new(),
            tokens_in: None,
            tokens_out: None,
            sources: Vec::new(),
        }
    }

    /// As the log writes the record. What a place says past what the record holds is not in it: sources past the
    /// most, and a token count past `int`.
    pub fn to_json(&self) -> Value {
        let count = |n: Option<u32>| {
            let n = n.and_then(|n| i32::try_from(n).ok());
            n.map_or(Value::Null, |n| Value::Number(f64::from(n)))
        };
        let sources = self.sources.iter().take(MOST_SOURCES).map(|s| {
            Value::object([
                ("title", Value::string(s.title.clone())),
                ("url", Value::string(s.url.clone())),
            ])
        });
        Value::object([
            ("text", Value::string(self.text.clone())),
            ("truncated", Value::Bool(self.truncated)),
            ("tier", Value::string(self.tier.word())),
            ("model", Value::string(self.model.clone())),
            ("tokensIn", count(self.tokens_in)),
            ("tokensOut", count(self.tokens_out)),
            ("sources", Value::Array(sources.collect())),
        ])
    }

    /// The record `j`, as `to_json` writes it; a field with a default may be left out.
    pub fn from_json(j: &Value) -> Option<Answer> {
        let text = |v: &Value, key: &str| v.get(key)?.as_str().map(str::to_string);
        let count = |key: &str| j.get(key).and_then(Value::as_f64).map(|n| n as u32);
        let truncated = match j.get("truncated")? {
            Value::Bool(b) => *b,
            _ => return None,
        };
        let sources = match j.get("sources") {
            Some(list) => list.as_array()?,
            None => Default::default(),
        };
        Some(Answer {
            text: text(j, "text")?,
            truncated,
            tier: Tier::parse(j.get("tier")?.as_str()?)?,
            model: match j.get("model") {
                Some(_) => text(j, "model")?,
                None => String::new(),
            },
            tokens_in: count("tokensIn"),
            tokens_out: count("tokensOut"),
            sources: sources
                .iter()
                .map(|s| {
                    Some(Source {
                        title: text(s, "title")?,
                        url: text(s, "url")?,
                    })
                })
                .collect::<Option<_>>()?,
        })
    }
}

/// Whether the destination `v` is a `Model` rather than an `Endpoint`.
pub fn is_model(v: &Value) -> bool {
    v.get("tier").is_some()
}

/// A model a Program may ask: what a person reads before running it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelScope {
    pub tier: Tier,
    pub search: bool,
    pub limit: Limit,
}

impl std::fmt::Display for ModelScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.tier.word())?;
        if self.search {
            f.write_str(" with search")?;
        }
        if !self.limit.is_none() {
            write!(f, ", {}", self.limit)?;
        }
        Ok(())
    }
}

/// The scopes of the models among `destinations`, sorted by their words, each once.
pub fn model_scopes(destinations: &[Value]) -> Vec<ModelScope> {
    let mut out: Vec<ModelScope> = destinations
        .iter()
        .filter_map(|m| {
            let tier = Tier::parse(m.get("tier")?.as_str()?)?;
            let search = matches!(m.get("search"), Some(Value::Bool(true)));
            let limit = Limit::of(m);
            Some(ModelScope { tier, search, limit })
        })
        .collect();
    out.sort_by_key(|s| (s.tier.word(), s.search, s.limit));
    out.dedup();
    out
}
