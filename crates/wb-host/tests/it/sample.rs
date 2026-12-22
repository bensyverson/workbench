//! What the artifact's `sample` is given for an `Ask`, and how what it says is read (bench/HOST.md `[host.ask]`).

use wb_base::{Value, canonical, parse};
use wb_host::ask::Tier;
use wb_host::asker::{Reply, model_asker};
use wb_host::{Place, Stopped};

fn request(extra: &str) -> Value {
    let base = r#"{"to":{"tier":"fast","search":false},"system":"","messages":[{"from":"user","text":"hi"}],"format":"text","tag":""}"#;
    let mut out = parse(base).unwrap();
    if let (Value::Object(into), Value::Object(from)) = (&mut out, parse(extra).unwrap()) {
        for (k, v) in from.iter() {
            into.insert(k.to_string(), v.clone());
        }
    }
    out
}

fn call(request: &Value, stored: bool) -> String {
    model_asker(Place::Artifact).expect("sample").call(request, stored)
}

fn read(request: &Value, reply: &str) -> Reply {
    model_asker(Place::Artifact).expect("sample").read(request, reply)
}

fn called(request: &Value, stored: bool) -> Value {
    parse(&call(request, stored)).expect("JSON")
}

fn turns(call: &Value) -> Vec<(String, String)> {
    let input = call.get("input").and_then(Value::as_array).expect("input");
    input
        .iter()
        .map(|t| {
            let text = |k| t.get(k).and_then(Value::as_str).expect("a string").to_owned();
            (text("role"), text("content"))
        })
        .collect()
}

fn user(text: &str) -> (String, String) {
    ("user".into(), text.into())
}

#[test]
fn a_plain_ask_is_one_user_turn_with_the_tier_and_a_stored_answer_refreshed() {
    let c = called(&request("{}"), false);
    assert_eq!(turns(&c), [user("hi")]);
    assert_eq!(
        canonical(c.get("options").unwrap()),
        r#"{"cache":{"gcTime":3600000,"refresh":true},"modelTier":"quick"}"#
    );
    assert_eq!(canonical(c.get("requires").unwrap()), "[]");
}

#[test]
fn each_tier_is_said_in_samples_words() {
    for (ours, theirs) in [("fast", "quick"), ("balanced", "default"), ("best", "complex")] {
        let r = request(&format!(r#"{{"to":{{"tier":"{ours}","search":false}}}}"#));
        let got = called(&r, false);
        let tier = got.get("options").and_then(|o| o.get("modelTier"));
        assert_eq!(tier.and_then(Value::as_str), Some(theirs));
    }
}

#[test]
fn an_equal_ask_made_before_takes_the_stored_answer() {
    let c = called(&request("{}"), true);
    let cache = c.get("options").and_then(|o| o.get("cache")).unwrap();
    assert_eq!(canonical(cache), r#"{"gcTime":3600000}"#);
}

#[test]
fn a_searching_model_asks_for_web_search_and_requires_it() {
    let r = request(r#"{"to":{"tier":"best","search":true}}"#);
    let c = called(&r, false);
    let options = c.get("options").unwrap();
    assert_eq!(options.get("webSearch"), Some(&Value::Bool(true)));
    assert_eq!(canonical(c.get("requires").unwrap()), r#"["webSearch"]"#);
    assert!(options.get("tools").is_none());
}

#[test]
fn a_searching_ask_is_never_answered_from_the_store() {
    let r = request(r#"{"to":{"tier":"best","search":true}}"#);
    for stored in [false, true] {
        let c = called(&r, stored);
        let cache = c.get("options").and_then(|o| o.get("cache"));
        assert_eq!(cache, Some(&Value::Bool(false)), "stored {stored}");
    }
}

#[test]
fn system_and_the_json_instruction_lead_as_user_turns() {
    let r = request(
        r#"{"system":"Sort mail.","format":"json","messages":[{"from":"assistant","text":"a"},{"from":"user","text":"b"}]}"#,
    );
    let got = turns(&called(&r, false));
    assert_eq!(got.len(), 4);
    assert_eq!(got[0], user("Sort mail."));
    assert!(got[1].0 == "user" && got[1].1.contains("JSON"), "{got:?}");
    assert_eq!(got[2], ("assistant".to_owned(), "a".to_owned()));
    assert_eq!(got[3], user("b"));
}

#[test]
fn a_list_that_starts_from_the_assistant_is_led_by_a_word_that_some_were_left_out() {
    let r = request(r#"{"messages":[{"from":"assistant","text":"a"},{"from":"user","text":"b"}]}"#);
    let got = turns(&called(&r, false));
    assert_eq!(got.len(), 3);
    assert!(got[0].0 == "user" && got[0].1.contains("left out"), "{got:?}");
}

#[test]
fn a_blank_system_is_no_turn() {
    let got = turns(&called(&request(r#"{"system":"  "}"#), false));
    assert_eq!(got, [user("hi")]);
}

fn answered(reply: &str) -> wb_host::ask::Answer {
    match read(&request("{}"), reply) {
        Reply::Answered(a) => a,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_result_is_an_answer_with_the_tier_that_applied() {
    let a = answered(
        r#"{"result":{"text":"yo","truncated":true,"modelTierApplied":"default","sources":[{"url":"https://a.example","title":"A"}]}}"#,
    );
    assert_eq!((a.text.as_str(), a.truncated, a.tier), ("yo", true, Tier::Balanced));
    assert_eq!(a.sources.len(), 1);
    assert_eq!(a.sources[0].url, "https://a.example");
    assert_eq!((a.model.as_str(), a.tokens_in, a.tokens_out), ("", None, None));
}

#[test]
fn a_result_that_says_no_more_than_its_text_answers_with_the_tier_asked() {
    let a = answered(r#"{"result":{"text":"yo"}}"#);
    assert_eq!((a.truncated, a.tier), (false, Tier::Fast));
    assert!(a.sources.is_empty());
}

#[test]
fn odd_values_are_left_out_and_a_null_byte_is_kept() {
    let a = answered(
        r#"{"result":{"text":"a\u0000b","truncated":"yes","modelTierApplied":7,"sources":[null,3,{"title":"no url"},{"url":"u","title":9}]}}"#,
    );
    assert_eq!(a.text, "a\0b");
    assert!(!a.truncated);
    assert_eq!(a.tier, Tier::Fast);
    assert_eq!(a.sources.len(), 1);
    assert_eq!((a.sources[0].url.as_str(), a.sources[0].title.as_str()), ("u", ""));
}

#[test]
fn a_json_ask_takes_the_value_out_of_the_reply() {
    let reply = r#"{"result":{"text":"Sure: {\"a\":1} done"}}"#;
    match read(&request(r#"{"format":"json"}"#), reply) {
        Reply::Answered(a) => assert_eq!(a.text, r#"{"a":1}"#),
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_error_code_is_its_outcome() {
    let of = |code: &str| {
        read(
            &request("{}"),
            &format!(r#"{{"error":{{"code":"{code}","message":"m","text":"partial"}}}}"#),
        )
    };
    assert_eq!(of("not_granted"), Reply::Refused(Stopped::Declined));
    for code in [
        "sampling_disabled",
        "not_declared",
        "capability_disabled",
        "capability_removed",
    ] {
        assert_eq!(of(code), Reply::Refused(Stopped::NotOffered), "{code}");
    }
    assert_eq!(of("prompt_too_large"), Reply::Refused(Stopped::TooLarge));
    for code in [
        "invalid_request",
        "cancelled",
        "session_expired",
        "refused",
        "empty_completion",
        "upstream_error",
        "transform_error",
        "queue_overflow",
    ] {
        assert_eq!(of(code), Reply::Failed(code.to_owned()), "{code}");
    }
}

#[test]
fn what_the_place_lacks_is_not_offered() {
    for missing in ["sample", "webSearch"] {
        assert_eq!(
            read(&request("{}"), &format!(r#"{{"missing":"{missing}"}}"#)),
            Reply::Refused(Stopped::NotOffered)
        );
    }
}

#[test]
fn what_cannot_be_read_still_has_an_outcome() {
    for reply in [
        "",
        "not json",
        "[]",
        "{}",
        r#"{"result":null}"#,
        r#"{"result":{"text":5}}"#,
        r#"{"error":null}"#,
        r#"{"error":{"code":12}}"#,
    ] {
        assert!(
            matches!(read(&request("{}"), reply), Reply::Failed(w) if !w.is_empty()),
            "{reply}"
        );
    }
    let long = "x".repeat(500);
    match read(&request("{}"), &format!(r#"{{"error":{{"code":"{long}"}}}}"#)) {
        Reply::Failed(why) => assert!(why.len() < 100, "{}", why.len()),
        other => panic!("{other:?}"),
    }
}
