//! 2026-07-28: each request says its version and the client's capabilities, and over HTTP says them in headers too.

use wb_base::{Value, base64};

pub(crate) const VERSION: &str = "2026-07-28";

/// `clientInfo`, and `serverInfo`'s counterpart of the handshake.
pub(crate) fn client_info() -> Value {
    Value::object([
        ("name", Value::string("wb")),
        ("version", Value::string(env!("CARGO_PKG_VERSION"))),
    ])
}

/// `params` with the `_meta` every request carries. The client declares no capability.
pub(crate) fn params<const N: usize>(params: [(&str, Value); N]) -> Value {
    let meta = Value::object([
        ("io.modelcontextprotocol/protocolVersion", Value::string(VERSION)),
        ("io.modelcontextprotocol/clientInfo", client_info()),
        ("io.modelcontextprotocol/clientCapabilities", Value::object::<&str>([])),
    ]);
    Value::object(params.into_iter().chain([("_meta", meta)]))
}

/// Whether an error's code is one only a modern server gives.
pub(crate) fn is_error_code(code: i64) -> bool {
    matches!(code, -32022..=-32020)
}

/// Whether a list of versions, as `supportedVersions` or an error's `supported`, has ours.
pub(crate) fn supports(versions: Option<&Value>) -> bool {
    let versions = versions.and_then(Value::as_array).unwrap_or_default();
    versions.iter().any(|v| v.as_str() == Some(VERSION))
}

/// `value` as a header may carry it: itself, or `=?base64?…?=` where a header would lose or misread it.
pub(crate) fn encoded(value: &str) -> String {
    let blank = [' ', '\t'];
    let plain = value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
        && !value.starts_with(blank)
        && !value.ends_with(blank)
        && !(value.starts_with("=?base64?") && value.ends_with("?="));
    match plain {
        true => value.to_string(),
        false => format!("=?base64?{}?=", base64::encode(value.as_bytes())),
    }
}

/// The headers of the spec for a request of `method`, on the tool `name` for a call.
pub(crate) fn headers(method: &str, name: Option<&str>) -> Vec<(String, String)> {
    let mut out = vec![
        ("MCP-Protocol-Version".to_string(), VERSION.to_string()),
        ("Mcp-Method".to_string(), method.to_string()),
    ];
    if let Some(name) = name {
        out.push(("Mcp-Name".to_string(), encoded(name)));
    }
    out
}
