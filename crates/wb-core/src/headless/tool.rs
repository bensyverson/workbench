//! The headless host's tool calls (bench/HOST.md `[host.headless]`, `[host.responses]`): no tool is called, so each is
//! answered by what `respond` or the response file gives (`fetch.rs`, which answers it), and this says one in Bench
//! text.

use wb_base::{Value, canonical};
use wb_host::tool::{ToolEffect, ToolResult};

fn quoted(text: &str) -> String {
    canonical(&Value::string(text))
}

/// An `Invoke` as Bench text.
pub(super) fn invoke_text(request: &Value) -> String {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let to = request.get("to").unwrap_or(&Value::Null);
    let reads = ToolEffect::of(to) == ToolEffect::Reads;
    format!(
        "Invoke(to: Tool(server: {}, name: {}{}), input: {}, tag: {})",
        quoted(&text(to, "server")),
        quoted(&text(to, "name")),
        if reads { ", effect: .reads" } else { "" },
        quoted(&text(request, "input")),
        quoted(&text(request, "tag")),
    )
}

/// A `ToolResult` as Bench text.
pub(super) fn result_text(result: &ToolResult) -> String {
    let texts: Vec<String> = result.texts.iter().map(|t| quoted(t)).collect();
    format!("ToolResult(texts: [{}], left: {})", texts.join(", "), result.left)
}
