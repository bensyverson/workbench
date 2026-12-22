//! The conversation over lines: the probe, the listing and a call, told what came in.

use wb_base::{Value, canonical, parse};
use wb_host::Stopped;
use wb_host::caller::{Listing, Reply};
use wb_host::mcp::{Call, Came, Echoes, MOST_PAGES, OpenError, Opened, Opening, Step, Talk};
use wb_host::secrets::Secrets;
use wb_host::tool::ToolEffect::{self, Reads, Writes};

const KEY: &str = "sk-canary/0123456789";

pub(crate) fn echoes() -> Echoes {
    Echoes::new(Secrets::default(), vec![KEY.to_string()])
}

fn value(text: &str) -> Value {
    parse(text).unwrap_or_else(|e| panic!("not JSON: {text}: {e:?}"))
}

fn id_of(line: &str) -> String {
    value(line).get("id").map(canonical).expect("an id")
}

fn method(line: &str) -> String {
    let message = value(line);
    message.get("method").and_then(Value::as_str).unwrap_or("").to_string()
}

fn result(id: &str, result: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#)
}

fn error(id: &str, code: i32) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":{code},"message":"SERVER WORDS"}}}}"#)
}

const DISCOVERED: &str = r#"{"resultType":"complete","supportedVersions":["2026-07-28"]}"#;
const INITIALIZED: &str = r#"{"protocolVersion":"2025-06-18"}"#;
const TOOLS: &str = r#"{"tools":[
    {"name":"read","annotations":{"readOnlyHint":true}},
    {"name":"write","annotations":{"readOnlyHint":false}},
    {"name":"plain","annotations":{"readOnlyHint":"true"}},
    {"name":"twice","annotations":{"readOnlyHint":true}},
    {"name":"twice"},
    {"name":"no good"},
    {"name":7}]}"#;

fn send<T>(steps: Vec<Step<T>>) -> String {
    match steps.as_slice() {
        [Step::Send(line)] => line.clone(),
        other => panic!("not one line to send: {} steps", other.len()),
    }
}

fn line<T: Talk>(talk: &mut T, text: &str) -> Vec<Step<T::Done>> {
    talk.feed(Came::Line(text.as_bytes()))
}

fn done<T>(steps: Vec<Step<T>>) -> T {
    match steps.into_iter().next() {
        Some(Step::Done(done)) => done,
        _ => panic!("not done"),
    }
}

fn why(end: Result<Opened, OpenError>) -> String {
    match end {
        Err(OpenError::Server(why)) => why,
        Err(other) => panic!("not the server: {other:?}"),
        Ok(_) => panic!("opened"),
    }
}

/// Opens a modern server that lists `tools`.
fn opened(echoes: &Echoes, tools: &str) -> Opened {
    let (mut opening, discover) = Opening::new("tracker", echoes);
    let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
    done(line(&mut opening, &result(&id_of(&list), tools))).expect("opens")
}

fn legacy(echoes: &Echoes) -> Opened {
    let (mut opening, discover) = Opening::new("tracker", echoes);
    let init = send(line(&mut opening, &error(&id_of(&discover), -32601)));
    let steps = line(&mut opening, &result(&id_of(&init), INITIALIZED));
    let [Step::Send(_), Step::Send(list)] = steps.as_slice() else {
        panic!("not initialized then listed");
    };
    done(line(&mut opening, &result(&id_of(list), TOOLS))).expect("opens")
}

fn invoke(tool: &str, input: &str) -> Value {
    let to = Value::object([("server", Value::string("tracker")), ("name", Value::string(tool))]);
    Value::object([("to", to), ("input", Value::string(input))])
}

fn call<'a>(opened: &mut Opened, echoes: &'a Echoes, effect: ToolEffect) -> (Call<'a>, String) {
    match opened.call(&invoke("read", r#"{"a":1}"#), effect, echoes) {
        Ok(call) => call,
        Err(reply) => panic!("not sent: {reply:?}"),
    }
}

/// What a call of effect `effect` comes to, when `said` answers it with `{id}` for its id.
fn replied(effect: ToolEffect, said: &str) -> Reply {
    let echoes = echoes();
    let mut server = opened(&echoes, TOOLS);
    let (mut call, sent) = call(&mut server, &echoes, effect);
    done(line(&mut call, &said.replace("{id}", &id_of(&sent))))
}

fn failed(why: &str) -> Reply {
    Reply::Failed(why.to_string())
}

#[test]
fn a_discovered_server_is_modern_and_says_who_asks() {
    let echoes = echoes();
    let (_, discover) = Opening::new("tracker", &echoes);
    assert_eq!(method(&discover), "server/discover");
    let meta = value(&discover);
    let meta = meta.get("params").and_then(|p| p.get("_meta")).expect("_meta");
    let version = meta.get("io.modelcontextprotocol/protocolVersion");
    assert_eq!(version.and_then(Value::as_str), Some("2026-07-28"));
    assert!(meta.get("io.modelcontextprotocol/clientCapabilities").is_some());
    let mut server = opened(&echoes, TOOLS);
    let (_, sent) = call(&mut server, &echoes, Reads);
    assert!(sent.contains("io.modelcontextprotocol/protocolVersion"), "{sent}");
    assert!(!sent.contains('\n'));
}

#[test]
fn any_other_error_or_silence_at_the_probe_means_legacy() {
    let echoes = echoes();
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    assert_eq!(
        method(&send(line(&mut opening, &error(&id_of(&discover), -32602)))),
        "initialize"
    );
    // a result that is none of a discovery's says nothing of the kind
    for odd in ["{}", r#"{"supportedVersions":"2026-07-28"}"#, "null"] {
        let (mut opening, discover) = Opening::new("tracker", &echoes);
        let sent = send(line(&mut opening, &result(&id_of(&discover), odd)));
        assert_eq!(method(&sent), "initialize", "{odd}");
    }
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let newer = result(&id_of(&discover), r#"{"supportedVersions":["2027-01-01"]}"#);
    why(done(line(&mut opening, &newer)));
    let (mut opening, _) = Opening::new("tracker", &echoes);
    assert_eq!(method(&send(opening.feed(Came::ProbeOver))), "initialize");
    assert!(opening.feed(Came::ProbeOver).is_empty());
    let mut server = legacy(&echoes);
    let (_, sent) = call(&mut server, &echoes, Reads);
    assert!(!sent.contains("_meta"), "{sent}");
}

#[test]
fn an_error_of_the_modern_kind_means_modern() {
    let echoes = echoes();
    for code in [-32020, -32021] {
        let (mut opening, discover) = Opening::new("tracker", &echoes);
        assert_eq!(
            method(&send(line(&mut opening, &error(&id_of(&discover), code)))),
            "tools/list"
        );
    }
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let unsupported = format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32022,"data":{{"supported":["2027-01-01"]}}}}}}"#,
        id_of(&discover)
    );
    why(done(line(&mut opening, &unsupported)));
}

#[test]
fn a_late_answer_to_the_probe_decides_modern() {
    let echoes = echoes();
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let init = send(opening.feed(Came::ProbeOver));
    let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
    assert_eq!(method(&list), "tools/list");
    assert!(line(&mut opening, &error(&id_of(&init), -32601)).is_empty());
}

#[test]
fn a_slow_server_that_refuses_initialize_first_is_waited_for() {
    let echoes = echoes();
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let init = send(opening.feed(Came::ProbeOver));
    assert!(line(&mut opening, &error(&id_of(&init), -32601)).is_empty());
    let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
    assert_eq!(method(&list), "tools/list");
}

#[test]
fn a_process_that_ends_at_the_probe_starts_once_more_with_initialize_alone() {
    let echoes = echoes();
    let (mut opening, _) = Opening::new("tracker", &echoes);
    let steps = opening.feed(Came::Ended);
    let [Step::Restart, Step::Send(init)] = steps.as_slice() else {
        panic!("not started again");
    };
    assert_eq!(method(init), "initialize");
    why(done(opening.feed(Came::Ended)));
}

#[test]
fn a_legacy_version_the_client_does_not_speak_refuses_the_server() {
    let echoes = echoes();
    for version in ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"] {
        let (mut opening, discover) = Opening::new("tracker", &echoes);
        let init = send(line(&mut opening, &error(&id_of(&discover), -32601)));
        let said = result(&id_of(&init), &format!(r#"{{"protocolVersion":"{version}"}}"#));
        let steps = line(&mut opening, &said);
        match version {
            "2024-11-05" => assert!(why(done(steps)).contains("version")),
            _ => assert_eq!(steps.len(), 2, "{version}"),
        }
    }
}

#[test]
fn lines_that_are_no_message_of_ours_are_passed_over() {
    let echoes = echoes();
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    for noise in [
        "listening on port 80",
        "",
        "{",
        r#"{"id":1}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/message"}"#,
        &result("999", DISCOVERED),
        &result(&format!("\"{}\"", id_of(&discover)), DISCOVERED),
    ] {
        assert!(line(&mut opening, noise).is_empty(), "{noise}");
    }
}

#[test]
fn the_listing_says_what_each_tool_says_of_itself() {
    let echoes = echoes();
    let server = opened(&echoes, TOOLS);
    assert_eq!(server.listing("read"), Some(Listing::ReadsOnly));
    assert_eq!(server.listing("write"), Some(Listing::SaysOtherwise));
    assert_eq!(server.listing("plain"), Some(Listing::Silent));
    // listed twice and vouched for once proves nothing
    assert_eq!(server.listing("twice"), Some(Listing::Silent));
    assert_eq!(server.listing("absent"), None);
    assert_eq!(server.listing("no good"), None);
    assert_eq!(server.names(), ["plain", "read", "twice", "write"]);
}

/// Feeds pages of an empty listing, each with the cursor `next` makes, until the start ends.
fn pages(next: impl Fn(usize) -> String) -> (usize, String) {
    let echoes = echoes();
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let mut sent = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
    for page in 1.. {
        let said = format!(r#"{{"tools":[],"nextCursor":{}}}"#, next(page));
        match line(&mut opening, &result(&id_of(&sent), &said)).into_iter().next() {
            Some(Step::Send(next)) => sent = next,
            Some(Step::Done(end)) => return (page, why(end)),
            _ => panic!("neither"),
        }
        assert!(page <= MOST_PAGES, "no end");
    }
    unreachable!()
}

#[test]
fn a_listing_has_a_most_of_pages_and_bytes_and_no_cursor_twice() {
    let (read, why) = pages(|n| format!("\"{n}\""));
    assert_eq!(read, MOST_PAGES);
    assert!(why.contains("pages"), "{why}");
    // the empty string is a cursor like any other
    let (read, why) = pages(|_| "\"\"".to_string());
    assert_eq!(read, 2, "{why}");
    let long = "y".repeat(1 << 20);
    let (read, why) = pages(|n| format!("\"{n}{long}\""));
    assert_eq!(read, 4, "{why}");
    let (read, _) = pages(|_| "7".to_string());
    assert_eq!(read, 1);
}

#[test]
fn a_start_that_cannot_finish_says_so_in_the_kits_words() {
    let echoes = echoes();
    for came in [Came::Late, Came::TooLong] {
        let (mut opening, _) = Opening::new("tracker", &echoes);
        assert!(why(done(opening.feed(came))).contains("tracker"));
    }
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
    let why = why(done(line(&mut opening, &error(&id_of(&list), -32000))));
    assert!(why.contains("-32000") && !why.contains("SERVER WORDS"), "{why}");
}

#[test]
fn a_key_in_the_listing_stops_the_start() {
    let echoes = echoes();
    let escaped = KEY.replace('/', "\\/");
    for said in [KEY, &escaped] {
        let (mut opening, discover) = Opening::new("tracker", &echoes);
        let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
        let tools = format!(r#"{{"tools":[{{"name":"a","description":"{said}"}}]}}"#);
        let why = why(done(line(&mut opening, &result(&id_of(&list), &tools))));
        assert!(why.contains("held the secret") && !why.contains("canary"), "{why}");
    }
}

#[test]
fn a_call_sends_the_judged_input_to_the_tool_it_names_under_a_new_id() {
    let echoes = echoes();
    let mut server = opened(&echoes, TOOLS);
    let written = server.call(&invoke("write", r#"{ "b": 2.50, "a": [true] }"#), Writes, &echoes);
    let Ok((_, first)) = written else {
        panic!("not sent");
    };
    let message = value(&first);
    let params = message.get("params").expect("params");
    assert_eq!(params.get("name").and_then(Value::as_str), Some("write"));
    assert_eq!(
        params.get("arguments").map(canonical).as_deref(),
        Some(r#"{"a":[true],"b":2.5}"#)
    );
    let (_, second) = call(&mut server, &echoes, Reads);
    assert_ne!(id_of(&first), id_of(&second));
}

#[test]
fn what_may_not_be_sent_is_not() {
    let echoes = echoes();
    let mut server = opened(&echoes, TOOLS);
    let mut reply = |request: Value| server.call(&request, Writes, &echoes).err().expect("not sent");
    assert_eq!(
        reply(invoke("absent", "{}")),
        failed("the server does not list this tool; nothing was sent")
    );
    let elsewhere = Value::object([
        (
            "to",
            Value::object([("server", Value::string("other")), ("name", Value::string("read"))]),
        ),
        ("input", Value::string("{}")),
    ]);
    assert_eq!(
        reply(elsewhere),
        failed("the call is for another server; nothing was sent")
    );
    for bad in ["[1]", r#"{"a":1,"a":2}"#, r#"{"id":12345678901234567890}"#, ""] {
        assert!(matches!(reply(invoke("read", bad)), Reply::Failed(_)), "{bad}");
    }
    let long = format!("{{\"a\":\"{}\"}}", "x".repeat(300_000));
    assert_eq!(reply(invoke("read", &long)), Reply::Refused(Stopped::TooLarge));
}

#[test]
fn a_result_is_done_and_the_tools_own_error_is_failed() {
    let ok = r#"{"jsonrpc":"2.0","id":{id},"result":{"content":[{"type":"text","text":"a"}]}}"#;
    for effect in [Reads, Writes] {
        assert!(matches!(replied(effect, ok), Reply::Answered(a) if a.texts == ["a"]));
        let bad =
            r#"{"jsonrpc":"2.0","id":{id},"result":{"isError":true,"content":[{"type":"text","text":"no box"}]}}"#;
        assert_eq!(replied(effect, bad), failed("the tool failed: no box"));
        let more = r#"{"jsonrpc":"2.0","id":{id},"result":{"resultType":"input_required","requestState":"s"}}"#;
        assert_eq!(
            replied(effect, more),
            failed("the tool wants input that this place cannot give")
        );
    }
}

#[test]
fn a_json_rpc_error_says_its_code_alone() {
    let said = &error("{id}", -32602);
    let why = "the server answered with the JSON-RPC error -32602";
    assert_eq!(replied(Reads, said), failed(why));
    assert_eq!(replied(Writes, said), failed(&format!("{why}; it may have been done")));
}

#[test]
fn a_reply_past_the_most_is_refused_for_a_read_and_may_have_been_done_for_a_write() {
    let big = format!(
        r#"{{"jsonrpc":"2.0","id":{{id}},"result":{{"content":[{{"type":"text","text":"{}"}}]}}}}"#,
        "x".repeat((1 << 20) + 1)
    );
    assert_eq!(replied(Reads, &big), Reply::Refused(Stopped::TooLarge));
    let why = "the reply passed the most this place takes; it may have been done";
    assert_eq!(replied(Writes, &big), failed(why));
    for (effect, expected) in [(Reads, Reply::Refused(Stopped::TooLarge)), (Writes, failed(why))] {
        let echoes = echoes();
        let mut server = opened(&echoes, TOOLS);
        let (mut call, _) = call(&mut server, &echoes, effect);
        assert_eq!(done(call.feed(Came::TooLong)), expected);
    }
}

#[test]
fn a_time_limit_an_end_and_an_unreadable_reply_may_have_done_a_write() {
    let unreadable = "the server's reply did not read";
    for said in [
        r#"{"jsonrpc":"2.0","id":{id},"result":{}}"#,
        r#"{"jsonrpc":"2.0","id":{id},"result":{"resultType":"later","content":[]}}"#,
        r#"{"jsonrpc":"2.0","id":{id}}"#,
    ] {
        assert_eq!(replied(Reads, said), failed(unreadable), "{said}");
        assert_eq!(
            replied(Writes, said),
            failed(&format!("{unreadable}; it may have been done"))
        );
    }
    let echoes = echoes();
    let mut server = opened(&echoes, TOOLS);
    let (mut late, sent) = call(&mut server, &echoes, Writes);
    let steps = late.feed(Came::Late);
    let [Step::Send(cancel), Step::Done(reply)] = steps.as_slice() else {
        panic!("not cancelled and ended");
    };
    assert_eq!(method(cancel), "notifications/cancelled");
    let cancelled = value(cancel)
        .get("params")
        .and_then(|p| p.get("requestId"))
        .map(canonical);
    assert_eq!(cancelled, Some(id_of(&sent)));
    assert_eq!(*reply, failed("no answer in time; it may have been done"));
    // and it has its one outcome
    assert!(late.feed(Came::Ended).is_empty());
    assert!(line(&mut late, &result(&id_of(&sent), r#"{"content":[]}"#)).is_empty());
    let (mut ended, _) = call(&mut server, &echoes, Writes);
    let why = "the server ended before it answered; it may have been done";
    assert_eq!(done(ended.feed(Came::Ended)), failed(why));
}

#[test]
fn a_key_in_a_reply_holds_it_raw_or_decoded() {
    let escaped = KEY.replace('/', "\\/");
    let spelled = KEY.replace('k', "\\u006b");
    for key in [KEY, &escaped, &spelled] {
        for said in [
            r#"{"content":[{"type":"text","text":"KEY"}]}"#,
            r#"{"content":[],"structuredContent":{"KEY":1}}"#,
            r#"{"isError":true,"content":[{"type":"text","text":"KEY"}]}"#,
        ] {
            let said = result("{id}", &said.replace("KEY", key));
            assert_eq!(replied(Reads, &said), failed("the response held the secret"), "{said}");
            let sent = "the response held the secret; it was sent";
            assert_eq!(replied(Writes, &said), failed(sent), "{said}");
        }
    }
}

#[test]
fn a_key_escaped_in_an_error_reply_holds_it_too() {
    let escaped = KEY.replace('/', "\\/");
    let said = format!(r#"{{"jsonrpc":"2.0","id":{{id}},"error":{{"code":-1,"message":"{escaped}"}}}}"#);
    assert_eq!(
        replied(Writes, &said),
        failed("the response held the secret; it was sent")
    );
    let echoes = echoes();
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let why_of_probe = why(done(line(&mut opening, &said.replace("{id}", &id_of(&discover)))));
    assert!(why_of_probe.contains("held the secret"), "{why_of_probe}");
    let (mut opening, discover) = Opening::new("tracker", &echoes);
    let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
    let why_of_list = why(done(line(&mut opening, &said.replace("{id}", &id_of(&list)))));
    assert!(why_of_list.contains("held the secret"), "{why_of_list}");
}

/// `JSON.stringify` writes a text cut inside a surrogate pair as one escape of the pair, which is JSON (RFC 8259).
#[test]
fn a_lone_surrogate_reads_as_the_replacement_character() {
    let echoes = echoes();
    let mut server = opened(&echoes, r#"{"tools":[{"name":"read","description":"cut \ud83d"}]}"#);
    let (mut call, sent) = call(&mut server, &echoes, Writes);
    let said = result(
        &id_of(&sent),
        r#"{"content":[{"type":"text","text":"a \ud83d b \udc00 c \ud83d\ude00 d \\ud83d e \ud83d\ud83d\ude00"}]}"#,
    );
    let reply = done(line(&mut call, &said));
    let Reply::Answered(answer) = reply else {
        panic!("not answered: {reply:?}");
    };
    let want = "a \u{fffd} b \u{fffd} c \u{1f600} d \\ud83d e \u{fffd}\u{1f600}";
    assert_eq!(answer.texts, [want]);
}

/// A line that starts a JSON-RPC message and is refused: a key twice, or nesting past the reader's limit.
fn broken(id: &str) -> [String; 2] {
    let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
    [
        format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"content":[],"a":1,"a":2}}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"content":[],"structuredContent":{deep}}}}}"#),
    ]
}

#[test]
fn a_message_that_does_not_read_ends_what_is_out_at_once() {
    for n in 0..2 {
        let why = "the server's reply did not read; it may have been done";
        assert_eq!(replied(Writes, &broken("{id}")[n]), failed(why));
        let echoes = echoes();
        let (mut opening, discover) = Opening::new("tracker", &echoes);
        let said = why_of(line(&mut opening, &broken(&id_of(&discover))[n]));
        assert!(said.contains("did not read"), "{said}");
        let (mut opening, discover) = Opening::new("tracker", &echoes);
        let list = send(line(&mut opening, &result(&id_of(&discover), DISCOVERED)));
        let said = why_of(line(&mut opening, &broken(&id_of(&list))[n]));
        assert!(said.contains("listing did not read"), "{said}");
    }
    // one that holds the key is said to
    let held = format!(r#"{{"jsonrpc":"2.0","a":"{KEY}","a":1}}"#);
    assert_eq!(replied(Reads, &held), failed("the response held the secret"));
}

#[test]
fn any_other_line_that_does_not_read_is_a_banner() {
    let echoes = echoes();
    let mut server = opened(&echoes, TOOLS);
    let (mut call, _) = call(&mut server, &echoes, Reads);
    for banner in [
        "listening on stdio {not json",
        r#"ready {"jsonrpc":"2.0""#,
        "{not json",
        r#"{"level":"info","msg":"a","msg":"b"}"#,
    ] {
        assert!(line(&mut call, banner).is_empty(), "{banner}");
    }
}

fn why_of(steps: Vec<Step<Result<Opened, OpenError>>>) -> String {
    why(done(steps))
}

#[test]
fn a_tool_that_needs_a_capability_the_client_lacks_wants_what_this_place_cannot_give() {
    let lacks = r#"{"jsonrpc":"2.0","id":{id},"error":{"code":-32021,"message":"SERVER WORDS"}}"#;
    let wants = "the tool wants input that this place cannot give";
    assert_eq!(replied(Reads, lacks), failed(wants));
    assert_eq!(
        replied(Writes, lacks),
        failed(&format!("{wants}; it may have been done"))
    );
}
