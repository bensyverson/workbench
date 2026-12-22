//! What a live fetch sends and what comes of it (project/2026-12-22-live-fetch-slice-design.md): the URL, the headers,
//! the person's settings, the binding of a secret to an origin and the echo search. Pure: the transport is a fake.

use std::cell::RefCell;
use std::collections::BTreeMap;
use wb_base::{Value, parse};
use wb_host::live::{Failure, Method, Reply, Request, Response, Transport, perform, request_of};
use wb_host::secrets::{Binding, Secrets, bind, read_settings};
use wb_host::{Scope, scopes};

const KEY: &str = "k3y-V4LUE-0123456789";

fn fetch(json: &str) -> Value {
    parse(json).expect("JSON")
}

/// A GET of `/p` on `origin`, with `auth` as the log writes it.
fn get(origin: &str, auth: &str) -> Value {
    fetch(&format!(
        r#"{{"to": {{"origin": "{origin}", "auth": {auth}}}, "method": "get", "path": "/p", "query": [], "headers": [], "want": [], "tag": "t"}}"#
    ))
}

const BEARER: &str = r#"{"bearer": {"key": {"name": "a_key"}}}"#;
const NONE: &str = r#""none""#;

fn settings(text: &str) -> BTreeMap<String, Binding> {
    read_settings(text).expect("settings").secrets
}

fn bound(origin: &str, value: &str) -> Secrets {
    let s = settings(&format!(
        r#"{{"secrets": {{"a_key": {{"origin": "{origin}", "env": "V"}}}}}}"#
    ));
    let needs = scopes(&[fetch(&format!(r#"{{"origin": "{origin}", "auth": {BEARER}}}"#))]);
    bind(&s, &needs, &|_| Some(value.to_string())).expect("bound")
}

fn needs(origin: &str) -> Vec<Scope> {
    scopes(&[fetch(&format!(r#"{{"origin": "{origin}", "auth": {BEARER}}}"#))])
}

struct Fake {
    answer: Result<Response, Failure>,
    sent: RefCell<Vec<Request>>,
}

impl Fake {
    fn new(answer: Result<Response, Failure>) -> Fake {
        Fake {
            answer,
            sent: RefCell::new(Vec::new()),
        }
    }
}

impl Transport for Fake {
    fn send(&self, request: &Request) -> Result<Response, Failure> {
        self.sent.borrow_mut().push(request.clone());
        self.answer.clone()
    }
}

fn response(head: &str, headers: &[(&str, &str)], body: &[u8]) -> Response {
    Response {
        status: 200,
        headers: headers.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect(),
        head: head.as_bytes().to_vec(),
        body: body.to_vec(),
    }
}

#[test]
fn a_url_encodes_the_path_and_the_query_so_that_what_is_shown_is_what_is_sent() {
    let f = fetch(
        r#"{"to": {"origin": "https://a.example", "auth": "none"}, "method": "get", "path": "/a b/{x,y}[1]%2F\"é;=@:",
            "query": [{"name": "q r", "value": "1+2&x=#é"}, {"name": "e", "value": ""}], "headers": [], "want": []}"#,
    );
    let r = request_of(&f, Vec::new(), &Secrets::default(), 10).expect("request");
    assert_eq!(
        r.url,
        "https://a.example/a%20b/%7Bx,y%7D%5B1%5D%2F%22%C3%A9;=@:?q%20r=1%2B2%26x%3D%23%C3%A9&e="
    );
    assert_eq!(r.method, Method::Get);
    assert_eq!(r.most, 10);
}

#[test]
fn headers_are_the_programs_then_the_endpoints_auth_and_a_user_agent_unless_set() {
    let f = fetch(&format!(
        r#"{{"to": {{"origin": "https://a.example", "auth": {BEARER}}}, "method": "post", "path": "/",
             "headers": [{{"name": "Accept", "value": "a/b"}}, {{"name": "X-E", "value": ""}}], "want": []}}"#
    ));
    let r = request_of(&f, b"x".to_vec(), &bound("https://a.example", KEY), 10).expect("request");
    let h: Vec<(&str, &str)> = r.headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let bearer = format!("Bearer {KEY}");
    let ua = format!("wb/{}", env!("CARGO_PKG_VERSION"));
    assert_eq!(
        h,
        [
            ("Accept", "a/b"),
            ("X-E", ""),
            ("Authorization", bearer.as_str()),
            ("accept-encoding", "identity"),
            ("user-agent", ua.as_str())
        ]
    );
    assert_eq!(r.body, b"x");
    let own = fetch(
        r#"{"to": {"origin": "https://a.example", "auth": {"header": {"name": "X-Key", "key": {"name": "a_key"}}}},
            "method": "head", "path": "/", "headers": [{"name": "User-Agent", "value": "me"}], "want": []}"#,
    );
    let r = request_of(&own, Vec::new(), &bound("https://a.example", KEY), 10).expect("request");
    let h: Vec<(&str, &str)> = r.headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    assert_eq!(
        h,
        [("User-Agent", "me"), ("X-Key", KEY), ("accept-encoding", "identity")]
    );
    // with no secret to search for, how a reply is encoded is the server's to choose
    let r = request_of(&get("https://a.example", NONE), Vec::new(), &Secrets::default(), 10).expect("request");
    assert!(!r.headers.iter().any(|(n, _)| n == "accept-encoding"));
}

#[test]
fn a_secret_bound_to_another_origin_is_not_sent() {
    let secrets = bound("https://a.example", KEY);
    let fake = Fake::new(Ok(response("", &[], b"")));
    let out = perform(&fake, &get("https://evil.example", BEARER), Vec::new(), &secrets, 10);
    assert!(
        matches!(&out, Reply::Failed(why) if why.contains("nothing was sent") && !why.contains(KEY)),
        "{out:?}"
    );
    assert!(fake.sent.borrow().is_empty());
    // what must still work: its own origin, and an endpoint with no auth
    let out = perform(&fake, &get("https://a.example", BEARER), Vec::new(), &secrets, 10);
    assert!(matches!(out, Reply::Done { status: 200, .. }));
    let out = perform(&fake, &get("https://evil.example", NONE), Vec::new(), &secrets, 10);
    assert!(matches!(out, Reply::Done { .. }));
    assert!(!fake.sent.borrow()[1].headers.iter().any(|(_, v)| v.contains(KEY)));
}

#[test]
fn a_method_that_is_none_is_not_sent() {
    let fake = Fake::new(Ok(response("", &[], b"")));
    let f = fetch(r#"{"to": {"origin": "https://a.example", "auth": "none"}, "method": "connect", "path": "/"}"#);
    assert!(matches!(
        perform(&fake, &f, Vec::new(), &Secrets::default(), 10),
        Reply::Failed(_)
    ));
    assert!(fake.sent.borrow().is_empty());
}

#[test]
fn the_echo_search_fails_a_response_that_holds_the_secret() {
    let secrets = bound("https://a.example", KEY);
    for (name, r) in [
        (
            "head",
            response(&format!("HTTP/1.1 200\r\nx-echo: {KEY}\r\n\r\n"), &[], b""),
        ),
        (
            "body",
            response("", &[], format!("{{\"got\": \"Bearer {KEY}\"}}").as_bytes()),
        ),
        ("header", response("", &[("x", KEY)], b"")),
    ] {
        for (write, f) in [
            (false, get("https://a.example", BEARER)),
            (
                true,
                fetch(&format!(
                    r#"{{"to": {{"origin": "https://a.example", "auth": {BEARER}}}, "method": "post", "path": "/"}}"#
                )),
            ),
        ] {
            let out = perform(&Fake::new(Ok(r.clone())), &f, Vec::new(), &secrets, 100);
            let want = if write {
                "the response held the secret; it was sent"
            } else {
                "the response held the secret"
            };
            assert_eq!(out, Reply::Failed(want.to_string()), "{name} {write}");
        }
    }
    // a secret held is searched for in a response to a request that sent none
    let out = perform(
        &Fake::new(Ok(response("", &[], KEY.as_bytes()))),
        &get("https://b.example", NONE),
        Vec::new(),
        &secrets,
        100,
    );
    assert_eq!(out, Reply::Failed("the response held the secret".to_string()));
    let near = &KEY[..KEY.len() - 1];
    let out = perform(
        &Fake::new(Ok(response(near, &[], near.as_bytes()))),
        &get("https://a.example", BEARER),
        Vec::new(),
        &secrets,
        100,
    );
    assert!(matches!(out, Reply::Done { .. }), "{out:?}");
}

#[test]
fn an_encoded_response_cannot_be_searched_so_an_endpoint_with_an_auth_fails_it() {
    let secrets = bound("https://a.example", KEY);
    let post = fetch(&format!(
        r#"{{"to": {{"origin": "https://a.example", "auth": {BEARER}}}, "method": "post", "path": "/"}}"#
    ));
    let run = |f: &Value, headers: &[(&str, &str)]| {
        perform(
            &Fake::new(Ok(response("", headers, b"x"))),
            f,
            Vec::new(),
            &secrets,
            100,
        )
    };
    let why = "the response was encoded, so it could not be searched for the secret";
    for headers in [
        &[("Content-Encoding", "gzip")][..],
        &[("content-encoding", "br")],
        &[("CONTENT-ENCODING", "identity, gzip")],
        &[("content-encoding", "identity"), ("content-encoding", "zstd")],
        &[("content-encoding ", "gzip")],
        &[("content-encoding", "")],
    ] {
        let read = run(&get("https://a.example", BEARER), headers);
        assert_eq!(read, Reply::Failed(why.to_string()), "{headers:?}");
        assert_eq!(
            run(&post, headers),
            Reply::Failed(format!("{why}; it was sent")),
            "{headers:?}"
        );
        // no secret went with it
        let plain = run(&get("https://b.example", NONE), headers);
        assert!(matches!(plain, Reply::Done { .. }), "{headers:?} {plain:?}");
    }
    let out = run(&get("https://a.example", BEARER), &[("Content-Encoding", "Identity")]);
    assert!(matches!(out, Reply::Done { .. }), "{out:?}");
}

#[test]
fn a_failure_of_a_write_says_whether_it_may_have_been_done() {
    let write = fetch(r#"{"to": {"origin": "https://a.example", "auth": "none"}, "method": "delete", "path": "/"}"#);
    let read = get("https://a.example", NONE);
    let run = |f: &Value, failure: Failure| perform(&Fake::new(Err(failure)), f, Vec::new(), &Secrets::default(), 10);
    let not = Failure::NotSent("the connection failed".into());
    assert_eq!(run(&write, not.clone()), Reply::Failed("the connection failed".into()));
    assert_eq!(run(&read, not), Reply::Failed("the connection failed".into()));
    let unknown = Failure::TimedOut;
    assert_eq!(
        run(&write, unknown.clone()),
        Reply::Failed("no answer in time; it may have been done".into())
    );
    assert_eq!(run(&read, unknown), Reply::Failed("no answer in time".into()));
    assert_eq!(run(&read, Failure::TooLarge), Reply::TooLarge);
    assert!(matches!(run(&write, Failure::TooLarge), Reply::Failed(why) if why.contains("it may have been done")));
    // nothing left, so a write may be told it was refused
    assert_eq!(run(&write, Failure::RequestTooLarge), Reply::TooLarge);
}

#[test]
fn a_body_past_the_most_is_too_large_whatever_the_transport_says() {
    let fake = Fake::new(Ok(response("", &[], b"12345678901")));
    assert_eq!(
        perform(
            &fake,
            &get("https://a.example", NONE),
            Vec::new(),
            &Secrets::default(),
            10
        ),
        Reply::TooLarge
    );
}

#[test]
fn the_settings_hold_an_origin_and_a_variable_for_each_secret_and_nothing_else() {
    let s = settings(r#"{"secrets": {"a_key": {"origin": "https://a.example", "env": "A_KEY"}}}"#);
    assert_eq!(
        s.get("a_key"),
        Some(&Binding {
            origin: "https://a.example".into(),
            env: "A_KEY".into()
        })
    );
    assert!(settings("{}").is_empty());
    let pasted = "sk-PASTED-9999";
    let bad = [
        ("nope".to_string(), "JSON"),
        ("[]".to_string(), "object"),
        (r#"{"secret": {}}"#.to_string(), "secret"),
        (r#"{"secrets": []}"#.to_string(), "secrets"),
        (
            r#"{"secrets": {"a b": {"origin": "https://a.example", "env": "V"}}}"#.to_string(),
            "name",
        ),
        (r#"{"secrets": {"a": "V"}}"#.to_string(), "object"),
        (
            r#"{"secrets": {"a": {"origin": "https://a.example"}}}"#.to_string(),
            "env",
        ),
        (r#"{"secrets": {"a": {"env": "V"}}}"#.to_string(), "origin"),
        (
            r#"{"secrets": {"a": {"origin": "https://a.example/x", "env": "V"}}}"#.to_string(),
            "origin",
        ),
        (
            format!(r#"{{"secrets": {{"a": {{"origin": "https://a.example", "env": "{pasted}"}}}}}}"#),
            "env",
        ),
        (
            format!(r#"{{"secrets": {{"a": {{"origin": "https://a.example", "env": "V", "value": "{pasted}"}}}}}}"#),
            "value",
        ),
    ];
    for (text, says) in bad {
        let why = read_settings(&text).expect_err(&text);
        assert!(why.contains(says), "{text}: {why}");
        assert!(!why.contains(pasted), "{why}");
    }
}

#[test]
fn a_secret_is_bound_only_by_an_entry_for_its_origin_and_a_variable_that_holds_a_value() {
    let s = settings(r#"{"secrets": {"a_key": {"origin": "https://a.example", "env": "A_KEY"}}}"#);
    let env = |_: &str| Some(KEY.to_string());
    let ok = bind(&s, &needs("https://a.example"), &env).expect("bound");
    assert_eq!(ok.value_for("a_key", "https://a.example"), Some(KEY));
    assert_eq!(ok.value_for("a_key", "https://b.example"), None);
    assert!(!format!("{ok:?}").contains(KEY), "{ok:?}");
    let why = bind(&s, &needs("https://evil.example"), &env).expect_err("another origin");
    for part in ["a_key", "https://evil.example", "A_KEY"] {
        assert!(why.contains(part), "{why}");
    }
    assert!(!why.contains(KEY));
    let why = bind(&BTreeMap::new(), &needs("https://a.example"), &env).expect_err("no entry");
    assert!(why.contains("a_key") && why.contains("https://a.example"), "{why}");
    let long = "x".repeat(8193);
    for bad in [
        None,
        Some(""),
        Some("short77"),
        Some("with space 123"),
        Some("line\nbreak-123"),
        Some("é-123456789"),
        Some(long.as_str()),
    ] {
        let why = bind(&s, &needs("https://a.example"), &|_| bad.map(str::to_string)).expect_err("bad value");
        assert!(why.contains("a_key") && why.contains("A_KEY"), "{why}");
        assert!(bad.is_none_or(|b| b.is_empty() || !why.contains(b)), "{why}");
    }
    for good in ["x".repeat(8), "x".repeat(8192)] {
        assert!(bind(&s, &needs("https://a.example"), &|_| Some(good.clone())).is_ok());
    }
    // an endpoint with no secret needs no settings
    let none = scopes(&[fetch(r#"{"origin": "https://a.example", "auth": "none"}"#)]);
    assert!(bind(&BTreeMap::new(), &none, &|_| None).is_ok());
}

#[test]
fn a_variables_name_is_repeated_only_where_it_cannot_be_a_pasted_key() {
    let pasted = "ghp_PASTEDKEY0123456789";
    let s = settings(&format!(
        r#"{{"secrets": {{"a_key": {{"origin": "https://a.example", "env": "{pasted}"}}}}}}"#
    ));
    let unset = bind(&s, &needs("https://a.example"), &|_| None).expect_err("unset");
    let elsewhere = bind(&s, &needs("https://evil.example"), &|_| None).expect_err("another origin");
    for why in [unset, elsewhere] {
        assert!(!why.contains("PASTEDKEY"), "{why}");
        assert!(why.contains("a_key") && why.contains("its `env`"), "{why}");
    }
}
