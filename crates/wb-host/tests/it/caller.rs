//! HOST.md `[host.invoke]`: who calls tools in a place, and what the seam gives the core.

use wb_base::{Value, parse};
use wb_host::caller::{Listing, Reply, Stopped, ToolCaller, tool_caller};
use wb_host::tool::{ToolEffect, ToolScope};
use wb_host::{Capability, Limit, Offers, Place, json_escaped};

fn invoke(server: &str, input: &str) -> Value {
    let to = Value::object([
        ("server", Value::string(server)),
        ("name", Value::string("file-it")),
        ("effect", Value::string("writes")),
    ]);
    Value::object([("to", to), ("input", Value::string(input)), ("tag", Value::string(""))])
}

fn artifact() -> &'static dyn ToolCaller {
    tool_caller(Place::Artifact).expect("an artifact calls tools")
}

#[test]
fn only_the_artifact_has_a_caller() {
    assert!(tool_caller(Place::Artifact).is_some());
    assert!(tool_caller(Place::Page).is_none());
    assert!(tool_caller(Place::Headless).is_none());
    assert!(Offers::new(Place::Artifact).offers(Capability::Tool));
    assert!(!Offers::new(Place::Page).offers(Capability::Tool));
    assert!(Offers::new(Place::Headless).offers(Capability::Tool));
}

#[test]
fn the_call_is_the_input_the_dialog_is_given_or_nothing() {
    let call = artifact()
        .call(&invoke("Desk", "{ \"b\": 1.0, \"a\": 2 }"))
        .expect("a call");
    let call = parse(&call).expect("JSON");
    assert_eq!(call.get("input").and_then(Value::as_str), Some(r#"{"a":2,"b":1}"#));
    for bad in [
        r#"{"a": 1, "a": 2}"#,
        r#"{"id": 12345678901234567890}"#,
        "[]",
        r#"{"a": NaN}"#,
    ] {
        assert_eq!(artifact().call(&invoke("Desk", bad)), None, "{bad}");
    }
}

#[test]
fn claudes_own_and_the_page_store_are_not_offered() {
    let own = r#"{"result": {"servers": [{"server": "Desk", "kind": "artifact", "tools": []}]}}"#;
    assert_eq!(artifact().listing(&invoke("Desk", "{}"), own), Listing::NotOffered);
    assert_eq!(
        artifact().refused(&invoke("artifacts_data", "{}")),
        Some(Stopped::NotOffered)
    );
    assert_eq!(artifact().refused(&invoke("Desk", "{}")), None);
}

#[test]
fn a_call_that_was_never_made_is_not_said_to_have_been_done() {
    for effect in [ToolEffect::Reads, ToolEffect::Writes] {
        let reply = r#"{"error": {"code": "not_remembered"}}"#;
        let Reply::Failed(why) = artifact().read(&invoke("Desk", "{}"), effect, reply) else {
            panic!("failed");
        };
        assert!(
            why.starts_with("not performed") && !why.contains("may have been done"),
            "{why}"
        );
    }
}

#[test]
fn a_server_name_is_printed_with_what_cannot_be_seen_written_out() {
    let scope = ToolScope {
        server: "Ma\u{202e}il\u{200b}".to_owned(),
        name: "send".to_owned(),
        effect: ToolEffect::Writes,
        limit: Limit::default(),
    };
    assert_eq!(
        scope.to_string(),
        "Ma\u{27e8}U+202E\u{27e9}il\u{27e8}U+200B\u{27e9}/send that writes"
    );
    // the name itself is kept as it is
    assert_eq!(scope.server, "Ma\u{202e}il\u{200b}");
}

#[test]
fn a_declaration_writes_the_same_string_with_what_cannot_be_seen_escaped() {
    let raw = "{\"server\": \"Ma\u{202e}il \u{1f468}\u{200d}\u{1f469} \u{e0041}\"}";
    let shown = json_escaped(raw);
    assert_eq!(
        shown,
        "{\"server\": \"Ma\\u202eil \u{1f468}\\u200d\u{1f469} \\udb40\\udc41\"}"
    );
    assert_eq!(parse(&shown), parse(raw));
}
