//! Who calls tools in a place (bench/HOST.md `[host.invoke]`): the one seam between the run and whatever carries a
//! call out. A caller judges what a listing and a reply say and writes the call; it does no I/O and holds nothing. The
//! place's own side carries the texts.

use crate::Place;
use crate::mcp_artifact::McpArtifact;
use crate::tool::{ToolEffect, ToolResult};
use wb_base::Value;

pub use crate::Stopped;

/// What a server's listing says of a call's tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    /// The server says the tool only reads.
    ReadsOnly,
    /// It says the tool does not.
    SaysOtherwise,
    /// Nothing is proven: the server or the tool is not listed, has no hint, or the listing did not come or read.
    Silent,
    /// The call cannot be made here: no tools are called, or the server is one no Program may call.
    NotOffered,
}

/// What came of a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Answered(ToolResult),
    Refused(Stopped),
    Failed(String),
}

/// One way of calling tools. `request` is an `Invoke` as the log writes it, and each `reply` is the text the carrying
/// side handed back.
pub trait ToolCaller: Sync {
    /// Why `request` is refused before anything is asked or shown, whatever a listing would say.
    fn refused(&self, request: &Value) -> Option<Stopped>;

    /// What the listing of `request`'s server says of its tool.
    fn listing(&self, request: &Value, reply: &str) -> Listing;

    /// The call as text; `None` where there is nothing that may be sent.
    fn call(&self, request: &Value) -> Option<String>;

    /// What the call's reply comes to. Where `effect` is `Writes`, what is not known is said to have maybe been done.
    fn read(&self, request: &Value, effect: ToolEffect, reply: &str) -> Reply;
}

/// A server of tools that a live run calls, started or reached and its tools listed. Unlike a [`ToolCaller`] it holds
/// what carries the call, and dropping it ends that.
pub trait ToolServer {
    /// What the listing says of `tool`; `None` where the server does not list it.
    fn listing(&self, tool: &str) -> Option<Listing>;

    /// The names it lists that a `Tool` may hold, sorted.
    fn names(&self) -> Vec<&str>;

    /// Calls the tool of `request`, a judged `Invoke` as the log writes it, once, with the arguments
    /// [`crate::tool::input`] reads. `effect` is what the call was judged: for `Writes`, what is not known is said to
    /// have maybe been done.
    fn call(&mut self, request: &Value, effect: ToolEffect) -> Reply;
}

/// Whether the caller of `place` refuses the tool `name` of `server` whatever a listing says, so that a page there
/// has no call of it to declare.
pub fn refuses(place: Place, server: &str, name: &str) -> bool {
    let to = Value::object([("server", Value::string(server)), ("name", Value::string(name))]);
    let request = Value::object([("to", to)]);
    tool_caller(place).is_some_and(|c| c.refused(&request).is_some())
}

/// The caller of `place`; `None` where nobody calls tools for a run.
pub fn tool_caller(place: Place) -> Option<&'static dyn ToolCaller> {
    match place {
        Place::Artifact => Some(&McpArtifact),
        Place::Page | Place::Headless => None,
    }
}
