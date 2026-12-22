//! Chat Completions.

use super::turns::{Turns, turn};
use super::{Format, Said, count};
use wb_base::Value;

const THINK: &str = "<think>";
const THOUGHT: &str = "</think>";

pub(crate) struct Chat;

/// What follows the first line that is `</think>` alone, where nothing before it opens one: its `<think>` was in the
/// prompt. A tag within a line, or one the text opened itself, is the answer's own.
fn past_lone_close(text: &str) -> Option<&str> {
    let mut end = 0;
    for line in text.split_inclusive('\n') {
        let start = end;
        end += line.len();
        if line.trim() == THOUGHT {
            return (!text[..start].contains(THINK)).then(|| text[end..].trim_start());
        }
    }
    None
}

/// `text` without the reasoning some servers lead it with. Reasoning that was cut short leaves nothing.
fn past_thinking(text: &str) -> &str {
    let mut rest = past_lone_close(text).unwrap_or(text);
    while let Some(inside) = rest.trim_start().strip_prefix(THINK) {
        match inside.split_once(THOUGHT) {
            Some((_, after)) => rest = after.trim_start(),
            None => return "",
        }
    }
    rest
}

/// The content as text: a string, the `text` parts of a list, or nothing.
fn content(message: &Value) -> Option<String> {
    match message.get("content") {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Array(parts)) => Some(
            parts
                .iter()
                .filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|p| p.get("text")?.as_str())
                .collect(),
        ),
        Some(_) => None,
    }
}

fn is_error(v: &Value) -> bool {
    !matches!(v.get("error"), None | Some(Value::Null))
}

impl Format for Chat {
    fn path(&self) -> &'static str {
        "/chat/completions"
    }

    fn headers(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    fn body(&self, model: &str, turns: Turns) -> Value {
        let system = turns.system.iter().map(|s| turn("system", s));
        let messages = system.chain(turns.list.iter().map(|(role, text)| turn(role, text)));
        Value::object([
            ("model", Value::string(model)),
            ("messages", Value::Array(messages.collect())),
        ])
    }

    fn read(&self, reply: &Value) -> Option<Said> {
        if is_error(reply) {
            return Some(Said::Error(reply.clone()));
        }
        let choice = reply.get("choices")?.as_array()?.first()?;
        let finish = choice.get("finish_reason").and_then(Value::as_str);
        if is_error(choice) || finish == Some("error") {
            return Some(Said::Error(choice.clone()));
        }
        let message = choice.get("message").filter(|m| matches!(m, Value::Object(_)))?;
        let refused = match message.get("refusal") {
            None | Some(Value::Null) => false,
            Some(why) => why.as_str() != Some(""),
        };
        if refused || finish == Some("content_filter") {
            return Some(Said::Declined);
        }
        let content = content(message)?;
        let text = past_thinking(&content).to_string();
        // no tool was offered, so a call with no text holds no answer
        if text.is_empty() && finish == Some("tool_calls") {
            return None;
        }
        let usage = |key: &str| count(reply.get("usage").and_then(|u| u.get(key)));
        Some(Said::Text {
            text,
            truncated: matches!(finish, Some("length" | "model_length")),
            tokens_in: usage("prompt_tokens"),
            tokens_out: usage("completion_tokens"),
        })
    }
}
