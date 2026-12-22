//! What asking a row comes to, whichever format it speaks (project/2026-12-22-model-providers-slice-design.md): the
//! turns, the statuses, the echo search, and when the model is known not to have answered. The transport is a fake.

use std::cell::RefCell;
use wb_base::{Value, parse};
use wb_host::Stopped;
use wb_host::ask::Tier;
use wb_host::live::{Failure, Method, Request, Response, Transport};
use wb_host::model::{ASK_TIME, Absent, MOST_REPLY, Outcome, Row, perform, request_of};
use wb_host::secrets::{Secrets, bind_models, read_settings};

pub const KEY: &str = "k3y-V4LUE-0123456789";

pub const LEFT_OUT: &str = "Earlier messages of this conversation were left out.";
pub const JSON_ONLY: &str = "Reply with one JSON value and nothing else.";

pub fn ask(more: &str) -> Value {
    let base = parse(
        r#"{"to": {"tier": "balanced", "search": false}, "system": "", "messages": [{"from": "user", "text": "hi"}], "format": "text", "tag": "t"}"#,
    )
    .expect("JSON");
    let Value::Object(mut fields) = base else {
        unreachable!()
    };
    let Value::Object(more) = parse(more).expect("JSON") else {
        unreachable!()
    };
    for (k, v) in more.iter() {
        fields.insert(k.clone(), v.clone());
    }
    Value::Object(fields)
}

/// The `best` row for `api`, with a key or without, and the secrets bound for it.
pub fn row(api: &str, keyed: bool) -> (Row, Secrets) {
    let secret = if keyed { r#", "secret": "a_key""# } else { "" };
    let s = read_settings(&format!(
        r#"{{"secrets": {{"a_key": {{"origin": "https://h.example", "env": "V"}}}},
            "models": {{"best": {{"api": "{api}", "url": "https://h.example/api/v1", "model": "m-1"{secret}}}}}}}"#
    ))
    .expect("settings");
    let secrets = bind_models(&s.secrets, &[&s.models["best"]], &|_| Some(KEY.to_string())).expect("bound");
    (s.models["best"].clone(), secrets)
}

pub struct Fake {
    pub answer: Result<Response, Failure>,
    pub sent: RefCell<Vec<Request>>,
}

impl Transport for Fake {
    fn send(&self, request: &Request) -> Result<Response, Failure> {
        self.sent.borrow_mut().push(request.clone());
        self.answer.clone()
    }
}

pub fn response(status: u16, body: &str) -> Response {
    Response {
        status,
        headers: Vec::new(),
        head: format!("HTTP/1.1 {status} X\r\n\r\n").into_bytes(),
        body: body.as_bytes().to_vec(),
    }
}

/// What an ask of a keyed `api` row comes to when the transport says `answer`.
pub fn came(api: &str, ask: &Value, answer: Result<Response, Failure>) -> Outcome {
    let (row, secrets) = row(api, true);
    let fake = Fake {
        answer,
        sent: RefCell::default(),
    };
    let outcome = perform(&fake, ask, &row, &secrets);
    assert_eq!(fake.sent.borrow().len(), 1, "sent once");
    outcome
}

pub fn said(api: &str, status: u16, body: &str) -> Outcome {
    came(api, &ask("{}"), Ok(response(status, body)))
}

/// The body of the request for `ask`.
pub fn sent_body(api: &str, ask: &Value) -> Value {
    let (row, secrets) = row(api, true);
    let request = request_of(ask, &row, &secrets).expect("a request");
    parse(std::str::from_utf8(&request.body).expect("UTF-8")).expect("JSON")
}

fn header<'r>(request: &'r Request, name: &str) -> Option<&'r str> {
    let found = request.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
    found.map(|(_, v)| v.as_str())
}

pub fn failed_with(outcome: Outcome, parts: &[&str]) {
    let Outcome::Failed(why) = outcome else {
        panic!("not failed: {outcome:?}")
    };
    for part in parts {
        assert!(why.contains(part), "{part}: {why}");
    }
    assert!(!why.contains(KEY), "{why}");
}

const BOTH: [&str; 2] = ["chat", "messages"];

#[test]
fn a_request_is_a_post_to_the_formats_path_under_the_base() {
    for (api, path) in [("chat", "/chat/completions"), ("messages", "/messages")] {
        let (row, secrets) = row(api, true);
        let r = request_of(&ask("{}"), &row, &secrets).expect("a request");
        assert_eq!(r.method, Method::Post);
        assert_eq!(r.url, format!("https://h.example/api/v1{path}"));
        assert_eq!((r.time, r.most), (ASK_TIME, MOST_REPLY));
        assert_eq!(header(&r, "authorization"), Some(format!("Bearer {KEY}").as_str()));
        assert_eq!(header(&r, "content-type"), Some("application/json"));
        assert_eq!(header(&r, "accept-encoding"), Some("identity"));
        assert!(header(&r, "user-agent").expect("ua").starts_with("wb/"));
        let version = header(&r, "anthropic-version");
        assert_eq!(version, (api == "messages").then_some("2026-10-21"));
    }
    assert_eq!(ASK_TIME.as_secs(), 600);
}

#[test]
fn a_row_with_no_secret_sends_no_key() {
    for api in BOTH {
        let (row, secrets) = row(api, false);
        let r = request_of(&ask("{}"), &row, &secrets).expect("a request");
        assert_eq!(header(&r, "authorization"), None);
        assert!(!format!("{r:?}").contains(KEY));
    }
}

#[test]
fn a_secret_that_is_not_bound_to_the_rows_origin_sends_nothing_and_is_no_reason_to_ask_another() {
    let (row, _) = row("chat", true);
    let fake = Fake {
        answer: Ok(response(200, "{}")),
        sent: RefCell::default(),
    };
    failed_with(
        perform(&fake, &ask("{}"), &row, &Secrets::default()),
        &["`best`", "nothing was sent"],
    );
    assert!(fake.sent.borrow().is_empty());
}

#[test]
fn an_ask_that_searches_is_not_offered_and_nothing_leaves() {
    for api in BOTH {
        let (row, secrets) = row(api, true);
        let ask = ask(r#"{"to": {"tier": "best", "search": true}}"#);
        let fake = Fake {
            answer: Ok(response(200, "{}")),
            sent: RefCell::default(),
        };
        assert_eq!(
            perform(&fake, &ask, &row, &secrets),
            Outcome::Refused(Stopped::NotOffered)
        );
        assert!(fake.sent.borrow().is_empty());
    }
}

/// The turns of the body, `system` aside, as `from: text`.
fn turns(api: &str, ask: &Value) -> Vec<String> {
    let body = sent_body(api, ask);
    let list = body.get("messages").and_then(Value::as_array).expect("messages");
    let text = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).expect("string").to_string();
    list.iter()
        .map(|m| format!("{}: {}", text(m, "role"), text(m, "content")))
        .filter(|t| !t.starts_with("system: "))
        .collect()
}

#[test]
fn neighbors_from_one_speaker_are_joined_and_a_list_from_the_assistant_is_led() {
    let messages = r#"{"system": "be brief", "messages": [
        {"from": "assistant", "text": "a1"}, {"from": "assistant", "text": "a2"},
        {"from": "user", "text": "u1"}, {"from": "user", "text": "u2"},
        {"from": "assistant", "text": "a3"}, {"from": "user", "text": "u3"}]}"#;
    let lead = format!("user: {LEFT_OUT}");
    for api in BOTH {
        assert_eq!(
            turns(api, &ask(messages)),
            [
                lead.as_str(),
                "assistant: a1\n\na2",
                "user: u1\n\nu2",
                "assistant: a3",
                "user: u3"
            ]
        );
        assert_eq!(turns(api, &ask("{}")), ["user: hi"]);
    }
}

#[test]
fn a_transport_that_sent_nothing_leaves_another_model_to_be_asked() {
    for api in BOTH {
        let not_sent = Err(Failure::NotSent("the host was not found".into()));
        let got = came(api, &ask("{}"), not_sent);
        assert_eq!(got, Outcome::Absent(Absent::NotSent("the host was not found".into())));
    }
}

#[test]
fn any_other_failure_of_the_transport_is_the_asks_own() {
    let lost = Err(Failure::Unknown("no answer in time".into()));
    failed_with(came("chat", &ask("{}"), lost), &["no answer in time"]);
    failed_with(came("chat", &ask("{}"), Err(Failure::TooLarge)), &["passed the most"]);
    let got = came("chat", &ask("{}"), Err(Failure::RequestTooLarge));
    assert_eq!(got, Outcome::Refused(Stopped::TooLarge));
    let mut long = response(200, "");
    long.body = vec![b' '; MOST_REPLY as usize + 1];
    failed_with(came("chat", &ask("{}"), Ok(long)), &["passed the most"]);
}

#[test]
fn each_status_has_its_outcome() {
    let secret_sentence = "Incorrect API key provided: sk-abc***xyz";
    for api in BOTH {
        let error = |code: &str| format!(r#"{{"type": "error", "error": {{{code}, "message": "{secret_sentence}"}}}}"#);
        let said = |status, body: &str| said(api, status, body);
        for body in [
            error(r#""type": "invalid_request_error", "code": "context_length_exceeded""#),
            error(r#""type": "exceed_context_size_error", "code": 400"#),
        ] {
            assert_eq!(said(400, &body), Outcome::Refused(Stopped::TooLarge), "{body}");
        }
        assert_eq!(said(413, "no"), Outcome::Refused(Stopped::TooLarge));
        assert_eq!(
            said(429, &error(r#""type": "rate_limit_error""#)),
            Outcome::Refused(Stopped::Limited)
        );
        for status in [401, 403] {
            failed_with(
                said(status, &error(r#""type": "authentication_error""#)),
                &["refused the key", "`best`"],
            );
        }
        let gone = said(404, &error(r#""code": "model_not_found""#));
        let Outcome::Absent(Absent::NoSuchModel(why)) = gone else {
            panic!("{gone:?}")
        };
        assert!(
            why.contains("no such model") && why.contains("`url`") && why.contains("`best`"),
            "{why}"
        );
        for (status, body, parts) in [
            (
                400,
                error(r#""type": "invalid_request_error", "code": null"#),
                vec!["400", "invalid_request_error"],
            ),
            (
                402,
                error(r#""code": "insufficient_quota", "type": "x""#),
                vec!["402", "insufficient_quota"],
            ),
            (
                500,
                error(r#""code": 500, "type": "api_error""#),
                vec!["500", "api_error"],
            ),
            (
                529,
                error(r#""type": "overloaded_error""#),
                vec!["529", "overloaded_error"],
            ),
            (307, String::new(), vec!["307"]),
            (201, "{}".into(), vec!["201"]),
            (502, "<html>".into(), vec!["502"]),
            (503, r#"{"error": "Model is loading, wait"}"#.into(), vec!["503"]),
            (422, r#"{"detail": [{"msg": "bad"}]}"#.into(), vec!["422"]),
        ] {
            let got = said(status, &body);
            let Outcome::Failed(why) = &got else { panic!("{got:?}") };
            assert!(
                !why.contains("sk-abc") && !why.contains("loading") && !why.contains("bad"),
                "{why}"
            );
            failed_with(got, &parts);
        }
    }
}

#[test]
fn only_a_short_word_is_repeated_as_a_code() {
    for code in [
        r#""Not A Code""#.to_string(),
        format!(r#""{}""#, "a".repeat(65)),
        r#""sk-abc""#.into(),
        "1e999".into(),
        r#"{"deep": 1}"#.into(),
    ] {
        let got = said("chat", 500, &format!(r#"{{"error": {{"code": {code}}}}}"#));
        assert_eq!(
            got,
            Outcome::Failed("the provider answered with status 500".into()),
            "{code}"
        );
    }
}

#[test]
fn a_reply_that_does_not_read_is_failed_in_the_kits_words() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    for api in BOTH {
        for body in ["", "{", "[]", "7", "null", "\"text\"", "{}", &deep] {
            failed_with(said(api, 200, body), &["did not read"]);
        }
        let mut latin1 = response(200, "");
        latin1.body = b"{\"a\": \"\xe9\"}".to_vec();
        failed_with(came(api, &ask("{}"), Ok(latin1)), &["did not read"]);
    }
}

/// A reply of `api` whose answer is `text`, escaped as it stands, from `model`.
fn answer_body(api: &str, text: &str, model: &str) -> String {
    match api {
        "chat" => format!(
            r#"{{"model": {model}, "choices": [{{"message": {{"content": "{text}"}}, "finish_reason": "stop"}}]}}"#
        ),
        _ => format!(
            r#"{{"model": {model}, "content": [{{"type": "text", "text": "{text}"}}], "stop_reason": "end_turn"}}"#
        ),
    }
}

#[test]
fn a_reply_that_holds_a_key_is_failed_and_nothing_of_it_is_kept() {
    let echo = |mut r: Response, part: usize| {
        match part {
            0 => r.head.extend_from_slice(KEY.as_bytes()),
            1 => r.headers.push(("x".into(), KEY.into())),
            _ => {}
        }
        r
    };
    // the last reads as the key only once its JSON is read
    let escaped = format!("\\u006b{}", &KEY[1..]);
    for api in BOTH {
        for (status, body, part) in [
            (200, answer_body(api, "ok", "\"m\""), 0),
            (200, answer_body(api, "ok", "\"m\""), 1),
            (200, answer_body(api, KEY, "\"m\""), 2),
            (401, format!("bad key {KEY}"), 2),
            (404, format!("no model for {KEY}"), 2),
            (200, answer_body(api, &escaped, "\"m\""), 2),
            (200, answer_body(api, "ok", &format!("\"{escaped}\"")), 2),
        ] {
            let got = came(api, &ask("{}"), Ok(echo(response(status, &body), part)));
            assert_eq!(got, Outcome::Failed("the response held the secret".into()), "{body}");
        }
    }
}

#[test]
fn an_encoded_reply_to_a_request_with_a_key_is_failed() {
    for api in BOTH {
        let mut r = response(200, &answer_body(api, "ok", "\"m\""));
        r.headers.push(("content-encoding".into(), "gzip".into()));
        failed_with(came(api, &ask("{}"), Ok(r.clone())), &["encoded"]);
        // with no key sent there is nothing to search for
        let (row, secrets) = row(api, false);
        let fake = Fake {
            answer: Ok(r),
            sent: RefCell::default(),
        };
        let got = perform(&fake, &ask("{}"), &row, &secrets);
        assert!(matches!(got, Outcome::Answered(_)), "{got:?}");
    }
}

#[test]
fn an_answer_says_the_tier_asked_the_name_the_provider_gives_and_the_json_value() {
    for api in BOTH {
        let ask = ask(r#"{"to": {"tier": "fast", "search": false}, "format": "json"}"#);
        let body = answer_body(api, r#"Here: {\"a\": 1} there."#, "\"m-1-2026\"");
        let Outcome::Answered(a) = came(api, &ask, Ok(response(200, &body))) else {
            panic!("no answer")
        };
        assert_eq!(
            (a.tier, a.model.as_str(), a.text.as_str()),
            (Tier::Fast, "m-1-2026", r#"{"a": 1}"#)
        );
        for name in [
            "7",
            "null",
            "\"a model that says a lot\"",
            &format!("\"{}\"", "x".repeat(201)),
        ] {
            let got = said(api, 200, &answer_body(api, "ok", name));
            let Outcome::Answered(a) = got else { panic!("{got:?}") };
            assert_eq!(a.model, "", "{name}");
        }
    }
}

#[test]
fn a_key_that_reads_as_a_short_code_only_once_its_json_is_read_is_not_repeated() {
    const WORD: &str = "key_0123456789";
    let (row, _) = row("chat", true);
    let s = read_settings(r#"{"secrets": {"a_key": {"origin": "https://h.example", "env": "V"}}}"#).expect("settings");
    let secrets = bind_models(&s.secrets, &[&row], &|_| Some(WORD.to_string())).expect("bound");
    for status in [200, 404, 500] {
        let fake = Fake {
            answer: Ok(response(
                status,
                &format!(r#"{{"error": {{"code": "\u006b{}"}}}}"#, &WORD[1..]),
            )),
            sent: RefCell::default(),
        };
        let got = perform(&fake, &ask("{}"), &row, &secrets);
        assert_eq!(got, Outcome::Failed("the response held the secret".into()), "{status}");
    }
}
