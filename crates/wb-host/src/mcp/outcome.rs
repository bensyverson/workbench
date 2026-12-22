//! What came of a call, as the table of project/2026-12-22-mcp-client-slice-design.md says it.

use super::echo::ECHOED;
use super::result::{self, ToolSaid};
use crate::Stopped;
use crate::caller::Reply;
use crate::live::{Failure, LATE};
use crate::tool::ToolEffect;
use wb_base::Value;

const PAST: &str = "the reply passed the most this place takes";
const UNREADABLE: &str = "the server's reply did not read";
const WANTS: &str = "the tool wants input that this place cannot give";
/// The error of a modern server whose tool needs a capability the client does not declare.
const LACKS_CAPABILITY: i64 = -32021;

/// What happened to a call.
pub(crate) enum Came {
    Result(Value),
    /// A JSON-RPC error's code.
    Error(Option<i64>),
    /// An HTTP status with no JSON-RPC error to say more.
    Status(u16),
    Transport(Failure),
    /// A reply that may not be kept, for this reason.
    Held(&'static str),
    /// A reply that holds a secret's value.
    Echoed,
    Unreadable,
}

pub(crate) fn nothing_sent(why: &str) -> Reply {
    Reply::Failed(format!("{why}; nothing was sent"))
}

/// The outcome of a call to the server `server`, judged `effect`.
pub(crate) fn reply(came: Came, effect: ToolEffect, server: &str) -> Reply {
    let writes = effect == ToolEffect::Writes;
    let failed = |why: String, then: &str| Reply::Failed(if writes { format!("{why}; {then}") } else { why });
    let doubtful = |why: &str| failed(why.to_string(), "it may have been done");
    let too_large = || match writes {
        true => doubtful(PAST),
        false => Reply::Refused(Stopped::TooLarge),
    };
    match came {
        Came::Result(value) => match value.get("resultType").map(Value::as_str) {
            None | Some(Some("complete")) => match result::result(&value) {
                Some(ToolSaid::Answered(answer)) => Reply::Answered(answer),
                Some(ToolSaid::Failed(why)) => Reply::Failed(why),
                Some(ToolSaid::TooLarge) => too_large(),
                None => doubtful(UNREADABLE),
            },
            Some(Some("input_required")) => Reply::Failed(WANTS.to_string()),
            Some(_) => doubtful(UNREADABLE),
        },
        Came::Error(Some(LACKS_CAPABILITY)) => doubtful(WANTS),
        Came::Error(Some(code)) => doubtful(&format!("the server answered with the JSON-RPC error {code}")),
        Came::Error(None) => doubtful("the server answered with a JSON-RPC error that has no code"),
        Came::Status(401 | 403) => Reply::Failed(format!(
            "the server `{server}` refused the key, or wants a person to sign in"
        )),
        Came::Status(429) => Reply::Refused(Stopped::Limited),
        Came::Status(status) => doubtful(&format!("the server answered with status {status}")),
        Came::Transport(Failure::NotSent(why)) => nothing_sent(&why),
        Came::Transport(Failure::Unknown(why)) => doubtful(&why),
        Came::Transport(Failure::TimedOut) => doubtful(LATE),
        Came::Transport(Failure::TooLarge) => too_large(),
        Came::Transport(Failure::RequestTooLarge) => Reply::Refused(Stopped::TooLarge),
        Came::Held(why) => failed(why.to_string(), "it was sent"),
        Came::Echoed => failed(ECHOED.to_string(), "it was sent"),
        Came::Unreadable => doubtful(UNREADABLE),
    }
}
