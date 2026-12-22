//! The turns of an ask as every format sends them (project/2026-12-22-model-providers-slice-design.md, "The two
//! formats"): what says how to answer, and turns that alternate from the user's.

use crate::sample::{JSON_ONLY, LEFT_OUT};
use wb_base::Value;

const USER: &str = "user";
const ASSISTANT: &str = "assistant";

/// Between what is joined.
const BLANK_LINE: &str = "\n\n";

pub(crate) struct Turns {
    pub system: Option<String>,
    /// `(role, text)`, oldest first.
    pub list: Vec<(&'static str, String)>,
}

/// One turn as both formats write it.
pub(crate) fn turn(role: &str, content: &str) -> Value {
    Value::object([("role", Value::string(role)), ("content", Value::string(content))])
}

impl Turns {
    pub(crate) fn of(ask: &Value) -> Turns {
        let str_of = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        let system = Some(str_of(ask, "system")).filter(|s| !s.trim().is_empty());
        let json = (str_of(ask, "format") == "json").then(|| JSON_ONLY.to_string());
        let system: Vec<String> = system.into_iter().chain(json).collect();
        let mut list: Vec<(&'static str, String)> = Vec::new();
        for m in ask.get("messages").and_then(Value::as_array).unwrap_or_default() {
            let role = if str_of(m, "from") == ASSISTANT {
                ASSISTANT
            } else {
                USER
            };
            match list.last_mut() {
                Some((last, text)) if *last == role => {
                    text.push_str(BLANK_LINE);
                    text.push_str(&str_of(m, "text"));
                }
                _ => list.push((role, str_of(m, "text"))),
            }
        }
        if list.first().is_some_and(|(role, _)| *role == ASSISTANT) {
            list.insert(0, (USER, LEFT_OUT.to_string()));
        }
        Turns {
            system: (!system.is_empty()).then(|| system.join(BLANK_LINE)),
            list,
        }
    }
}
