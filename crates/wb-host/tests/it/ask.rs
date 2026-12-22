//! HOST.md `[host.model]`, `[host.ask]`: whether an ask may go, the size limit, the JSON rule, and what a model is in a
//! card's words. Every refusal sits beside the case that must still work.

use wb_base::Value;
use wb_host::ask::{Answer, MOST_TEXT, Source, Stop, Tier, json_reply, problem, reply_text};
use wb_host::{Capability, CapabilitySet, Offers, Place, scope_texts, scopes};

fn json(text: &str) -> Value {
    wb_base::parse(text).expect("json")
}

const FAST: &str = r#"{"tier": "fast", "search": false}"#;
const BEST_SEARCH: &str = r#"{"tier": "best", "search": true}"#;
const ENDPOINT: &str = r#"{"origin": "https://a.example", "auth": "none"}"#;

fn list() -> Vec<Value> {
    vec![json(FAST), json(BEST_SEARCH), json(ENDPOINT)]
}

fn message(from: &str, text: &str) -> Value {
    Value::object([("from", Value::string(from)), ("text", Value::string(text))])
}

fn ask(to: &str, system: &str, messages: Vec<Value>) -> Value {
    Value::object([
        ("to", json(to)),
        ("system", Value::string(system)),
        ("messages", Value::Array(messages)),
        ("format", Value::string("text")),
        ("tag", Value::string("")),
    ])
}

fn failed(r: &Value) -> String {
    match problem(r, &list()) {
        Some(Stop::Failed(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_ask_of_a_listed_model_with_a_last_user_message_may_go() {
    for to in [FAST, BEST_SEARCH] {
        assert_eq!(problem(&ask(to, "", vec![message("user", "hi")]), &list()), None);
    }
    let turns = vec![message("user", "a"), message("assistant", "b"), message("user", "c")];
    assert_eq!(problem(&ask(FAST, "be brief", turns), &list()), None);
}

#[test]
fn a_model_the_run_did_not_open_with_is_refused_higher_tier_and_search_alike() {
    for to in [
        r#"{"tier": "best", "search": false}"#,
        r#"{"tier": "balanced", "search": false}"#,
        r#"{"tier": "fast", "search": true}"#,
    ] {
        let why = failed(&ask(to, "", vec![message("user", "hi")]));
        assert!(why.contains("`to` is none of the models"), "{why}");
    }
}

#[test]
fn no_messages_a_last_message_not_from_the_user_and_an_empty_one_are_failed() {
    assert!(failed(&ask(FAST, "s", vec![])).contains("no messages"));
    assert!(failed(&ask(FAST, "", vec![message("user", "a"), message("assistant", "b")])).contains("from `.user`"));
    assert!(failed(&ask(FAST, "", vec![message("user", ""), message("user", "b")])).contains("empty"));
    assert!(failed(&ask(FAST, "", vec![message("user", "")])).contains("empty"));
}

#[test]
fn a_message_of_only_white_space_is_empty() {
    for blank in [" ", "\n\t ", "\u{a0}"] {
        assert!(
            failed(&ask(FAST, "", vec![message("user", blank)])).contains("empty"),
            "{blank:?}"
        );
    }
    assert_eq!(problem(&ask(FAST, "", vec![message("user", " a ")]), &list()), None);
}

#[test]
fn a_fence_inside_the_value_or_holding_a_fragment_after_it_is_not_the_value() {
    for (reply, text) in [
        (
            r#"Here: {"label": "set ```true``` to pay"}"#,
            r#"{"label": "set ```true``` to pay"}"#,
        ),
        (r#"[1, "```2```"] ok"#, r#"[1, "```2```"]"#),
        ("{\"a\": 1}\nFor example: ```true```", "{\"a\": 1}"),
        ("It is {\"a\": 1}.\n```\n\"b\"\n```", "{\"a\": 1}"),
        // the fence holds the value, brackets in its string and all
        ("```\n\"see [1] there\"\n```", "\"see [1] there\""),
        ("set {x}:\n```json\n{\"a\": 1}\n```\nnot [y", "{\"a\": 1}"),
    ] {
        assert_eq!(json_reply(reply), text, "{reply:?}");
    }
}

#[test]
fn more_than_the_most_text_in_all_is_too_large_and_that_much_is_not() {
    let half = "x".repeat(MOST_TEXT / 2);
    let fits = ask(FAST, &half, vec![message("user", &half)]);
    assert_eq!(problem(&fits, &list()), None);
    let past = ask(FAST, &half, vec![message("user", &half), message("user", "x")]);
    assert_eq!(problem(&past, &list()), Some(Stop::TooLarge));
}

#[test]
fn a_json_reply_is_the_value_the_reply_holds() {
    for (reply, text) in [
        (r#"{"a": 1}"#, r#"{"a": 1}"#),
        ("  [1, 2]\n", "[1, 2]"),
        ("42", "42"),
        ("Here:\n```json\n{\"a\": 1}\n```\nDone.", "{\"a\": 1}"),
        ("```\n[true]\n```", "[true]"),
        (r#"The label is {"label": "bill"}, I think."#, r#"{"label": "bill"}"#),
        ("Items: [1, {\"b\": 2}] ok", "[1, {\"b\": 2}]"),
    ] {
        assert_eq!(json_reply(reply), text, "{reply:?}");
    }
}

#[test]
fn a_reply_with_no_json_value_comes_as_it_is() {
    for reply in [
        "no idea",
        "",
        "{\"a\": [1, 2]",
        "{a: 1}",
        "[{\"a\":1},{\"b\"",
        "{\"a\":1} or {\"b\":2}",
        "```\nnot json\n```",
        "set {x} and [y]",
    ] {
        assert_eq!(json_reply(reply), reply, "{reply:?}");
    }
}

#[test]
fn the_json_rule_is_for_an_ask_that_wants_json() {
    let mut r = ask(FAST, "", vec![message("user", "hi")]);
    let reply = "ok: {\"a\": 1}";
    assert_eq!(reply_text(&r, reply), reply);
    if let Value::Object(o) = &mut r {
        o.insert("format".to_string(), Value::string("json"));
    }
    assert_eq!(reply_text(&r, reply), "{\"a\": 1}");
}

#[test]
fn an_answer_reads_back_as_it_was_written() {
    let full = Answer {
        text: "t".into(),
        truncated: true,
        tier: Tier::Fast,
        model: "m".into(),
        tokens_in: Some(3),
        tokens_out: Some(4),
        sources: vec![Source {
            title: "T".into(),
            url: "u".into(),
        }],
    };
    assert_eq!(Answer::from_json(&full.to_json()), Some(full));
    let bare = Answer::new("x".into(), false, Tier::Best);
    assert_eq!(Answer::from_json(&bare.to_json()), Some(bare));
}

#[test]
fn a_card_names_each_model_by_its_tier_and_whether_it_searches() {
    let mut all = list();
    all.push(json(FAST));
    let texts: Vec<String> = scope_texts(&all)
        .into_iter()
        .map(|(cap, s)| format!("{} {s}", cap.id()))
        .collect();
    assert_eq!(
        texts,
        [
            "host.net.call https://a.example",
            "host.model best with search",
            "host.model fast",
        ]
    );
    // a model is no origin
    assert_eq!(scopes(&all).len(), 1);
}

#[test]
fn a_model_is_offered_headless_and_in_an_artifact_and_prints_once_a_scope() {
    let set: CapabilitySet = [Capability::Model].into_iter().collect();
    assert_eq!(Capability::Model.id(), "host.model");
    assert_eq!(Capability::parse("host.model"), Some(Capability::Model));
    assert_eq!(
        set.uses_line_scoped(&scope_texts(&list())),
        "uses: host.model best with search, host.model fast"
    );
    assert_eq!(set.uses_line(), "uses: host.model");
    for place in [Place::Headless, Place::Artifact] {
        assert!(Offers::new(place).decide(&set).anyway.is_empty(), "{place:?}");
    }
    assert_eq!(Offers::new(Place::Page).decide(&set).anyway, [Capability::Model]);
}
