//! The headless host's asks (bench/HOST.md `[host.headless]`, `[host.responses]`): no model is asked, so each is
//! answered by what `respond` or the response file gives (`fetch.rs`, which answers both), and this says one in Bench
//! text.

use wb_base::{Value, canonical};
use wb_host::ask::{Answer, Tier, reply_text};
use wb_run::{Asked, Outcome};

fn quoted(text: &str) -> String {
    canonical(&Value::string(text))
}

/// An `Ask` as Bench text.
pub(super) fn ask_text(request: &Value) -> String {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let to = request.get("to").unwrap_or(&Value::Null);
    let search = matches!(to.get("search"), Some(Value::Bool(true)));
    let system = text(request, "system");
    let messages = request.get("messages").and_then(Value::as_array).unwrap_or_default();
    let each: Vec<String> = messages
        .iter()
        .map(|m| format!(".{}: {}", text(m, "from"), quoted(&text(m, "text"))))
        .collect();
    format!(
        "Ask(to: Model(tier: .{}{}){}, messages: [{}], format: .{}, tag: {})",
        text(to, "tier"),
        if search { ", search: true" } else { "" },
        if system.is_empty() {
            String::new()
        } else {
            format!(", system: {}", quoted(&system))
        },
        each.join(", "),
        text(request, "format"),
        quoted(&text(request, "tag")),
    )
}

/// An `Answer` as Bench text: what a place says beside these is left out.
pub(super) fn answer_text(answer: &Answer) -> String {
    format!(
        "Answer(text: {}, truncated: {}, tier: .{})",
        quoted(&answer.text),
        answer.truncated,
        answer.tier.word()
    )
}

/// The outcome of the canned `reply` to `asked`: the tier asked for answered, and `.json` is read out of the reply.
pub(super) fn answered(asked: &Asked, reply: &str, truncated: bool) -> Outcome {
    let tier = asked.request.get("to").and_then(|to| to.get("tier"));
    let tier = tier.and_then(Value::as_str).and_then(Tier::parse);
    let text = reply_text(&asked.request, reply);
    Outcome::Answered(Answer::new(text, truncated, tier.unwrap_or(Tier::Balanced)))
}

/// What `respond outcome=done` queues on an ask's port: its tier and format are the request's, read when it is asked.
pub(super) fn queued(text: Option<&str>, truncated: Option<&str>) -> Result<Outcome, (&'static str, &'static str)> {
    let Some(text) = text else {
        return Err(("an `Ask`'s `done` needs `text=`", "write text=\"<answer>\""));
    };
    let truncated = match truncated {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(("`truncated=` is `true` or `false`", "write truncated=true")),
    };
    Ok(Outcome::Answered(Answer::new(
        text.to_string(),
        truncated,
        Tier::Balanced,
    )))
}
