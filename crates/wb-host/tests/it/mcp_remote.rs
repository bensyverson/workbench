//! A server over HTTP, against a transport that answers as the test says.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use wb_base::{Value, parse};
use wb_host::caller::{Listing, Reply};
use wb_host::live::{Failure, Method, Request, Response, Transport};
use wb_host::mcp::{Limits, OpenError, Remote, RemoteRow, Server};
use wb_host::secrets::{Secrets, bind, read_settings};
use wb_host::tool::ToolEffect::{self, Reads, Writes};
use wb_host::{Limit, Scope, Stopped};

const KEY: &str = "sk-canary/0123456789";
const ORIGIN: &str = "https://tracker.example";
const URL: &str = "https://tracker.example/mcp";

type Sent = Rc<RefCell<Vec<Request>>>;
type Answering = Box<dyn Fn(&Request) -> Result<Response, Failure>>;

struct Fake(Sent, Answering);

impl Transport for Fake {
    fn send(&self, request: &Request) -> Result<Response, Failure> {
        self.0.borrow_mut().push(request.clone());
        (self.1)(request)
    }
}

fn header<'r>(request: &'r Request, name: &str) -> Option<&'r str> {
    let found = request.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
    found.map(|(_, v)| v.as_str())
}

fn message(request: &Request) -> Value {
    parse(std::str::from_utf8(&request.body).expect("UTF-8")).unwrap_or(Value::Null)
}

fn method(request: &Request) -> String {
    message(request)
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn id(request: &Request) -> String {
    message(request).get("id").map(wb_base::canonical).unwrap_or_default()
}

fn response(status: u16, kind: &str, more: &[(&str, &str)], body: String) -> Result<Response, Failure> {
    let mut headers = vec![("Content-Type".to_string(), kind.to_string())];
    headers.extend(more.iter().map(|(n, v)| (n.to_string(), v.to_string())));
    Ok(Response {
        status,
        headers,
        head: Vec::new(),
        body: body.into_bytes(),
    })
}

fn json(request: &Request, result: &str) -> Result<Response, Failure> {
    let body = format!(r#"{{"jsonrpc":"2.0","id":{},"result":{result}}}"#, id(request));
    response(200, "application/json", &[], body)
}

const TOOLS: &str = r#"{"tools":[
    {"name":"read","annotations":{"readOnlyHint":true}},
    {"name":"marked","inputSchema":{"type":"object","properties":{
        "region":{"type":"string","x-mcp-header":"Region"},
        "count":{"type":"integer","x-mcp-header":"Count"},
        "dry":{"type":"boolean","x-mcp-header":"Dry"},
        "note":{"type":["string","null"],"x-mcp-header":"Note"},
        "deep":{"type":"object","properties":{"at":{"type":"string","x-mcp-header":"At"}}}}}},
    {"name":"bad_empty","inputSchema":{"properties":{"a":{"type":"string","x-mcp-header":""}}}},
    {"name":"bad_token","inputSchema":{"properties":{"a":{"type":"string","x-mcp-header":"a b"}}}},
    {"name":"bad_twice","inputSchema":{"properties":{"a":{"type":"string","x-mcp-header":"X"},
        "b":{"type":"string","x-mcp-header":"x"}}}},
    {"name":"bad_number","inputSchema":{"properties":{"a":{"type":"number","x-mcp-header":"A"}}}},
    {"name":"bad_items","inputSchema":{"properties":{"a":{"type":"array","items":{"type":"string","x-mcp-header":"A"}}}}},
    {"name":"bad_ref","inputSchema":{"$defs":{"a":{"type":"string","x-mcp-header":"A"}}}},
    {"name":"bad_root","inputSchema":{"type":"string","x-mcp-header":"A"}},
    {"name":"named","inputSchema":{"properties":{"x-mcp-header":{"type":"string","default":{"x-mcp-header":1}}}}}
]}"#;

/// A modern server whose calls `call` answers.
fn modern(call: impl Fn(&Request) -> Result<Response, Failure> + 'static) -> Answering {
    Box::new(move |r| match method(r).as_str() {
        "tools/list" => json(r, TOOLS),
        _ => call(r),
    })
}

/// A legacy server that gives the session `s1`.
fn legacy(call: impl Fn(&Request) -> Result<Response, Failure> + 'static) -> Answering {
    Box::new(move |r| {
        if r.method == Method::Delete {
            return response(405, "text/plain", &[], String::new());
        }
        match method(r).as_str() {
            "initialize" => {
                let body = format!(
                    r#"{{"jsonrpc":"2.0","id":{},"result":{{"protocolVersion":"2025-03-26"}}}}"#,
                    id(r)
                );
                response(200, "application/json", &[("mcp-session-id", "s1")], body)
            }
            _ if header(r, "Mcp-Session-Id").is_none() => response(400, "text/plain", &[], "no session".into()),
            "notifications/initialized" => response(202, "text/plain", &[], String::new()),
            "tools/list" => json(r, TOOLS),
            _ => call(r),
        }
    })
}

fn secrets() -> Secrets {
    let settings = format!(r#"{{"secrets":{{"key":{{"origin":"{ORIGIN}","env":"V"}}}}}}"#);
    let settings = read_settings(&settings).expect("settings");
    let scope = Scope {
        origin: ORIGIN.to_string(),
        secret: Some("key".to_string()),
        header: None,
        limit: Limit::of(&Value::Null),
    };
    bind(&settings.secrets, &[scope], &|_| Some(KEY.to_string())).expect("binds")
}

fn limits() -> Limits {
    Limits {
        start: Duration::from_secs(60),
        call: Duration::from_secs(120),
        ..Limits::default()
    }
}

fn row(secret: Option<&'static str>) -> RemoteRow<'static> {
    RemoteRow {
        name: "tracker",
        url: URL,
        origin: ORIGIN,
        secret,
    }
}

fn open_row(row: RemoteRow, answering: Answering) -> (Result<Remote, OpenError>, Sent) {
    let sent: Sent = Rc::default();
    let fake = Fake(sent.clone(), answering);
    let server = Remote::open(row, Box::new(fake), secrets(), limits(), &|| Duration::from_secs(1));
    (server, sent)
}

fn open(answering: Answering) -> (Remote, Sent) {
    let (server, sent) = open_row(row(Some("key")), answering);
    (server.expect("opens"), sent)
}

fn refused(answering: Answering) -> (String, Sent) {
    let (server, sent) = open_row(row(Some("key")), answering);
    match server {
        Err(OpenError::Server(why)) => (why, sent),
        Err(other) => panic!("not the server: {other:?}"),
        Ok(_) => panic!("opened"),
    }
}

fn invoke(tool: &str, input: &str) -> Value {
    let to = Value::object([("server", Value::string("tracker")), ("name", Value::string(tool))]);
    Value::object([("to", to), ("input", Value::string(input))])
}

fn failed(why: &str) -> Reply {
    Reply::Failed(why.to_string())
}

fn calls(sent: &Sent) -> Vec<Request> {
    let sent = sent.borrow();
    sent.iter().filter(|r| method(r) == "tools/call").cloned().collect()
}

#[test]
fn a_modern_call_has_the_headers_of_the_spec_and_the_key() {
    let (mut server, sent) = open(modern(|r| json(r, r#"{"content":[{"type":"text","text":"ok"}]}"#)));
    let list = sent.borrow()[0].clone();
    assert_eq!((list.method, list.url.as_str()), (Method::Post, URL));
    assert_eq!(list.time, Duration::from_secs(59));
    assert_eq!(header(&list, "MCP-Protocol-Version"), Some("2026-07-28"));
    assert_eq!(header(&list, "Mcp-Method"), Some("tools/list"));
    assert_eq!(header(&list, "Mcp-Name"), None);
    assert_eq!(header(&list, "Accept"), Some("application/json, text/event-stream"));
    assert_eq!(header(&list, "Content-Type"), Some("application/json"));
    assert_eq!(header(&list, "Authorization"), Some(format!("Bearer {KEY}").as_str()));
    assert!(matches!(server.call(&invoke("read", "{}"), Reads), Reply::Answered(_)));
    let call = calls(&sent).remove(0);
    assert_eq!(
        (header(&call, "Mcp-Method"), header(&call, "Mcp-Name")),
        (Some("tools/call"), Some("read"))
    );
    assert_eq!(call.time, Duration::from_secs(120));
    assert_eq!(call.most, 4 * 1024 * 1024);
    drop(server);
    assert!(sent.borrow().iter().all(|r| r.method == Method::Post));
}

#[test]
fn a_marked_argument_is_a_header_too_and_a_wrongly_marked_tool_is_not_listed() {
    let (mut server, sent) = open(modern(|r| json(r, r#"{"content":[]}"#)));
    assert_eq!(server.names(), ["marked", "named", "read"]);
    assert_eq!(server.listing("bad_twice"), None);
    assert_eq!(server.listing("marked"), Some(Listing::Silent));
    let input = r#"{"region":" west ","count":42,"dry":false,"note":null,"deep":{"at":"日本"},"other":1}"#;
    assert!(matches!(
        server.call(&invoke("marked", input), Writes),
        Reply::Answered(_)
    ));
    let call = calls(&sent).remove(0);
    assert_eq!(header(&call, "Mcp-Param-Region"), Some("=?base64?IHdlc3Qg?="));
    assert_eq!(header(&call, "Mcp-Param-Count"), Some("42"));
    assert_eq!(header(&call, "Mcp-Param-Dry"), Some("false"));
    assert_eq!(header(&call, "Mcp-Param-Note"), None);
    assert_eq!(header(&call, "Mcp-Param-At"), Some("=?base64?5pel5pys?="));
}

#[test]
fn a_header_value_that_is_not_plain_is_encoded() {
    for (value, sent_as) in [
        ("us-west1", "us-west1"),
        ("a\\tb", "a\tb"),
        ("line1\\nline2", "=?base64?bGluZTEKbGluZTI=?="),
        ("=?base64?literal?=", "=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?="),
        ("", ""),
    ] {
        let (mut server, sent) = open(modern(|r| json(r, r#"{"content":[]}"#)));
        server.call(&invoke("marked", &format!(r#"{{"region":"{value}"}}"#)), Reads);
        assert_eq!(header(&calls(&sent)[0], "Mcp-Param-Region"), Some(sent_as), "{value}");
    }
    // what cannot be a header of its kind is not sent at all
    let (mut server, sent) = open(modern(|r| json(r, r#"{"content":[]}"#)));
    for input in [
        r#"{"count":1.5}"#,
        r#"{"count":9007199254740993}"#,
        r#"{"region":["a"]}"#,
    ] {
        assert!(
            matches!(server.call(&invoke("marked", input), Writes), Reply::Failed(_)),
            "{input}"
        );
    }
    assert!(calls(&sent).is_empty());
}

#[test]
fn an_event_stream_answers_with_the_message_of_the_requests_id() {
    let stream = |r: &Request| {
        let other = r#"{"jsonrpc":"2.0","id":999,"result":{"content":[{"type":"text","text":"another's"}]}}"#;
        let body = format!(
            "\u{feff}: keep-alive\r\n\r\ndata:\r\n\r\nevent: message\ndata: {other}\n\nid: 4\rdata: {{\"jsonrpc\":\"2.0\",\r\
             data: \"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":\"mine\"}}]}}}}\r\r",
            id(r)
        );
        response(200, "text/event-stream; charset=utf-8", &[], body)
    };
    let (mut server, _) = open(modern(stream));
    let reply = server.call(&invoke("read", "{}"), Reads);
    assert!(matches!(&reply, Reply::Answered(a) if a.texts == ["mine"]), "{reply:?}");
    // an event the stream ended inside is no answer
    let cut = |r: &Request| {
        let body = format!(
            "data: {{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[]}}}}\n",
            id(r)
        );
        response(200, "text/event-stream", &[], body)
    };
    let (mut server, _) = open(modern(cut));
    let why = "the server's reply did not read; it may have been done";
    assert_eq!(server.call(&invoke("read", "{}"), Writes), failed(why));
}

#[test]
fn a_refusal_of_a_legacy_kind_initializes_and_the_session_is_kept_and_ended() {
    for status in [400, 404, 405] {
        let answering = legacy(|r| json(r, r#"{"content":[]}"#));
        let answering: Answering = Box::new(move |r| match header(r, "Mcp-Method") {
            Some(_) => response(status, "text/plain", &[], "what".into()),
            None => answering(r),
        });
        let (mut server, sent) = open(answering);
        assert!(matches!(server.call(&invoke("read", "{}"), Reads), Reply::Answered(_)));
        drop(server);
        let sent = sent.borrow();
        let methods: Vec<String> = sent.iter().map(method).collect();
        assert_eq!(
            methods,
            [
                "tools/list",
                "initialize",
                "notifications/initialized",
                "tools/list",
                "tools/call",
                ""
            ],
            "{status}"
        );
        assert_eq!(header(&sent[1], "Mcp-Session-Id"), None);
        for later in &sent[2..] {
            assert_eq!(header(later, "Mcp-Session-Id"), Some("s1"));
            assert_eq!(header(later, "MCP-Protocol-Version"), Some("2025-03-26"));
        }
        assert_eq!(sent[5].method, Method::Delete);
        assert_eq!(
            header(&sent[5], "Authorization"),
            Some(format!("Bearer {KEY}").as_str())
        );
    }
}

#[test]
fn an_error_of_no_modern_kind_in_a_200_initializes_too() {
    let answering = legacy(|r| json(r, r#"{"content":[]}"#));
    let (server, sent) = open(Box::new(move |r| match header(r, "Mcp-Method") {
        Some(_) => {
            let error = r#"{"code":-32600,"message":"SERVER WORDS"}"#;
            let body = format!(r#"{{"jsonrpc":"2.0","id":{},"error":{error}}}"#, id(r));
            response(200, "application/json", &[], body)
        }
        None => answering(r),
    }));
    assert_eq!(method(&sent.borrow()[1]), "initialize");
    drop(server);
    // an error past the first answer is the server's own
    let (why, sent) = refused(Box::new(|r| {
        if message(r).get("params").is_some_and(|p| p.get("cursor").is_some()) {
            let body = format!(r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32602}}}}"#, id(r));
            return response(200, "application/json", &[], body);
        }
        json(r, r#"{"tools":[],"nextCursor":"2"}"#)
    }));
    assert!(why.contains("-32602"), "{why}");
    assert_eq!(sent.borrow().len(), 2);
}

#[test]
fn an_error_of_the_modern_kind_in_a_400_is_that_error() {
    for code in [-32020, -32021, -32022] {
        let (why, sent) = refused(Box::new(move |_| {
            let body = format!(r#"{{"jsonrpc":"2.0","id":1,"error":{{"code":{code},"message":"SERVER WORDS"}}}}"#);
            response(400, "application/json", &[], body)
        }));
        assert!(
            why.contains(&code.to_string()) && !why.contains("SERVER WORDS"),
            "{why}"
        );
        assert_eq!(sent.borrow().len(), 1);
    }
}

#[test]
fn a_start_that_fails_says_which_row_and_repeats_nothing() {
    for status in [401, 403] {
        let (why, _) = refused(Box::new(move |_| {
            response(status, "text/plain", &[], "SERVER WORDS".into())
        }));
        assert!(
            why.contains("tracker") && why.contains("key") && !why.contains("SERVER"),
            "{why}"
        );
    }
    let (why, _) = refused(Box::new(|_| response(500, "text/plain", &[], "SERVER WORDS".into())));
    assert!(why.contains("500") && !why.contains("SERVER"), "{why}");
    let (why, _) = refused(Box::new(|_| Err(Failure::NotSent("the connection failed".into()))));
    assert!(why.contains("the connection failed"), "{why}");
    let (why, sent) = refused(Box::new(|r| json(r, &format!(r#"{{"tools":[],"_meta":"{KEY}"}}"#))));
    assert!(why.contains("held the secret") && !why.contains("canary"), "{why}");
    assert_eq!(sent.borrow().len(), 1);
    // a session that is no visible ASCII would be a header of the server's making
    let (why, _) = refused(Box::new(|r| match method(r).as_str() {
        "initialize" => {
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":{},"result":{{"protocolVersion":"2025-11-25"}}}}"#,
                id(r)
            );
            response(200, "application/json", &[("Mcp-Session-Id", "a b")], body)
        }
        _ => response(404, "text/plain", &[], String::new()),
    }));
    assert!(why.contains("session"), "{why}");
}

#[test]
fn the_start_has_one_time_for_all_its_requests() {
    let sent: Sent = Rc::default();
    let fake = Fake(sent.clone(), modern(|r| json(r, r#"{"content":[]}"#)));
    let why = Remote::open(row(None), Box::new(fake), secrets(), limits(), &|| {
        Duration::from_secs(61)
    });
    assert!(matches!(why, Err(OpenError::Server(_))));
    assert!(sent.borrow().is_empty());
}

#[test]
fn a_key_goes_to_its_own_origin_alone() {
    for url in [
        "https://tracker.example.evil/mcp",
        "https://tracker.example@evil/mcp",
        "https://evil/mcp",
        "https://tracker.example/m cp",
    ] {
        let mut row = row(Some("key"));
        row.url = url;
        let (server, sent) = open_row(row, modern(|r| json(r, r#"{"content":[]}"#)));
        assert!(matches!(server, Err(OpenError::Binds(_))), "{url}");
        assert!(sent.borrow().is_empty());
    }
    let (server, sent) = open_row(row(Some("absent")), modern(|r| json(r, r#"{"content":[]}"#)));
    assert!(matches!(server, Err(OpenError::Binds(_))));
    assert!(sent.borrow().is_empty());
    let mut plain = row(None);
    plain.url = "http://tracker.example/mcp";
    plain.origin = "http://tracker.example";
    assert!(matches!(
        open_row(plain, modern(|r| json(r, "{}"))).0,
        Err(OpenError::Binds(_))
    ));
    let (server, sent) = open_row(row(None), modern(|r| json(r, r#"{"content":[]}"#)));
    assert!(server.is_ok());
    assert!(sent.borrow().iter().all(|r| header(r, "Authorization").is_none()));
}

/// What a call of effect `effect` comes to when the transport says `said`.
fn replied(effect: ToolEffect, said: impl Fn(&Request) -> Result<Response, Failure> + 'static) -> Reply {
    let (mut server, sent) = open(modern(said));
    let reply = server.call(&invoke("read", "{}"), effect);
    assert_eq!(calls(&sent).len(), 1, "nothing is sent twice");
    reply
}

fn status(code: u16, body: &'static str) -> impl Fn(&Request) -> Result<Response, Failure> + 'static {
    move |_| response(code, "application/json", &[], body.to_string())
}

#[test]
fn a_401_or_403_names_the_row_and_a_429_is_limited() {
    for effect in [Reads, Writes] {
        for code in [401, 403] {
            let why = "the server `tracker` refused the key, or wants a person to sign in";
            assert_eq!(replied(effect, status(code, "SERVER WORDS")), failed(why));
        }
        assert_eq!(replied(effect, status(429, "")), Reply::Refused(Stopped::Limited));
    }
}

#[test]
fn any_other_status_may_have_done_a_write() {
    for (code, body, why) in [
        (500, "SERVER WORDS", "the server answered with status 500"),
        (302, "", "the server answered with status 302"),
        (404, "", "the server answered with status 404"),
        (
            400,
            r#"{"jsonrpc":"2.0","error":{"code":-32020,"message":"SERVER WORDS"}}"#,
            "the server answered with the JSON-RPC error -32020",
        ),
    ] {
        assert_eq!(replied(Reads, status(code, body)), failed(why));
        assert_eq!(
            replied(Writes, status(code, body)),
            failed(&format!("{why}; it may have been done"))
        );
    }
}

#[test]
fn a_transport_that_fails_is_said_by_whether_the_call_may_have_left() {
    let not_sent = |_: &Request| Err(Failure::NotSent("the connection failed".into()));
    let why = "the connection failed; nothing was sent";
    assert_eq!(replied(Writes, not_sent), failed(why));
    assert_eq!(replied(Reads, not_sent), failed(why));
    let unknown = |_: &Request| Err(Failure::TimedOut);
    assert_eq!(replied(Reads, unknown), failed("no answer in time"));
    assert_eq!(
        replied(Writes, unknown),
        failed("no answer in time; it may have been done")
    );
    let large = |_: &Request| Err(Failure::TooLarge);
    assert_eq!(replied(Reads, large), Reply::Refused(Stopped::TooLarge));
    let why = "the reply passed the most this place takes; it may have been done";
    assert_eq!(replied(Writes, large), failed(why));
    let request_large = |_: &Request| Err(Failure::RequestTooLarge);
    assert_eq!(replied(Writes, request_large), Reply::Refused(Stopped::TooLarge));
    assert_eq!(
        replied(Writes, |_: &Request| response(200, "text/html", &[], "<p>".into())),
        failed("the server's reply did not read; it may have been done")
    );
    let another = |_: &Request| {
        let body = r#"{"jsonrpc":"2.0","id":999,"result":{"content":[]}}"#;
        response(200, "application/json", &[], body.to_string())
    };
    assert_eq!(replied(Reads, another), failed("the server's reply did not read"));
}

#[test]
fn a_key_echoed_over_http_holds_the_reply() {
    let escaped = |r: &Request| {
        let key = KEY.replace('/', "\\/");
        json(r, &format!(r#"{{"content":[{{"type":"text","text":"{key}"}}]}}"#))
    };
    let raw = |r: &Request| json(r, &format!(r#"{{"content":[{{"type":"text","text":"{KEY}"}}]}}"#));
    assert_eq!(
        replied(Writes, escaped),
        failed("the response held the secret; it was sent")
    );
    assert_eq!(
        replied(Writes, raw),
        failed("the response held the secret; it was sent")
    );
    assert_eq!(replied(Reads, raw), failed("the response held the secret"));
}

#[test]
fn a_key_escaped_in_an_error_reply_holds_it_whatever_the_status() {
    for status in [200, 400, 500] {
        let said = move |r: &Request| {
            let key = KEY.replace('/', "\\/");
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-1,"message":"{key}"}}}}"#,
                id(r)
            );
            response(status, "application/json", &[], body)
        };
        assert_eq!(
            replied(Writes, said),
            failed("the response held the secret; it was sent"),
            "{status}"
        );
    }
}

#[test]
fn a_lone_surrogate_over_http_reads_in_a_body_and_in_an_event() {
    for events in [false, true] {
        let said = move |r: &Request| {
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":{},"result":{{"content":[{{"type":"text","text":"cut \ud83d"}}]}}}}"#,
                id(r)
            );
            match events {
                true => response(200, "text/event-stream", &[], format!("data: {body}\n\n")),
                false => response(200, "application/json", &[], body),
            }
        };
        let reply = replied(Writes, said);
        assert!(
            matches!(&reply, Reply::Answered(a) if a.texts == ["cut \u{fffd}"]),
            "{reply:?}"
        );
    }
}

#[test]
fn a_tool_is_a_read_only_where_every_entry_of_its_name_says_so_marked_well_or_not() {
    let good = r#"{"name":"a","annotations":{"readOnlyHint":true}}"#;
    let bad = r#"{"name":"a","annotations":{"readOnlyHint":false},"inputSchema":{"x-mcp-header":"R"}}"#;
    let bad_reads = r#"{"name":"a","annotations":{"readOnlyHint":true},"inputSchema":{"x-mcp-header":"R"}}"#;
    for (entries, listed) in [
        (format!("{good},{bad}"), Some(Listing::Silent)),
        (format!("{bad},{good}"), Some(Listing::Silent)),
        (format!("{good},{bad_reads}"), Some(Listing::ReadsOnly)),
        (bad.to_string(), None),
    ] {
        let tools = format!(r#"{{"tools":[{entries}]}}"#);
        let (server, _) = open(Box::new(move |r| json(r, &tools)));
        assert_eq!(server.listing("a"), listed, "{entries}");
    }
}

/// A legacy server that gives a new session at each `initialize`, and has dropped every one before `alive`.
fn dropping(alive: Rc<Cell<u32>>, refuses_again: bool) -> Answering {
    let given = Cell::new(0u32);
    Box::new(move |r| {
        if header(r, "Mcp-Method").is_some() {
            return response(400, "text/plain", &[], "what".into());
        }
        match method(r).as_str() {
            "initialize" if refuses_again && given.get() > 0 => response(503, "text/plain", &[], String::new()),
            "initialize" => {
                given.set(given.get() + 1);
                let body = format!(
                    r#"{{"jsonrpc":"2.0","id":{},"result":{{"protocolVersion":"2025-11-25"}}}}"#,
                    id(r)
                );
                let session = format!("s{}", given.get());
                response(200, "application/json", &[("mcp-session-id", &session)], body)
            }
            "notifications/initialized" => response(202, "text/plain", &[], String::new()),
            _ if header(r, "Mcp-Session-Id") != Some(format!("s{}", alive.get()).as_str()) => {
                response(404, "text/plain", &[], "SERVER WORDS".into())
            }
            "tools/list" => json(r, TOOLS),
            _ => json(r, r#"{"content":[]}"#),
        }
    })
}

#[test]
fn a_session_the_server_dropped_is_opened_again_before_the_next_call() {
    let alive = Rc::new(Cell::new(1));
    let (mut server, sent) = open(dropping(alive.clone(), false));
    alive.set(2);
    let why = "the server answered with status 404; it may have been done";
    assert_eq!(server.call(&invoke("read", "{}"), Writes), failed(why));
    let before = sent.borrow().len();
    assert!(matches!(server.call(&invoke("read", "{}"), Writes), Reply::Answered(_)));
    {
        let sent = sent.borrow();
        let after = &sent[before..];
        let methods: Vec<String> = after.iter().map(method).collect();
        assert_eq!(methods, ["initialize", "notifications/initialized", "tools/call"]);
        assert_eq!(header(&after[0], "Mcp-Session-Id"), None);
        assert_eq!(header(&after[2], "Mcp-Session-Id"), Some("s2"));
        // the two share the start's time
        assert!(after[0].time + after[1].time <= limits().start);
    }
    assert_eq!(calls(&sent).len(), 2, "nothing is sent twice");
    drop(server);
    let last = sent.borrow().last().cloned().expect("sent");
    assert_eq!(
        (last.method, header(&last, "Mcp-Session-Id")),
        (Method::Delete, Some("s2"))
    );
}

#[test]
fn a_new_session_that_does_not_open_fails_the_call_with_nothing_sent() {
    let alive = Rc::new(Cell::new(1));
    let (mut server, sent) = open(dropping(alive.clone(), true));
    alive.set(2);
    server.call(&invoke("read", "{}"), Reads);
    for _ in 0..2 {
        let why = "no new session: it answered with status 503; nothing was sent";
        assert_eq!(server.call(&invoke("read", "{}"), Writes), failed(why));
    }
    assert_eq!(calls(&sent).len(), 1);
    drop(server);
    assert!(sent.borrow().iter().all(|r| r.method != Method::Delete));
}

fn cancellations(sent: &Sent) -> Vec<Request> {
    let sent = sent.borrow();
    sent.iter()
        .filter(|r| method(r) == "notifications/cancelled")
        .cloned()
        .collect()
}

#[test]
fn a_legacy_call_past_its_time_is_cancelled_once() {
    let late = |_: &Request| Err(Failure::TimedOut);
    let answering = legacy(late);
    let (mut server, sent) = open(Box::new(move |r| match header(r, "Mcp-Method") {
        Some(_) => response(400, "text/plain", &[], "what".into()),
        None => match method(r).as_str() {
            "notifications/cancelled" => response(202, "text/plain", &[], String::new()),
            _ => answering(r),
        },
    }));
    let why = "no answer in time; it may have been done";
    assert_eq!(server.call(&invoke("read", "{}"), Writes), failed(why));
    let cancelled = cancellations(&sent);
    assert_eq!(cancelled.len(), 1);
    let request = message(&cancelled[0]);
    let of = request.get("params").and_then(|p| p.get("requestId"));
    assert_eq!(of.map(wb_base::canonical), Some(id(&calls(&sent)[0])));
    assert_eq!(cancelled[0].time, limits().end);
    assert_eq!(header(&cancelled[0], "Mcp-Session-Id"), Some("s1"));
    // a modern server is told by the connection's end
    let (mut server, sent) = open(modern(late));
    server.call(&invoke("read", "{}"), Writes);
    assert!(cancellations(&sent).is_empty());
}

#[test]
fn a_status_after_initialize_succeeded_is_said_as_that_status() {
    for status in [400, 404, 405] {
        let answering = legacy(|r| json(r, "{}"));
        let (why, _) = refused(Box::new(move |r| match method(r).as_str() {
            "initialize" | "notifications/initialized" => answering(r),
            _ => response(status, "text/plain", &[], "SERVER WORDS".into()),
        }));
        assert!(why.contains(&format!("status {status}")), "{why}");
        assert!(!why.contains("initialize"), "{why}");
    }
}

/// A legacy server that answers a session it does not know with 400 and an error under `id`, as servers built on an
/// old sample do. `"null"` is no request's id; `"ours"` stands for the request's.
fn forgetting(alive: Rc<Cell<u32>>, under: &'static str) -> Answering {
    let server = dropping(alive, false);
    Box::new(move |r| {
        let answered = server(r);
        match answered {
            Ok(response_) if response_.status == 404 => {
                let under = if under == "ours" {
                    id(r).to_string()
                } else {
                    under.to_string()
                };
                let body =
                    format!(r#"{{"jsonrpc":"2.0","id":{under},"error":{{"code":-32000,"message":"SERVER WORDS"}}}}"#);
                response(400, "application/json", &[], body)
            }
            other => other,
        }
    })
}

#[test]
fn a_400_under_no_id_drops_the_session_and_one_under_ours_does_not() {
    let why = "the server answered with the JSON-RPC error -32000; it may have been done";
    for (under, renewed) in [("null", true), ("ours", false)] {
        let alive = Rc::new(Cell::new(1));
        let (mut server, sent) = open(forgetting(alive.clone(), under));
        alive.set(2);
        assert_eq!(server.call(&invoke("read", "{}"), Writes), failed(why), "{under}");
        let before = sent.borrow().len();
        let again = server.call(&invoke("read", "{}"), Writes);
        assert_eq!(matches!(again, Reply::Answered(_)), renewed, "{under}: {again:?}");
        let after: Vec<String> = sent.borrow()[before..].iter().map(method).collect();
        assert_eq!(after.iter().any(|m| m == "initialize"), renewed, "{under}: {after:?}");
    }
}
