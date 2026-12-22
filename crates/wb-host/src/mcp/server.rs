//! What the run is given of a server, whatever carries the messages.

use super::listing::Tools;
use super::outcome::nothing_sent;
use crate::Stopped;
use crate::ask::Stop;
use crate::caller::{Listing, Reply};
use crate::tool::{ToolEffect, input};
use std::time::Duration;
use wb_base::Value;

/// One server, local or remote, started or reached and its tools listed.
pub trait Server {
    /// What the listing says of `tool`; `None` where the server does not list it.
    fn listing(&self, tool: &str) -> Option<Listing>;

    /// The names it lists that a `Tool` may hold, sorted.
    fn names(&self) -> Vec<&str>;

    /// Calls the tool of `request`, a judged `Invoke` as the log writes it, once, with the arguments
    /// [`crate::tool::input`] reads. `effect` is what the call was judged: for `Writes`, what is not known is said to
    /// have maybe been done.
    fn call(&mut self, request: &Value, effect: ToolEffect) -> Reply;
}

/// The tool and arguments of `request`, where it may go to the server `server`; `Err` with its outcome where not.
pub(crate) fn asked<'r>(request: &'r Value, server: &str, tools: &Tools) -> Result<(&'r str, Value), Reply> {
    let to = request.get("to");
    let text = |key: &str| to.and_then(|to| to.get(key)).and_then(Value::as_str).unwrap_or("");
    if text("server") != server {
        return Err(nothing_sent("the call is for another server"));
    }
    let name = text("name");
    if tools.listing(name).is_none() {
        return Err(nothing_sent("the server does not list this tool"));
    }
    let arguments = input(request).map_err(|stop| match stop {
        Stop::TooLarge => Reply::Refused(Stopped::TooLarge),
        Stop::Failed(why) => Reply::Failed(why),
    })?;
    Ok((name, arguments))
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// For an answer to `server/discover`.
    pub probe: Duration,
    /// To start and list.
    pub start: Duration,
    /// For one call.
    pub call: Duration,
    /// For a server to end by itself before it is killed.
    pub end: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            probe: Duration::from_secs(5),
            start: Duration::from_secs(60),
            call: Duration::from_secs(120),
            end: Duration::from_secs(2),
        }
    }
}

/// Why there is no server. The words are the kit's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// What the settings say does not bind: nothing was started.
    Binds(String),
    /// The server did not start, answer or read.
    Server(String),
}
