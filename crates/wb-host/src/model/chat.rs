//! Chat Completions.

use super::thinking::past_thinking;
use super::turns::{Turns, turn};
use super::{Format, Said, count};
use wb_base::Value;

pub(crate) struct Chat;

/// Whether the server gave the model's reasoning apart from its answer.
fn came_apart(message: &Value) -> bool {
    let field = |key: &str| {
        let text = message.get(key).and_then(Value::as_str);
        text.is_some_and(|t| !t.is_empty())
    };
    let parts = message.get("content").and_then(Value::as_array).unwrap_or_default();
    field("reasoning") || field("reasoning_content") || parts.iter().any(|p| is_type(p, "thinking"))
}

fn is_type(part: &Value, name: &str) -> bool {
    part.get("type").and_then(Value::as_str) == Some(name)
}

/// The content as text: a string, the `text` parts of a list, or nothing.
fn content(message: &Value) -> Option<String> {
    match message.get("content") {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Array(parts)) => Some(
            parts
                .iter()
                .filter(|p| is_type(p, "text"))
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
        let refusal = message.get("refusal").and_then(Value::as_str);
        if refusal.is_some_and(|why| !why.is_empty()) || finish == Some("content_filter") {
            return Some(Said::Declined);
        }
        let content = content(message)?;
        let truncated = matches!(finish, Some("length" | "model_length"));
        let text = past_thinking(&content, came_apart(message), truncated).to_string();
        // no tool was offered, so a call with no text holds no answer
        if text.is_empty() && finish == Some("tool_calls") {
            return None;
        }
        let usage = |key: &str| count(reply.get("usage").and_then(|u| u.get(key)));
        Some(Said::Text {
            text,
            truncated,
            tokens_in: usage("prompt_tokens"),
            tokens_out: usage("completion_tokens"),
        })
    }
}
