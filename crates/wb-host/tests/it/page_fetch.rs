//! What a page is given to send for a `Fetch` and what its answer comes to
//! (project/2026-12-22-page-fetch-slice-design.md, "The request" and "Outcomes"). Pure: no page.

use wb_base::{Value, parse};
use wb_host::page_fetch::{Came, call, came};
use wb_host::{Capability, Offers, Place};

fn fetch(method: &str, auth: &str, headers: &str) -> Value {
    parse(&format!(
        r#"{{"to": {{"origin": "https://a.example", "auth": {auth}}}, "method": "{method}", "path": "/a b",
            "query": [{{"name": "q", "value": "1&2"}}], "headers": {headers}, "want": [], "tag": "t"}}"#
    ))
    .expect("JSON")
}

const NONE: &str = r#""none""#;
const BEARER: &str = r#"{"bearer": {"key": {"name": "a_key"}}}"#;
const HEADER: &str = r#"{"header": {"name": "X-Key", "key": {"name": "a_key"}}}"#;

fn written(value: &Value, body: &[u8]) -> Value {
    parse(&call(value, "app.bench", body, 77).expect("a call")).expect("JSON")
}

fn say(v: &Value) -> String {
    wb_base::canonical(v)
}

#[test]
fn a_call_holds_the_method_the_encoded_url_the_programs_headers_and_the_body_in_base64() {
    let headers = r#"[{"name": "Accept", "value": "text/plain"}]"#;
    let got = written(&fetch("post", NONE, headers), b"hi\xff");
    let want = parse(
        r#"{"method": "POST", "url": "https://a.example/a%20b?q=1%262", "headers": [["Accept", "text/plain"]],
            "body": "aGn/", "most": 77, "ms": 120000}"#,
    )
    .expect("JSON");
    assert_eq!(say(&got), say(&want));
}

#[test]
fn an_auth_is_named_by_its_header_what_goes_before_the_value_the_file_the_origin_and_the_secret() {
    for (auth, header, before) in [(BEARER, "Authorization", "Bearer "), (HEADER, "X-Key", "")] {
        let got = written(&fetch("get", auth, "[]"), b"");
        let want = parse(&format!(
            r#"{{"header": "{header}", "before": "{before}", "file": "app.bench", "origin": "https://a.example",
                "secret": "a_key"}}"#
        ))
        .expect("JSON");
        assert_eq!(say(got.get("auth").expect("auth")), say(&want));
        // the value is the page's: the call carries no header for it, and none of `wb`'s own
        assert_eq!(say(got.get("headers").expect("headers")), "[]");
    }
    assert!(written(&fetch("get", NONE, "[]"), b"").get("auth").is_none());
}

#[test]
fn a_call_has_no_user_agent_and_no_encoding_of_its_own() {
    let text = call(&fetch("get", BEARER, "[]"), "f", b"", 1)
        .expect("a call")
        .to_ascii_lowercase();
    assert!(
        !text.contains("user-agent") && !text.contains("accept-encoding"),
        "{text}"
    );
}

#[test]
fn a_method_that_is_none_writes_no_call() {
    assert_eq!(call(&fetch("trace", NONE, "[]"), "f", b"", 1), None);
}

fn failed(method: &str, reply: &str) -> String {
    match came(&fetch(method, NONE, "[]"), reply, 0, 10) {
        Came::Failed(why) => why,
        other => panic!("{reply}: {other:?}"),
    }
}

#[test]
fn a_response_of_any_status_is_done_with_its_headers() {
    for status in [200, 204, 300, 401, 500] {
        let reply = format!(r#"{{"status": {status}, "headers": [["content-type", "text/plain"]]}}"#);
        assert_eq!(
            came(&fetch("get", NONE, "[]"), &reply, 2, 10),
            Came::Done {
                status,
                headers: vec![("content-type".into(), "text/plain".into())]
            }
        );
    }
}

#[test]
fn what_the_browser_would_not_send_is_named_and_nothing_was_sent() {
    let reply = r#"{"why": "unsent", "header": "Date"}"#;
    let Came::Unsent(why) = came(&fetch("post", NONE, "[]"), reply, 0, 10) else {
        panic!("not unsent")
    };
    assert!(why.contains("`Date`") && why.contains("nothing was sent"), "{why}");
    let reply = r#"{"why": "unsent", "url": true}"#;
    let Came::Unsent(why) = came(&fetch("get", NONE, "[]"), reply, 0, 10) else {
        panic!("not unsent")
    };
    assert!(why.contains("https://a.example/a%20b?q=1%262"), "{why}");
    assert!(why.contains("nothing was sent"), "{why}");
}

/// A header's name is the Program's: what a person would not see in it is written out.
#[test]
fn a_header_the_browser_dropped_is_named_so_that_it_is_seen() {
    let reply = "{\"why\": \"unsent\", \"header\": \"a\\u202eb\\nc\"}";
    let Came::Unsent(why) = came(&fetch("get", NONE, "[]"), reply, 0, 10) else {
        panic!("not unsent")
    };
    assert!(!why.contains('\u{202e}') && !why.contains('\n'), "{why:?}");
}

#[test]
fn no_readable_reply_says_both_causes_and_a_write_may_have_been_done() {
    let read = failed("get", r#"{"why": "unread"}"#);
    assert_eq!(read, "the server could not be reached, or does not let a page call it");
    let write = failed("post", r#"{"why": "unread"}"#);
    assert_eq!(write, format!("{read}; it may have been done"));
}

#[test]
fn a_redirect_is_failed_and_a_write_was_sent() {
    let read = failed("head", r#"{"why": "redirect"}"#);
    assert!(read.contains("redirect") && !read.contains("sent"), "{read}");
    assert_eq!(failed("put", r#"{"why": "redirect"}"#), format!("{read}; it was sent"));
}

#[test]
fn a_time_limit_and_a_stopped_body_are_failed_and_a_write_may_have_been_done() {
    for why in ["time", "broken"] {
        let reply = format!(r#"{{"why": "{why}"}}"#);
        let read = failed("get", &reply);
        assert!(!read.contains("may have"), "{read}");
        assert_eq!(failed("delete", &reply), format!("{read}; it may have been done"));
    }
}

#[test]
fn a_body_past_the_most_refuses_a_read_and_fails_a_write() {
    let reply = r#"{"why": "tooLarge"}"#;
    assert_eq!(came(&fetch("get", NONE, "[]"), reply, 0, 10), Came::TooLarge);
    assert!(failed("patch", reply).ends_with("; it may have been done"));
    // a page that answered with more than it was let take is read as the same
    let reply = r#"{"status": 200, "headers": []}"#;
    assert_eq!(came(&fetch("get", NONE, "[]"), reply, 11, 10), Came::TooLarge);
    assert!(matches!(
        came(&fetch("get", NONE, "[]"), reply, 10, 10),
        Came::Done { .. }
    ));
    assert!(matches!(
        came(&fetch("post", NONE, "[]"), reply, 11, 10),
        Came::Failed(_)
    ));
}

#[test]
fn a_response_that_held_a_key_is_failed_as_live_fails_it() {
    let read = failed("get", r#"{"why": "echo"}"#);
    assert_eq!(read, "the response held the secret");
    assert_eq!(failed("post", r#"{"why": "echo"}"#), format!("{read}; it was sent"));
}

#[test]
fn a_key_gone_before_the_sending_is_no_key_and_nothing_left() {
    assert_eq!(
        came(&fetch("post", BEARER, "[]"), r#"{"why": "noKey"}"#, 0, 10),
        Came::NoKey
    );
}

#[test]
fn a_request_the_editor_core_did_not_take_was_not_sent() {
    let Came::Unrecorded(why) = came(&fetch("post", NONE, "[]"), r#"{"why": "not_remembered"}"#, 0, 10) else {
        panic!("not unsent")
    };
    assert!(why.contains("nothing was sent"), "{why}");
}

#[test]
fn an_answer_the_core_cannot_read_is_failed_and_a_write_may_have_been_done() {
    for reply in [
        "",
        "{",
        "[]",
        r#"{"why": "nonsense"}"#,
        r#"{"why": "unsent"}"#,
        r#"{"status": 0, "headers": []}"#,
        r#"{"status": 70000, "headers": []}"#,
        r#"{"status": 200}"#,
        r#"{"status": 200.5, "headers": []}"#,
    ] {
        let read = failed("get", reply);
        assert!(read.contains("could not be read"), "{reply}: {read}");
        assert_eq!(
            failed("post", reply),
            format!("{read}; it may have been done"),
            "{reply}"
        );
    }
}

#[test]
fn a_fetch_is_offered_on_a_plain_page_and_headless_and_not_in_an_artifact() {
    assert!(Offers::new(Place::Page).offers(Capability::NetCall));
    assert!(Offers::new(Place::Headless).offers(Capability::NetCall));
    assert!(!Offers::new(Place::Artifact).offers(Capability::NetCall));
}
