//! MCP as a client of it speaks it, both kinds: 2026-07-28 ("modern") and the revisions with a handshake ("legacy").
//! Pure: what came in is given and what goes out is said, and no I/O, thread or clock is here. A local server's lines
//! are carried by `wb-live`, a remote one's messages by a [`crate::live::Transport`]. What a server says is outside
//! data, repeated only as a tool's own error.

mod echo;
mod events;
mod http;
mod legacy;
mod lines;
mod listing;
mod modern;
mod outcome;
mod outside;
mod params;
mod probe;
mod result;
mod row;
mod rpc;
mod server;

pub use crate::caller::ToolServer as Server;
pub use echo::Echoes;
pub use http::{Remote, RemoteRow};
pub use lines::{Call, Came, Opened, Opening, Step, Talk};
pub use listing::{MOST_LIST_BYTES, MOST_PAGES};
pub(crate) use outside::parse_outside;
pub use result::{Hint, MOST_TEXT_BYTES, MOST_WHY, ToolSaid, hint, result, tool_failed};
pub(crate) use row::servers_of;
pub use row::{ServerRow, Servers};
pub use server::{Limits, OpenError};

/// The most bytes of one line, or of one reply, that are taken.
pub const MOST_REPLY: usize = 4 * 1024 * 1024;
