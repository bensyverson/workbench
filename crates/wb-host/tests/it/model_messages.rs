//! The Messages format: the body sent, and what a 200 says.

use crate::model::{JSON_ONLY, ask, failed_with, said, sent_body};
use wb_base::{Value, canonical, parse};
use wb_host::ask::Answer;
use wb_host::model::Outcome;

fn body(more: &str) -> String {
    canonical(&sent_body("messages", &ask(more)))
}

fn want(json: &str) -> String {
    canonical(&parse(json).expect("JSON"))
}

#[test]
fn the_body_is_the_model_a_limit_of_output_the_turns_and_the_system_member() {
    let turns = r#""messages": [{"role": "user", "content": "hi"}]"#;
    let bare = format!(r#"{{"model": "m-1", "max_tokens": 16000, {turns}}}"#);
    assert_eq!(body("{}"), want(&bare));
    assert_eq!(body(r#"{"system": " "}"#), want(&bare));
    for (more, system) in [
        (r#"{"system": "be brief"}"#, "be brief".to_string()),
        (r#"{"format": "json"}"#, JSON_ONLY.to_string()),
        (
            r#"{"format": "json", "system": "be brief"}"#,
            format!("be brief\n\n{JSON_ONLY}"),
        ),
    ] {
        let system = canonical(&Value::string(system));
        let expected = format!(r#"{{"model": "m-1", "max_tokens": 16000, "system": {system}, {turns}}}"#);
        assert_eq!(body(more), want(&expected));
    }
}

fn reply(content: &str, stop: &str) -> Outcome {
    said(
        "messages",
        200,
        &format!(r#"{{"type": "message", "content": {content}, "stop_reason": {stop}}}"#),
    )
}

fn answer(outcome: Outcome) -> Answer {
    match outcome {
        Outcome::Answered(a) => a,
        other => panic!("no answer: {other:?}"),
    }
}

fn read(content: &str, stop: &str) -> (String, bool) {
    let a = answer(reply(content, stop));
    (a.text, a.truncated)
}

#[test]
fn the_text_is_every_text_block_in_order_and_every_other_block_is_read_past() {
    let content = r#"[{"type": "thinking", "thinking": "hm", "text": "no"}, {"type": "redacted_thinking", "data": "x"},
        {"type": "text", "text": "hel"}, {"type": "something_new", "text": "no"}, {"type": "text", "text": "lo"}, 7]"#;
    for stop in [r#""end_turn""#, r#""stop_sequence""#, r#""pause_turn""#, "null"] {
        assert_eq!(read(content, stop), ("hello".into(), false), "{stop}");
    }
}

/// A server of another maker speaks this format too, and leaves its model's tags in the text.
#[test]
fn a_leading_block_that_closes_is_never_the_answer() {
    let content = r#"[{"type": "text", "text": "<think>hm</think>\n\nyes"}]"#;
    assert_eq!(read(content, r#""end_turn""#).0, "yes");
    let apart = r#"[{"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "<think> is a tag"}]"#;
    assert_eq!(read(apart, r#""end_turn""#).0, "<think> is a tag");
}

#[test]
fn a_tag_that_is_no_leading_block_is_the_answers_own() {
    for answer in [
        "End the block with:\n```\n</think>\n```\nThat is all.",
        "Such a model ends its reasoning with this line:\n</think>\nStrip all up to it.",
        "<think> is the tag some models put before reasoning.",
    ] {
        let text = canonical(&Value::string(answer));
        let content = format!(r#"[{{"type": "text", "text": {text}}}]"#);
        assert_eq!(read(&content, r#""end_turn""#).0, answer);
    }
    let cut = r#"[{"type": "text", "text": "<think>hm and"}]"#;
    for stop in [r#""max_tokens""#, r#""model_context_window_exceeded""#] {
        assert_eq!(read(cut, stop), (String::new(), true));
    }
}

#[test]
fn a_lone_surrogate_in_a_reply_reads() {
    let content = r#"[{"type": "text", "text": "cut \ud83d"}]"#;
    assert_eq!(read(content, r#""max_tokens""#).0, "cut \u{fffd}");
}

#[test]
fn an_answer_cut_short_says_so_even_with_no_text() {
    for stop in [r#""max_tokens""#, r#""model_context_window_exceeded""#] {
        assert_eq!(read(r#"[{"type": "text", "text": "so"}]"#, stop), ("so".into(), true));
        assert_eq!(read("[]", stop), (String::new(), true));
        assert_eq!(
            read(r#"[{"type": "thinking", "thinking": "hm"}]"#, stop),
            (String::new(), true)
        );
    }
}

#[test]
fn a_model_that_would_not_is_said_to_have_declined() {
    let got = reply(r#"[{"type": "text", "text": "I can't"}]"#, r#""refusal""#);
    assert_eq!(got, Outcome::Failed("the model declined to answer".into()));
}

#[test]
fn an_error_inside_a_200_fails_with_its_type() {
    let body =
        r#"{"type": "error", "error": {"type": "overloaded_error", "message": "the sentence"}, "request_id": "r"}"#;
    assert_eq!(
        said("messages", 200, body),
        Outcome::Failed("the provider answered 200 with an error (`overloaded_error`)".into())
    );
}

#[test]
fn a_reply_with_no_blocks_does_not_read() {
    for body in [
        r#"{"type": "message"}"#,
        r#"{"content": "hello"}"#,
        r#"{"content": null, "stop_reason": "end_turn"}"#,
    ] {
        failed_with(said("messages", 200, body), &["did not read"]);
    }
}

#[test]
fn tokens_in_are_the_input_and_both_cache_counts() {
    let with = |usage: &str| {
        let a = answer(said("messages", 200, &format!(r#"{{"content": []{usage}}}"#)));
        (a.tokens_in, a.tokens_out)
    };
    let all = r#", "usage": {"input_tokens": 5, "cache_creation_input_tokens": 20, "cache_read_input_tokens": 300, "output_tokens": 9}"#;
    assert_eq!(with(all), (Some(325), Some(9)));
    assert_eq!(
        with(r#", "usage": {"input_tokens": 5, "cache_read_input_tokens": null}"#),
        (Some(5), None)
    );
    assert_eq!(with(""), (None, None));
    assert_eq!(
        with(r#", "usage": {"cache_read_input_tokens": 3, "output_tokens": 1}"#),
        (None, Some(1))
    );
    let huge = r#", "usage": {"input_tokens": 4294967295, "cache_read_input_tokens": 4294967295}"#;
    assert_eq!(with(huge), (None, None));
}
