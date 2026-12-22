//! HOST.md `[host.tool]`, `[host.invoke]`: what a `Tool` constant may be, whether a call may go, what its input is and
//! what its result holds.

use wb_base::{Value, canonical, parse};
use wb_host::ask::Stop;
use wb_host::tool::{self, ToolEffect, ToolResult};
use wb_host::{Capability, CapabilitySet, Destination, Offers, Place, scope_texts, writes};

fn json(text: &str) -> Value {
    parse(text).expect("JSON")
}

fn to(server: &str, name: &str, effect: &str) -> Value {
    Value::object([
        ("server", Value::string(server)),
        ("name", Value::string(name)),
        ("effect", Value::string(effect)),
    ])
}

fn invoke(tool: Value, input: &str) -> Value {
    Value::object([
        ("to", tool),
        ("input", Value::string(input)),
        ("tag", Value::string("")),
    ])
}

fn filer() -> Value {
    to("<server>", "file_item", "writes")
}

fn finder() -> Value {
    to("<server>", "find.items-2", "reads")
}

#[test]
fn a_destination_says_which_kind_it_is() {
    for (text, kind) in [
        (
            r#"{"origin": "https://a.example", "auth": "none"}"#,
            Destination::Endpoint,
        ),
        (r#"{"tier": "fast", "search": false}"#, Destination::Model),
        (
            r#"{"server": "<server>", "name": "x", "effect": "reads"}"#,
            Destination::Tool,
        ),
    ] {
        assert_eq!(Destination::of(&json(text)), Some(kind), "{text}");
    }
    assert_eq!(Destination::of(&json("{}")), None);
    assert_eq!(Destination::of(&Value::Null), None);
}

#[test]
fn a_tool_constant_is_judged_by_its_server_its_name_and_its_limit() {
    let long = "s".repeat(100);
    let name = "n".repeat(128);
    for (server, tool) in [
        ("<server>", "a"),
        (long.as_str(), name.as_str()),
        ("Two words é", "a_B-9.c"),
    ] {
        assert_eq!(tool::tool_problem(&to(server, tool, "reads")), None, "{server} {tool}");
    }
    for server in ["", " x", "x ", "\u{a0}x", "a\nb", "a\u{7f}", &"s".repeat(101)] {
        let why = tool::tool_problem(&to(server, "a", "writes")).expect(server);
        assert!(why.contains("`server`"), "{why}");
    }
    for name in ["", "a b", "a/b", "é", "a:b", &"n".repeat(129)] {
        let why = tool::tool_problem(&to("<server>", name, "writes")).expect(name);
        assert!(why.contains("`name`"), "{why}");
    }
    let limited = |n: u32| {
        json(&format!(
            r#"{{"server": "s", "name": "a", "limit": {{"perDay": {n}}}}}"#
        ))
    };
    assert_eq!(tool::tool_problem(&limited(1)), None);
    assert!(tool::tool_problem(&limited(0)).is_some());
}

#[test]
fn anything_but_reads_is_a_write() {
    assert_eq!(ToolEffect::of(&finder()), ToolEffect::Reads);
    for effect in ["writes", "read", "", "Reads"] {
        assert_eq!(ToolEffect::of(&to("s", "a", effect)), ToolEffect::Writes, "{effect}");
        assert!(writes(&invoke(to("s", "a", effect), "{}")), "{effect}");
    }
    assert!(writes(&invoke(json(r#"{"server": "s", "name": "a"}"#), "{}")));
    assert!(!writes(&invoke(finder(), "{}")));
    // a request of a kind not known here changes something
    assert!(writes(&json(r#"{"to": {"what": 1}}"#)));
}

#[test]
fn a_call_goes_only_to_a_tool_on_the_run_s_list() {
    let list = [filer(), finder()];
    assert_eq!(tool::problem(&invoke(filer(), "{}"), &list), None);
    for other in [
        to("<server>", "find.items-2", "writes"),
        to("<server>", "file_item", "reads"),
        to("<other>", "file_item", "writes"),
        to("<server>", "drop_all", "writes"),
    ] {
        let Some(Stop::Failed(why)) = tool::problem(&invoke(other, "{}"), &list) else {
            panic!("a tool that is on no list");
        };
        assert!(why.contains("none of the tools this run may call"), "{why}");
        assert!(!why.contains("drop_all") && !why.contains("<other>"), "{why}");
    }
    let bad = to(" s", "a", "writes");
    let Some(Stop::Failed(why)) = tool::problem(&invoke(bad.clone(), "{}"), &[bad]) else {
        panic!("a tool no Program may hold");
    };
    assert!(why.contains("refused"), "{why}");
}

fn failed(input: &str) -> String {
    match tool::problem(&invoke(filer(), input), &[filer()]) {
        Some(Stop::Failed(why)) => why,
        other => panic!("{input}: {other:?}"),
    }
}

#[test]
fn input_is_one_json_object_written_again_as_the_same_value() {
    for (input, sent) in [
        ("{}", "{}"),
        (
            " {\"b\": 1.50, \"a\": [1e2, -0, 0.1, \"9007199254740993\", null, true]} ",
            r#"{"a":[100,-0,0.1,"9007199254740993",null,true],"b":1.5}"#,
        ),
        (
            r#"{"id": 9007199254740992, "big": 1e21, "small": 1.5e-7, "zero": 0.000e99999999999999999999}"#,
            r#"{"big":1e+21,"id":9007199254740992,"small":1.5e-7,"zero":0}"#,
        ),
        (
            r#"{"text": "1e400 12345678901234567890 NaN \" -Infinity"}"#,
            r#"{"text":"1e400 12345678901234567890 NaN \" -Infinity"}"#,
        ),
    ] {
        assert_eq!(tool::problem(&invoke(filer(), input), &[filer()]), None, "{input}");
        let value = tool::input(&invoke(filer(), input)).expect(input);
        assert_eq!(canonical(&value), sent, "{input}");
    }
}

#[test]
fn input_that_is_no_object_or_would_not_be_sent_as_written_is_failed() {
    for input in ["", "[]", "1", "\"{}\"", "null", "{", "{} {}", "{'a': 1}", "{\"a\": 1,}"] {
        assert!(failed(input).contains("one JSON object"), "{input}: {}", failed(input));
    }
    for input in [
        r#"{"a": 1, "a": 2}"#,
        r#"{"o": [{"k": 1, "k": 1}]}"#,
        r#"{"a": 1, "\u0061": 2}"#,
    ] {
        let why = failed(input);
        assert!(why.contains("a key twice"), "{input}: {why}");
    }
    for input in [
        r#"{"id": 12345678901234567890}"#,
        r#"{"id": 9007199254740993}"#,
        r#"{"x": 0.1000000000000000000001}"#,
        r#"{"x": 1e400}"#,
        r#"{"x": -1e400}"#,
        r#"{"x": 1e-400}"#,
        r#"{"x": [NaN]}"#,
        r#"{"x": Infinity}"#,
        r#"{"x": -Infinity}"#,
        r#"{"a": "\"", "x": 12345678901234567890}"#,
    ] {
        let why = failed(input);
        assert!(why.contains("a number"), "{input}: {why}");
        assert!(!why.contains("12345"), "{why}");
    }
}

#[test]
fn input_past_256_kib_is_too_large() {
    let of = |n: usize| format!("{{\"a\":\"{}\"}}", "x".repeat(n - 8));
    assert_eq!(of(tool::MOST_INPUT).len(), tool::MOST_INPUT);
    assert_eq!(tool::problem(&invoke(filer(), &of(tool::MOST_INPUT)), &[filer()]), None);
    assert_eq!(
        tool::problem(&invoke(filer(), &of(tool::MOST_INPUT + 1)), &[filer()]),
        Some(Stop::TooLarge)
    );
}

#[test]
fn a_result_keeps_64_texts_and_counts_the_rest() {
    let texts: Vec<String> = (0..70).map(|i| i.to_string()).collect();
    let result = ToolResult::new(texts, 2);
    assert_eq!((result.texts.len(), result.left), (64, 8));
    assert_eq!(result.texts[63], "63");
    assert_eq!(ToolResult::from_json(&result.to_json()), Some(result));
    let empty = ToolResult::new(Vec::new(), 0);
    assert_eq!(canonical(&empty.to_json()), r#"{"left":0,"texts":[]}"#);
    assert_eq!(ToolResult::from_json(&json(r#"{"texts": []}"#)), Some(empty));
    assert_eq!(ToolResult::from_json(&json(r#"{"texts": [1]}"#)), None);
}

#[test]
fn a_card_names_each_tool_its_effect_and_its_limit() {
    let limited = json(r#"{"server": "<server>", "name": "find", "effect": "reads", "limit": {"perHour": 2}}"#);
    let list = [limited.clone(), filer(), limited, to(" bad", "x", "writes")];
    let texts: Vec<String> = scope_texts(&list).into_iter().map(|(_, t)| t).collect();
    assert_eq!(
        texts,
        [
            "<server>/file_item that writes",
            "<server>/find that reads, at most 2 an hour"
        ]
    );
    assert!(scope_texts(&list).iter().all(|(c, _)| *c == Capability::Tool));
    assert_eq!(Capability::Tool.id(), "host.tool");
    assert_eq!(Capability::parse("host.tool"), Some(Capability::Tool));
    let set: CapabilitySet = [Capability::Tool].into_iter().collect();
    assert_eq!(set.uses_line(), "uses: host.tool");
    // a plain page has nothing to call with
    for place in [Place::Artifact, Place::Headless] {
        assert!(Offers::new(place).decide(&set).anyway.is_empty());
    }
    assert_eq!(Offers::new(Place::Page).decide(&set).anyway, [Capability::Tool]);
}
