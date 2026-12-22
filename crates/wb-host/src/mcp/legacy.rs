//! The revisions with a handshake: `initialize`, then `notifications/initialized`.

use super::modern::client_info;
use wb_base::Value;

/// What the client asks for, and what it takes: a server may answer with an older one.
const ACCEPTED: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

pub(crate) const INITIALIZED: &str = "notifications/initialized";

pub(crate) fn initialize_params() -> Value {
    Value::object([
        ("protocolVersion", Value::string(ACCEPTED[0])),
        ("capabilities", Value::object::<&str>([])),
        ("clientInfo", client_info()),
    ])
}

/// The version of an `initialize` result, where the client speaks it.
pub(crate) fn version_of(result: &Value) -> Option<&'static str> {
    let said = result.get("protocolVersion").and_then(Value::as_str)?;
    ACCEPTED.into_iter().find(|v| *v == said)
}
