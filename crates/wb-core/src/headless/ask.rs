//! The headless host's asks (bench/HOST.md `[host.headless]`, `[host.responses]`): no model is asked, so each is
//! answered by what `respond` or the response file gives (`fetch.rs`, which answers both), and this says one in Bench
//! text.

use wb_base::{Value, canonical};
use wb_host::ask::{Answer, AnsweredBy, Fallback, Tier, preferred, reply_text};
use wb_run::{Asked, Outcome};

fn quoted(text: &str) -> String {
    canonical(&Value::string(text))
}

/// What `respond` or a row says a model answered, before the request is read.
#[derive(Clone, Debug)]
pub(crate) struct Canned {
    pub(crate) text: String,
    pub(crate) truncated: bool,
    /// `by=`, and `model=`: left out, the request says who answers.
    pub(crate) by: Option<AnsweredBy>,
    pub(crate) model: Option<String>,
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
    let prefer = preferred(to).map_or(String::new(), |name| format!(", prefer: {}", quoted(name)));
    let fallback = match Fallback::of(to) {
        Fallback::Tier => "",
        Fallback::Refuse => ", fallback: .refuse",
    };
    format!(
        "Ask(to: Model(tier: .{}{}{prefer}{fallback}){}, messages: [{}], format: .{}, tag: {})",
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
    let by = match answer.by {
        AnsweredBy::Tier => "",
        AnsweredBy::Preferred => ", by: .preferred",
    };
    format!(
        "Answer(text: {}, truncated: {}, tier: .{}{by})",
        quoted(&answer.text),
        answer.truncated,
        answer.tier.word()
    )
}

/// The outcome of the canned `reply` to `asked`: the tier asked for answered, and `.json` is read out of the reply.
/// Where it does not say who answered, a model that prefers one is answered by that one.
pub(super) fn answered(asked: &Asked, reply: &Canned) -> Outcome {
    let to = asked.request.get("to").unwrap_or(&Value::Null);
    let tier = to.get("tier").and_then(Value::as_str).and_then(Tier::parse);
    let prefer = preferred(to);
    let by = reply.by.unwrap_or(match prefer {
        Some(_) => AnsweredBy::Preferred,
        None => AnsweredBy::Tier,
    });
    let text = reply_text(&asked.request, &reply.text);
    let mut answer = Answer::new(text, reply.truncated, tier.unwrap_or(Tier::Balanced));
    let named = prefer.filter(|_| by == AnsweredBy::Preferred);
    answer.model = reply
        .model
        .clone()
        .unwrap_or_else(|| named.unwrap_or_default().to_owned());
    answer.by = by;
    Outcome::Answered(answer)
}

/// What `respond outcome=done` queues on an ask's port.
pub(super) fn queued(
    text: Option<&str>,
    truncated: Option<&str>,
    by: Option<&str>,
    model: Option<&str>,
) -> Result<Canned, (&'static str, &'static str)> {
    let Some(text) = text else {
        return Err(("an `Ask`'s `done` needs `text=`", "write text=\"<answer>\""));
    };
    let truncated = match truncated {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(("`truncated=` is `true` or `false`", "write truncated=true")),
    };
    let by = match by.map(AnsweredBy::parse) {
        Some(None) => return Err(("`by=` is `tier` or `preferred`", "write by=tier")),
        by => by.flatten(),
    };
    Ok(Canned {
        text: text.to_string(),
        truncated,
        by,
        model: model.map(str::to_string),
    })
}
