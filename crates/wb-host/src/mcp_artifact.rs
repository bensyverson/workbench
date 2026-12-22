//! The Claude artifact's `mcp` (bench/HOST.md `[host.invoke]`), the sibling of `sample` and the first [`ToolCaller`]:
//! the call the page is given, what its listing says of a tool, and how what it said of a call is read. The page's
//! JavaScript (`web/tools.js`) carries the two; everything claude.ai's own is decided here, and MCP's own is `mcp`.

use crate::caller::{Listing, Reply, Stopped, ToolCaller};
use crate::mcp::{self, Hint, ToolSaid};
use crate::tool::{self, ToolEffect};
use wb_base::{Value, canonical, parse};

/// The page's own store, which asks the person for nothing, so no Program may reach it.
const OWN_STORE: &str = "artifacts_data";

/// The most bytes of an error's code an outcome repeats.
const MOST_CODE: usize = 64;

/// Said of a write whose outcome is not known, which is never said to be refused.
const MAY_HAVE_BEEN_DONE: &str = "; it may have been done";

/// What the outcome says where the view's answer cannot be read.
const UNREADABLE: &str = "the connector's answer did not read";

/// The Claude artifact's `mcp`.
pub(crate) struct McpArtifact;

impl ToolCaller for McpArtifact {
    fn refused(&self, request: &Value) -> Option<Stopped> {
        refused(request)
    }

    fn listing(&self, request: &Value, reply: &str) -> Listing {
        listing(request, reply)
    }

    fn call(&self, request: &Value) -> Option<String> {
        call(request)
    }

    fn read(&self, request: &Value, effect: ToolEffect, reply: &str) -> Reply {
        read(request, effect, reply)
    }
}

/// Why `request` is refused before anything is asked of the view or shown to the person, whatever a listing says.
fn refused(request: &Value) -> Option<Stopped> {
    (name(request, "server") == Some(OWN_STORE)).then_some(Stopped::NotOffered)
}

fn name<'v>(request: &'v Value, key: &str) -> Option<&'v str> {
    request.get("to")?.get(key)?.as_str()
}

/// The `server`, `tool` and `input` (the canonical text of [`tool::input`]) of the call for `request`, as JSON. `None`
/// where there is nothing that may be sent.
fn call(request: &Value) -> Option<String> {
    if refused(request).is_some() {
        return None;
    }
    let server = name(request, "server")?;
    let input = canonical(&tool::input(request).ok()?);
    let tool = name(request, "name")?;
    Some(canonical(&Value::object([
        ("server", Value::string(server)),
        ("tool", Value::string(tool)),
        ("input", Value::string(input)),
    ])))
}

/// The codes by which the view says it will call no tool at all.
fn not_offered(code: &str) -> bool {
    matches!(
        code,
        "not_granted"
            | "capability_disabled"
            | "capability_removed"
            | "held_export"
            | "blocked_by_policy"
            | "self_only"
            | "user_changed"
    )
}

fn error_code(error: &Value) -> &str {
    error.get("code").and_then(Value::as_str).unwrap_or("")
}

/// What the page said of the listing of `request`'s server, for its tool.
fn listing(request: &Value, reply: &str) -> Listing {
    if refused(request).is_some() {
        return Listing::NotOffered;
    }
    let Ok(said) = parse(reply) else {
        return Listing::Silent;
    };
    if said.get("missing").is_some() {
        return Listing::NotOffered;
    }
    if let Some(error) = said.get("error") {
        return if not_offered(error_code(error)) {
            Listing::NotOffered
        } else {
            Listing::Silent
        };
    }
    let (Some(server), Some(tool)) = (name(request, "server"), name(request, "name")) else {
        return Listing::Silent;
    };
    let named = |v: &Value, key: &str, want: &str| v.get(key).and_then(Value::as_str) == Some(want);
    let servers = said.get("result").and_then(|r| r.get("servers"));
    let servers = servers.and_then(Value::as_array).unwrap_or_default();
    let mut hints = Vec::new();
    for entry in servers.iter().filter(|s| named(s, "server", server)) {
        if named(entry, "kind", "artifact") {
            return Listing::NotOffered;
        }
        let tools = entry.get("tools").and_then(Value::as_array).unwrap_or_default();
        hints.extend(tools.iter().filter(|t| named(t, "name", tool)).map(mcp::hint));
    }
    // a read is proven only where nothing listed under that name says less
    if hints.contains(&Hint::SaysOtherwise) {
        Listing::SaysOtherwise
    } else if !hints.is_empty() && hints.iter().all(|h| *h == Hint::ReadsOnly) {
        Listing::ReadsOnly
    } else {
        Listing::Silent
    }
}

/// `why`, saying of a write that it may have been done.
fn unknown_effect(effect: ToolEffect, why: &str) -> Reply {
    Reply::Failed(match effect {
        ToolEffect::Reads => why.to_owned(),
        ToolEffect::Writes => format!("{why}{MAY_HAVE_BEEN_DONE}"),
    })
}

fn too_large(effect: ToolEffect) -> Reply {
    match effect {
        ToolEffect::Reads => Reply::Refused(Stopped::TooLarge),
        ToolEffect::Writes => unknown_effect(effect, "the answer was too large to take"),
    }
}

fn rejected(request: &Value, effect: ToolEffect, error: &Value) -> Reply {
    let server = name(request, "server").unwrap_or("");
    let failed = |why: String| Reply::Failed(why);
    match error_code(error) {
        code if not_offered(code) => Reply::Refused(Stopped::NotOffered),
        "not_in_manifest" | "consent_required" | "approval_required" | "cancelled" => Reply::Refused(Stopped::Declined),
        "rate_limited" => Reply::Refused(Stopped::Limited),
        // the kit's own code: the page did not remember the call, so it never made it
        "not_remembered" => failed("not performed: the page could not record the call".to_owned()),
        "needs_reauth" => failed(format!(
            "the connector \u{201c}{server}\u{201d} needs you to sign in again, in Claude's settings"
        )),
        "server_not_connected" => failed(format!(
            "the connector \u{201c}{server}\u{201d} is not connected: connect it in Claude's settings"
        )),
        "selection_required" => failed(format!(
            "more than one connector could be \u{201c}{server}\u{201d}: choose one in Claude, then try again"
        )),
        "server_not_found" => failed(format!(
            "no connector called \u{201c}{server}\u{201d} was found: add it in Claude's settings"
        )),
        code @ ("bad_request" | "transform_error") => failed(code.to_owned()),
        "tool_error" => failed(mcp::tool_failed(error.get("message").and_then(Value::as_str))),
        "response_too_large" => too_large(effect),
        // the words of every other code, unless it is no code at all
        code if !code.is_empty()
            && code.len() <= MOST_CODE
            && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') =>
        {
            unknown_effect(effect, code)
        }
        _ => unknown_effect(effect, "the call failed, and did not say how"),
    }
}

/// What the page said came of the call for `request`: `{"result": …}` as `mcp` gave it, `{"error": …}` as it was
/// rejected, or `{"missing": …}` where nothing was called.
fn read(request: &Value, effect: ToolEffect, reply: &str) -> Reply {
    let unreadable = || unknown_effect(effect, UNREADABLE);
    let Ok(said) = parse(reply) else {
        return unreadable();
    };
    if said.get("missing").is_some() {
        return Reply::Refused(Stopped::NotOffered);
    }
    if let Some(error) = said.get("error") {
        return rejected(request, effect, error);
    }
    match said.get("result").and_then(mcp::result) {
        Some(ToolSaid::Answered(answer)) => Reply::Answered(answer),
        Some(ToolSaid::Failed(why)) => Reply::Failed(why),
        Some(ToolSaid::TooLarge) => too_large(effect),
        None => unreadable(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::MOST_TEXT_BYTES;
    use crate::tool::ToolResult;

    const EFFECTS: [ToolEffect; 2] = [ToolEffect::Reads, ToolEffect::Writes];

    fn value(json: &str) -> Value {
        parse(json).expect("JSON")
    }

    fn to_server(server: &str, input: &str) -> Value {
        let to = format!(r#"{{"server": "{server}", "name": "file-it", "effect": "writes", "limit": {{}}}}"#);
        Value::object([
            ("to", value(&to)),
            ("input", Value::string(input)),
            ("tag", Value::string("t")),
        ])
    }

    fn invoke(input: &str) -> Value {
        to_server("Desk", input)
    }

    fn read_of(effect: ToolEffect, reply: &str) -> Reply {
        read(&invoke("{}"), effect, reply)
    }

    fn rejected(effect: ToolEffect, code: &str) -> Reply {
        read_of(effect, &format!(r#"{{"error": {{"code": "{code}", "message": "m"}}}}"#))
    }

    fn failed(reply: Reply) -> String {
        match reply {
            Reply::Failed(why) => why,
            other => panic!("not failed: {other:?}"),
        }
    }

    #[test]
    fn the_call_names_the_server_the_tool_and_the_input_written_again() {
        let call = value(&call(&invoke("{ \"b\" : 1.0, \"a\": 2 }")).expect("a call"));
        assert_eq!(call.get("server").and_then(Value::as_str), Some("Desk"));
        assert_eq!(call.get("tool").and_then(Value::as_str), Some("file-it"));
        assert_eq!(call.get("input").and_then(Value::as_str), Some(r#"{"a":2,"b":1}"#));
    }

    #[test]
    fn nothing_is_sent_that_does_not_read() {
        assert_eq!(call(&invoke("[]")), None);
        for bad in [
            r#"{"input": "{}"}"#,
            r#"{"to": {"server": "s", "name": "n"}}"#,
            r#"{"to": 1, "input": "{}"}"#,
        ] {
            assert_eq!(call(&value(bad)), None, "{bad}");
        }
    }

    fn entry(server: &str, kind: &str, tools: &str) -> String {
        format!(r#"{{"server": "{server}", {kind} "authStatus": "x", "tools": {tools}}}"#)
    }

    fn servers(entries: &[String]) -> String {
        format!(r#"{{"result": {{"servers": [{}]}}}}"#, entries.join(","))
    }

    fn listed(reply: &str) -> Listing {
        listing(&invoke("{}"), reply)
    }

    fn of_tools(tools: &str) -> Listing {
        listed(&servers(&[entry("Desk", "", tools)]))
    }

    const YES: &str = r#"{"name": "file-it", "annotations": {"readOnlyHint": true}}"#;
    const NO: &str = r#"{"name": "file-it", "annotations": {"readOnlyHint": false}}"#;
    const UNSAID: &str = r#"{"name": "file-it", "description": ""}"#;

    #[test]
    fn a_listed_tools_hint_is_what_the_listing_says() {
        assert_eq!(of_tools(&format!("[{YES}]")), Listing::ReadsOnly);
        assert_eq!(of_tools(&format!("[{NO}]")), Listing::SaysOtherwise);
        assert_eq!(of_tools(&format!("[{UNSAID}]")), Listing::Silent);
    }

    #[test]
    fn a_tool_or_server_that_is_not_listed_proves_nothing() {
        let other = r#"[{"name": "other", "annotations": {"readOnlyHint": true}}]"#;
        for tools in [other, "[]", "null", "{}", "[1, null]"] {
            assert_eq!(of_tools(tools), Listing::Silent, "{tools}");
        }
        assert_eq!(
            listed(&servers(&[entry("Else", "", &format!("[{YES}]"))])),
            Listing::Silent
        );
        for reply in [
            r#"{"result": {"servers": []}}"#,
            r#"{"result": {}}"#,
            r#"{"result": null}"#,
            r#"{"result": []}"#,
            "{}",
            "",
            "nonsense",
        ] {
            assert_eq!(listed(reply), Listing::Silent, "{reply}");
        }
    }

    #[test]
    fn a_read_is_proven_only_where_every_entry_of_the_tool_says_so() {
        assert_eq!(of_tools(&format!("[{YES}, {YES}]")), Listing::ReadsOnly);
        assert_eq!(of_tools(&format!("[{YES}, {NO}]")), Listing::SaysOtherwise);
        assert_eq!(of_tools(&format!("[{YES}, {UNSAID}]")), Listing::Silent);
        let one = |tool: &str| entry("Desk", "", &format!("[{tool}]"));
        assert_eq!(listed(&servers(&[one(YES), one(NO)])), Listing::SaysOtherwise);
    }

    #[test]
    fn claudes_own_server_is_known_by_its_kind() {
        for tools in ["[]".to_owned(), format!("[{YES}]")] {
            let own = entry("Desk", r#""kind": "artifact","#, &tools);
            assert_eq!(listed(&servers(&[own])), Listing::NotOffered);
        }
        let connector = entry("Desk", r#""kind": "connector","#, "[]");
        assert_eq!(listed(&servers(&[connector])), Listing::Silent);
    }

    #[test]
    fn the_pages_own_store_is_never_called_or_listed_as_anything_else() {
        let request = to_server(OWN_STORE, "{}");
        assert_eq!(refused(&request), Some(Stopped::NotOffered));
        assert_eq!(call(&request), None);
        let proven = servers(&[entry(OWN_STORE, "", &format!("[{YES}]"))]);
        for reply in [
            proven.as_str(),
            r#"{"result": {"servers": []}}"#,
            r#"{"missing": "mcp"}"#,
            r#"{"error": {"code": "server_unavailable"}}"#,
            "",
            "nonsense",
        ] {
            assert_eq!(listing(&request, reply), Listing::NotOffered, "{reply}");
        }
        assert_eq!(refused(&invoke("{}")), None);
        assert!(call(&invoke("{}")).is_some());
    }

    #[test]
    fn a_listing_refused_for_the_view_offers_no_tools_and_any_other_proves_nothing() {
        assert_eq!(listed(r#"{"missing": "mcp"}"#), Listing::NotOffered);
        for code in [
            "not_granted",
            "capability_disabled",
            "capability_removed",
            "held_export",
            "blocked_by_policy",
            "self_only",
            "user_changed",
        ] {
            let reply = format!(r#"{{"error": {{"code": "{code}"}}}}"#);
            assert_eq!(listed(&reply), Listing::NotOffered, "{code}");
        }
        for reply in [
            r#"{"error": {"code": "server_unavailable"}}"#,
            r#"{"error": {"code": "consent_required"}}"#,
            r#"{"error": {}}"#,
            r#"{"error": 4}"#,
        ] {
            assert_eq!(listed(reply), Listing::Silent, "{reply}");
        }
    }

    #[test]
    fn every_listed_code_reads_as_the_table_says_for_a_read_and_a_write() {
        let refusals = [
            (
                Stopped::NotOffered,
                "not_granted capability_disabled capability_removed held_export",
            ),
            (Stopped::NotOffered, "blocked_by_policy self_only user_changed"),
            (
                Stopped::Declined,
                "not_in_manifest consent_required approval_required cancelled",
            ),
            (Stopped::Limited, "rate_limited"),
        ];
        for effect in EFFECTS {
            for (why, codes) in refusals {
                for code in codes.split(' ') {
                    assert_eq!(rejected(effect, code), Reply::Refused(why), "{code} {effect:?}");
                }
            }
            for code in [
                "needs_reauth",
                "server_not_connected",
                "selection_required",
                "server_not_found",
            ] {
                let why = failed(rejected(effect, code));
                assert!(why.contains("Desk") && !why.contains("may have been done"), "{why}");
                assert!(!why.contains(code), "words a person can act on: {why}");
            }
            for code in ["bad_request", "transform_error"] {
                assert_eq!(rejected(effect, code), Reply::Failed(code.to_owned()));
            }
            assert_eq!(failed(rejected(effect, "tool_error")), "the tool failed: m");
        }
    }

    #[test]
    fn a_write_whose_effect_is_not_known_is_failed_and_says_so() {
        for code in ["server_unavailable", "upstream_error", "a_code_of_tomorrow"] {
            assert_eq!(rejected(ToolEffect::Reads, code), Reply::Failed(code.to_owned()));
            let why = failed(rejected(ToolEffect::Writes, code));
            assert!(why.starts_with(code) && why.contains("may have been done"), "{why}");
        }
        assert_eq!(
            rejected(ToolEffect::Reads, "response_too_large"),
            Reply::Refused(Stopped::TooLarge)
        );
        assert!(failed(rejected(ToolEffect::Writes, "response_too_large")).contains("may have been done"));
        for bad in [
            "",
            "nonsense",
            "{}",
            "[]",
            r#"{"error": null}"#,
            r#"{"error": "rate_limited"}"#,
            r#"{"error": {"code": 7}}"#,
            r#"{"error": {"code": "Not A Code"}}"#,
            r#"{"result": null}"#,
            r#"{"result": "ok"}"#,
            r#"{"result": {}}"#,
            r#"{"result": {"content": "text"}}"#,
            r#"{"result": {"payload": "text"}}"#,
        ] {
            assert!(
                !failed(read_of(ToolEffect::Reads, bad)).contains("may have been done"),
                "{bad}"
            );
            assert!(
                failed(read_of(ToolEffect::Writes, bad)).contains("may have been done"),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_result_is_mcps_to_read_and_one_too_large_for_a_write_may_have_been_done() {
        let ok = r#"{"result": {"content": [{"type": "text", "text": "a"}]}}"#;
        let over = format!(
            r#"{{"result": {{"structuredContent": "{}"}}}}"#,
            "x".repeat(MOST_TEXT_BYTES)
        );
        for effect in EFFECTS {
            let answer = ToolResult::new(vec!["a".into()], 0);
            assert_eq!(read_of(effect, ok), Reply::Answered(answer));
            let error = r#"{"result": {"content": [], "isError": true}}"#;
            assert_eq!(failed(read_of(effect, error)), "the tool failed: it did not say why");
        }
        assert_eq!(read_of(ToolEffect::Reads, &over), Reply::Refused(Stopped::TooLarge));
        assert!(failed(read_of(ToolEffect::Writes, &over)).contains("may have been done"));
    }

    #[test]
    fn nothing_called_is_not_offered() {
        for effect in EFFECTS {
            assert_eq!(
                read_of(effect, r#"{"missing": "mcp"}"#),
                Reply::Refused(Stopped::NotOffered)
            );
        }
    }
}
