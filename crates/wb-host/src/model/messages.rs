//! Anthropic's Messages.

use super::thinking::leading_blocks;
use super::turns::{Turns, turn};
use super::{Format, Said, count};
use wb_base::Value;

/// The output a request asks for at most, the model's thinking included: the format requires a number.
const MOST_OUTPUT: u32 = 16_000;

pub(crate) struct Messages;

/// The input's tokens: what was read now, and what was written to and read from the cache.
fn tokens_in(usage: &Value) -> Option<u32> {
    let cached = |key: &str| match usage.get(key) {
        None | Some(Value::Null) => Some(0),
        given => count(given),
    };
    count(usage.get("input_tokens"))?
        .checked_add(cached("cache_creation_input_tokens")?)?
        .checked_add(cached("cache_read_input_tokens")?)
}

impl Format for Messages {
    fn path(&self) -> &'static str {
        "/messages"
    }

    fn headers(&self) -> &'static [(&'static str, &'static str)] {
        &[("anthropic-version", "2026-10-21")]
    }

    fn body(&self, model: &str, turns: Turns) -> Value {
        let messages = turns.list.iter().map(|(role, text)| turn(role, text));
        let mut body = vec![
            ("model", Value::string(model)),
            ("max_tokens", Value::Number(f64::from(MOST_OUTPUT))),
            ("messages", Value::Array(messages.collect())),
        ];
        if let Some(system) = turns.system {
            body.push(("system", Value::string(system)));
        }
        Value::object(body)
    }

    fn read(&self, reply: &Value) -> Option<Said> {
        let error = reply.get("type").and_then(Value::as_str) == Some("error")
            || !matches!(reply.get("error"), None | Some(Value::Null));
        if error {
            return Some(Said::Error(reply.clone()));
        }
        let blocks = reply.get("content")?.as_array()?;
        let stop = reply.get("stop_reason").and_then(Value::as_str);
        if stop == Some("refusal") {
            return Some(Said::Declined);
        }
        let kind = |b: &Value| b.get("type").and_then(Value::as_str).unwrap_or_default().to_string();
        let text: String = blocks
            .iter()
            .filter(|b| kind(b) == "text")
            .filter_map(|b| b.get("text")?.as_str())
            .collect();
        // a server of another maker may speak this format and leave its model's tags in the text
        let came_apart = blocks.iter().any(|b| kind(b).ends_with("thinking"));
        let truncated = matches!(stop, Some("max_tokens" | "model_context_window_exceeded"));
        let text = leading_blocks(&text, came_apart, truncated).to_string();
        let usage = reply.get("usage").unwrap_or(&Value::Null);
        Some(Said::Text {
            text,
            truncated,
            tokens_in: tokens_in(usage),
            tokens_out: count(usage.get("output_tokens")),
        })
    }
}
