//! HOST.md `[host.endpoint]`, `[host.fetch-request]`, `[host.response-headers]`: what a `Fetch` must be before any
//! place may perform it. Every refusal sits beside the case that must still work.

use wb_base::Value;
use wb_host::{Capability, CapabilitySet, Offers, Place, origin_problem, request_problem, response_headers, writes};

fn json(text: &str) -> Value {
    wb_base::parse(text).expect("json")
}

const PLAIN: &str = r#"{"origin": "https://a.example", "auth": "none"}"#;
const BEARER: &str = r#"{"origin": "https://k.example", "auth": {"bearer": {"key": {"name": "rates_key"}}}}"#;
const HEADER: &str =
    r#"{"origin": "https://h.example", "auth": {"header": {"name": "x-api-key", "key": {"name": "k"}}}}"#;

fn endpoints() -> Vec<Value> {
    vec![json(PLAIN), json(BEARER), json(HEADER)]
}

/// A request to `to` with the fields given over the defaults.
fn request(to: &str, fields: &[(&str, Value)]) -> Value {
    let base = json(&format!(
        r#"{{"to": {to}, "method": "get", "path": "/", "query": [], "headers": [], "body": "", "want": [], "tag": ""}}"#
    ));
    let Value::Object(mut o) = base else { unreachable!() };
    for (k, v) in fields {
        o.insert((*k).to_string(), v.clone());
    }
    Value::Object(o)
}

fn problem(r: &Value) -> Option<String> {
    request_problem(r, &endpoints(), 0)
}

fn path(p: &str) -> Value {
    request(PLAIN, &[("path", Value::string(p))])
}

fn header(to: &str, name: &str, value: &str) -> Value {
    let h = Value::object([("name", Value::string(name)), ("value", Value::string(value))]);
    request(to, &[("headers", Value::Array(vec![h]))])
}

#[test]
fn a_path_built_at_run_time_works() {
    for p in [
        "/",
        "/latest/eur",
        "/a/b.json",
        "/users/@me",
        "/a//b",
        "/a b",
        "/caf\u{e9}",
        "/x%20y",
        "/%2F",
        "/:id;v=1,2&x=+!$'()*",
    ] {
        assert_eq!(problem(&path(p)), None, "{p:?}");
    }
}

#[test]
fn a_path_that_could_name_another_host_or_is_no_path_is_refused() {
    for p in [
        "",
        "a",
        "@evil.example",
        ":8080/",
        ".evil.example/",
        "//evil.example/",
        "\\\\evil.example",
        "/\\evil.example",
        "/a\\b",
        "https://evil.example/",
        "/a?b=1",
        "/a#b",
        "/a\r\nHost: evil.example",
        "/\t/evil.example",
        "/a%zz",
        "/a%2",
        "/%",
    ] {
        assert!(problem(&path(p)).is_some(), "{p:?}");
    }
}

#[test]
fn only_a_constant_endpoint_is_called() {
    assert_eq!(problem(&request(BEARER, &[])), None);
    assert_eq!(problem(&request(HEADER, &[])), None);
    for to in [
        r#"{"origin": "https://evil.example", "auth": "none"}"#,
        r#"{"origin": "https://A.example", "auth": "none"}"#,
        r#"{"origin": "https://a.example:443", "auth": "none"}"#,
        r#"{"origin": "https://a.example:8443", "auth": "none"}"#,
        r#"{"origin": "https://a.example/", "auth": "none"}"#,
        // a constant's secret on another constant's origin
        r#"{"origin": "https://a.example", "auth": {"bearer": {"key": {"name": "rates_key"}}}}"#,
        r#"{"origin": "https://k.example", "auth": {"bearer": {"key": {"name": "k"}}}}"#,
        r#"{"origin": "https://k.example", "auth": "none"}"#,
    ] {
        assert!(problem(&request(to, &[])).is_some(), "{to}");
    }
}

#[test]
fn an_origin_is_a_scheme_and_a_host_written_one_way() {
    for o in [
        "https://a.example",
        "https://a-1.b.example:8443",
        "https://localhost",
        "http://localhost:8080",
        "http://127.0.0.1",
        "http://[::1]:9",
        "https://[::1]",
    ] {
        assert_eq!(origin_problem(o), None, "{o}");
    }
    for o in [
        "",
        "a.example",
        "ftp://a.example",
        "http://a.example",
        "https://",
        "https://A.example",
        "HTTPS://a.example",
        "https://a.example/",
        "https://a.example/v1",
        "https://a.example?x",
        "https://a.example#x",
        "https://user@a.example",
        "https://a.example@evil.example",
        "https://a.example\\@evil.example",
        "https://a%2eexample",
        "https://a.example.",
        "https://.a.example",
        "https://a..example",
        "https://-a.example",
        "https://a.example:443",
        "http://localhost:80",
        "https://a.example:0",
        "https://a.example:08443",
        "https://a.example:70000",
        "https://a.example:",
        "https://a example",
        "https://a.example\n",
        "https://\u{430}.example",
    ] {
        assert!(origin_problem(o).is_some(), "{o:?}");
    }
}

#[test]
fn an_ordinary_header_is_sent_and_one_that_reroutes_or_authenticates_is_refused() {
    assert_eq!(problem(&header(PLAIN, "Accept", "application/json")), None);
    assert_eq!(problem(&header(PLAIN, "x-request-id", "a b=c; d")), None);
    assert_eq!(problem(&header(PLAIN, "x-hostname-hint", "v")), None);
    assert_eq!(problem(&header(PLAIN, "x-original-title", "v")), None);
    assert_eq!(problem(&header(HEADER, "accept", "*/*")), None);
    for name in [
        "Host",
        "authorization",
        "Cookie",
        "Proxy-Authorization",
        "content-length",
        "Transfer-Encoding",
        "connection",
        "Upgrade",
        "origin",
        "referer",
        "sec-fetch-site",
        "X-HTTP-Method-Override",
        "X-Rewrite-URL",
        "x-rewrite-uri",
        "X-ORIGINAL-HOST",
        "x-original-uri",
        "X-Override-URL",
        "x-host",
        "X-HTTP-Host-Override",
        "x-backend-host",
        "X_Original_URL",
        "Accept-Encoding",
        "accept_encoding",
        " Host ",
        "X-Rewrite-URL ",
        "a b",
        "a:b",
        "",
        "a\r\nhost",
    ] {
        assert!(problem(&header(PLAIN, name, "v")).is_some(), "{name:?}");
    }
    for value in ["a\r\nHost: evil.example", "a\nb", "a\rb", "a\0b"] {
        assert!(problem(&header(PLAIN, "accept", value)).is_some(), "{value:?}");
    }
    // the header the endpoint's own auth fills is the host's
    assert!(problem(&header(HEADER, "X-Api-Key", "v")).is_some());
}

#[test]
fn a_range_of_a_response_is_not_asked_of_an_endpoint_with_an_auth() {
    for name in ["Range", "If-Range", "range", "if_range", " Range "] {
        for to in [BEARER, HEADER] {
            assert!(problem(&header(to, name, "bytes=0-9")).is_some(), "{name:?} {to}");
        }
        if !name.starts_with(' ') {
            assert_eq!(problem(&header(PLAIN, name, "bytes=0-9")), None, "{name:?}");
        }
    }
    // what only looks like one is sent
    assert_eq!(problem(&header(BEARER, "x-range", "1")), None);
    assert_eq!(problem(&header(BEARER, "accept-ranges", "1")), None);
}

#[test]
fn a_bad_endpoint_constant_is_refused_without_echoing_a_name_that_may_be_a_secret() {
    let bad = r#"{"origin": "https://a.example", "auth": {"bearer": {"key": {"name": "sk live/123"}}}}"#;
    let why = request_problem(&request(bad, &[]), &[json(bad)], 0).expect("refused");
    assert!(!why.contains("sk live"), "{why}");
    let bad = r#"{"origin": "https://a.example", "auth": {"header": {"name": "host", "key": {"name": "k"}}}}"#;
    assert!(request_problem(&request(bad, &[]), &[json(bad)], 0).is_some());
    let fine =
        r#"{"origin": "https://a.example", "auth": {"header": {"name": "Authorization", "key": {"name": "a-K_9"}}}}"#;
    assert_eq!(request_problem(&request(fine, &[]), &[json(fine)], 0), None);
}

#[test]
fn a_body_goes_with_a_method_that_writes() {
    let post = request(PLAIN, &[("method", Value::string("post"))]);
    assert_eq!(request_problem(&post, &endpoints(), 10), None);
    assert!(request_problem(&request(PLAIN, &[]), &endpoints(), 10).is_some());
    assert!(request_problem(&request(PLAIN, &[("method", Value::string("head"))]), &endpoints(), 1).is_some());
}

#[test]
fn an_ask_is_a_read_and_a_request_of_an_unknown_kind_a_write() {
    assert!(writes(&json(r#"{"method": "post"}"#)));
    assert!(!writes(&json(r#"{"method": "head"}"#)));
    assert!(!writes(&json(r#"{"messages": [], "to": {"tier": "fast"}}"#)));
    assert!(writes(&json(r#"{"name": "a.txt"}"#)));
}

#[test]
fn the_kept_response_headers_are_the_usual_ones_and_those_wanted_never_a_cookie() {
    let all: Vec<(String, String)> = [
        ("Content-Type", "text/plain"),
        ("X-Rate-Left", "3"),
        ("X-Other", "1"),
        ("Set-Cookie", "s=1"),
        ("Authorization", "Bearer x"),
        ("X-Api-Key", "echo"),
        ("Retry-After", "5"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    let want: Vec<String> = ["x-rate-left", "set-cookie", "authorization", "x-api-key"]
        .into_iter()
        .map(String::from)
        .collect();
    let kept = response_headers(&all, &want, Some("x-api-key"));
    let names: Vec<&str> = kept.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["content-type", "x-rate-left", "retry-after"]);
    let many: Vec<(String, String)> = (0..40).map(|_| ("etag".to_string(), "1".to_string())).collect();
    assert_eq!(response_headers(&many, &[], None).len(), 32);
}

#[test]
fn a_fetch_is_offered_outside_an_artifact_and_its_line_names_each_origin() {
    assert_eq!(Capability::parse("host.net.call"), Some(Capability::NetCall));
    assert!(Offers::new(Place::Headless).offers(Capability::NetCall));
    assert!(Offers::new(Place::Page).offers(Capability::NetCall));
    assert!(!Offers::new(Place::Artifact).offers(Capability::NetCall));
    let set: CapabilitySet = [Capability::Date, Capability::NetCall].into_iter().collect();
    let origins = ["https://b.example".to_string(), "https://a.example".to_string()];
    assert_eq!(
        set.uses_line_with(&origins),
        "uses: host.date, host.net.call https://a.example, host.net.call https://b.example"
    );
    let none: CapabilitySet = [Capability::Date].into_iter().collect();
    assert_eq!(none.uses_line_with(&origins), "uses: host.date");
}

#[test]
fn a_request_to_another_endpoint_says_the_endpoint_changed_after_the_run_opened() {
    let why = request_problem(&request(PLAIN, &[]), &[], 0).expect("refused");
    assert!(why.contains("after the run opened"), "{why}");
}

/// A browser resolves a `.` or `..` segment, `%2e` for the dot too: what was read would not be where it went.
#[test]
fn a_path_with_a_dot_segment_is_refused() {
    for p in [
        "/.",
        "/..",
        "/a/../admin",
        "/a/./b",
        "/a/..",
        "/%2e%2E/x",
        "/a/.%2e",
        "/a/%2E",
    ] {
        let why = problem(&path(p)).unwrap_or_else(|| panic!("{p:?} passed"));
        assert!(why.contains("`.` or `..`"), "{p:?}: {why}");
    }
    for p in ["/a..b", "/.well-known/x", "/...", "/a/%2e%2e%2e", "/a.", "/%2eenv"] {
        assert_eq!(problem(&path(p)), None, "{p:?}");
    }
}

/// `[host.fetch-request]`: a browser sends a header as Latin-1 and `curl` as UTF-8, so a value past ASCII would leave
/// as other bytes than a person was shown. The header is named, and its value is not repeated.
#[test]
fn a_header_value_is_visible_ascii_spaces_and_tabs() {
    for fine in [
        "",
        "a b",
        "a\tb",
        "Bearer x.y~z",
        " !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~ ",
    ] {
        assert_eq!(problem(&header(PLAIN, "X-Name", fine)), None, "{fine:?}");
    }
    for bad in ["caf\u{e9}", "\u{2603}", "a\u{a0}b", "a\u{7f}b", "a\nb", "a\u{0}b"] {
        let why = problem(&header(PLAIN, "X-Name", bad)).expect("refused");
        assert_eq!(
            why, "the header `X-Name`: its value is visible ASCII characters, spaces and tabs",
            "{bad:?}"
        );
    }
}
