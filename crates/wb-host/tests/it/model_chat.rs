//! The Chat Completions format: the body sent, and what a 200 says.

use crate::model::{JSON_ONLY, ask, failed_with, said, sent_body};
use wb_base::{canonical, parse};
use wb_host::ask::Answer;
use wb_host::model::Outcome;

fn body(more: &str) -> String {
    canonical(&sent_body("chat", &ask(more)))
}

fn want(json: &str) -> String {
    canonical(&parse(json).expect("JSON"))
}

#[test]
fn the_body_is_the_model_and_the_turns_and_nothing_else() {
    assert_eq!(
        body("{}"),
        want(r#"{"model": "m-1", "messages": [{"role": "user", "content": "hi"}]}"#)
    );
    let turn = r#"{"role": "user", "content": "hi"}"#;
    for (more, system) in [
        (r#"{"system": "be brief"}"#, "be brief".to_string()),
        (r#"{"format": "json"}"#, JSON_ONLY.to_string()),
        (
            r#"{"format": "json", "system": "be brief"}"#,
            format!("be brief\n\n{JSON_ONLY}"),
        ),
    ] {
        let system = canonical(&wb_base::Value::string(system));
        let expected =
            format!(r#"{{"model": "m-1", "messages": [{{"role": "system", "content": {system}}}, {turn}]}}"#);
        assert_eq!(body(more), want(&expected));
    }
    // white space alone says nothing
    assert_eq!(body(r#"{"system": " \n "}"#), body("{}"));
}

fn reply(message: &str, finish: &str) -> Outcome {
    let body = format!(r#"{{"choices": [{{"index": 0, "message": {message}, "finish_reason": {finish}}}]}}"#);
    said("chat", 200, &body)
}

fn answer(outcome: Outcome) -> Answer {
    match outcome {
        Outcome::Answered(a) => a,
        other => panic!("no answer: {other:?}"),
    }
}

fn read(message: &str, finish: &str) -> (String, bool) {
    let a = answer(reply(message, finish));
    (a.text, a.truncated)
}

#[test]
fn the_text_is_the_content_a_string_or_its_text_parts() {
    assert_eq!(read(r#"{"content": "hello"}"#, r#""stop""#), ("hello".into(), false));
    let parts = r#"{"content": [{"type": "thinking", "thinking": [{"type": "text", "text": "hm"}]},
        {"type": "text", "text": "hel"}, {"type": "other", "text": "no"}, {"type": "text", "text": "lo"}, 7]}"#;
    assert_eq!(read(parts, r#""stop""#).0, "hello");
    assert_eq!(read(r#"{"content": null}"#, r#""stop""#), (String::new(), false));
    assert_eq!(read(r#"{"content": "x"}"#, "null"), ("x".into(), false));
}

#[test]
fn reasoning_is_never_the_answer() {
    for message in [
        r#"{"content": "yes", "reasoning": "hm"}"#,
        r#"{"content": "yes", "reasoning_content": "hm"}"#,
        r#"{"content": "<think>hm\nmore</think>\n\nyes"}"#,
        r#"{"content": "\n <think></think><think>hm</think> yes"}"#,
        r#"{"content": [{"type": "text", "text": "<think>h"}, {"type": "text", "text": "m</think>yes"}]}"#,
    ] {
        assert_eq!(read(message, r#""stop""#).0, "yes", "{message}");
    }
    // cut short while thinking
    assert_eq!(
        read(r#"{"content": "<think>hm and"}"#, r#""length""#),
        (String::new(), true)
    );
    // only a leading block is reasoning
    let later = r#"{"content": "a <think> tag"}"#;
    assert_eq!(read(later, r#""stop""#).0, "a <think> tag");
}

#[test]
fn an_answer_cut_short_says_so() {
    for finish in [r#""length""#, r#""model_length""#] {
        assert_eq!(read(r#"{"content": "so"}"#, finish), ("so".into(), true), "{finish}");
    }
}

#[test]
fn a_model_that_would_not_is_said_to_have_declined() {
    let declined = Outcome::Failed("the model declined to answer".into());
    assert_eq!(reply(r#"{"content": null}"#, r#""content_filter""#), declined);
    assert_eq!(
        reply(r#"{"content": null, "refusal": "I can't"}"#, r#""stop""#),
        declined
    );
    assert_eq!(
        reply(r#"{"content": "x", "refusal": "I can't"}"#, r#""stop""#),
        declined
    );
    for none in ["null", r#""""#, "false"] {
        assert_eq!(
            read(&format!(r#"{{"content": "x", "refusal": {none}}}"#), r#""stop""#).0,
            "x"
        );
    }
}

#[test]
fn an_error_inside_a_200_fails_with_its_code() {
    let error = r#"{"code": "server_error", "message": "the sentence"}"#;
    let choice = r#"{"message": {"content": "half"}, "finish_reason": "stop""#;
    for body in [
        format!(r#"{{"error": {error}}}"#),
        format!(r#"{{"error": {error}, "choices": [{choice}}}]}}"#),
        format!(r#"{{"choices": [{choice}, "error": {error}}}]}}"#),
    ] {
        let got = said("chat", 200, &body);
        assert_eq!(
            got,
            Outcome::Failed("the provider answered 200 with an error (`server_error`)".into()),
            "{body}"
        );
    }
    failed_with(reply(r#"{"content": "half"}"#, r#""error""#), &["200 with an error"]);
    failed_with(said("chat", 200, r#"{"error": "a sentence"}"#), &["200 with an error"]);
    let null = format!(r#"{{"error": null, "choices": [{choice}, "error": null}}]}}"#);
    assert_eq!(answer(said("chat", 200, &null)).text, "half");
}

#[test]
fn a_reply_with_no_answer_in_it_does_not_read() {
    for body in [
        r#"{"choices": []}"#,
        r#"{"choices": {}}"#,
        r#"{"choices": [7]}"#,
        r#"{"choices": [{"finish_reason": "stop"}]}"#,
        r#"{"choices": [{"message": "x"}]}"#,
        r#"{"choices": [{"message": {"content": 7}}]}"#,
        r#"{"choices": [{"message": {"content": {"text": "x"}}}]}"#,
        r#"{"choices": [{"message": {"content": null}, "finish_reason": "tool_calls"}]}"#,
    ] {
        failed_with(said("chat", 200, body), &["did not read"]);
    }
}

#[test]
fn tokens_are_the_usage_where_it_is_given_and_a_count() {
    let with = |usage: &str| {
        let choices = r#"[{"message": {"content": "x"}, "finish_reason": "stop"}]"#;
        let a = answer(said("chat", 200, &format!(r#"{{"choices": {choices}{usage}}}"#)));
        (a.tokens_in, a.tokens_out)
    };
    assert_eq!(
        with(r#", "usage": {"prompt_tokens": 7, "completion_tokens": 9}"#),
        (Some(7), Some(9))
    );
    assert_eq!(with(""), (None, None));
    assert_eq!(with(r#", "usage": null"#), (None, None));
    for bad in ["-1", "1.5", "1e999", "NaN", r#""7""#, "1e300"] {
        let usage = format!(r#", "usage": {{"prompt_tokens": {bad}, "completion_tokens": {bad}}}"#);
        assert_eq!(with(&usage), (None, None), "{bad}");
    }
}

/// Some templates put `<think>` in the prompt, so the reply holds only its close.
#[test]
fn a_close_alone_on_its_line_ends_reasoning_that_was_opened_in_the_prompt() {
    for message in [
        r#"{"content": "hm\n</think>\n\nyes"}"#,
        r#"{"content": "hm\nmore\r\n  </think> \r\nyes"}"#,
        r#"{"content": "</think>\nyes"}"#,
    ] {
        assert_eq!(read(message, r#""stop""#).0, "yes", "{message}");
    }
    // only the first such line ends it
    let twice = r#"{"content": "hm\n</think>\nyes\n</think>\nno"}"#;
    assert_eq!(read(twice, r#""stop""#).0, "yes\n</think>\nno");
    assert_eq!(read(r#"{"content": "hm\n</think>"}"#, r#""stop""#).0, "");
}

#[test]
fn an_answer_that_mentions_the_tag_is_kept_whole() {
    let kept = |content: &str| {
        let message = format!(r#"{{"content": {}}}"#, canonical(&wb_base::Value::string(content)));
        assert_eq!(read(&message, r#""stop""#).0, content);
    };
    kept("End it with </think> and go on.\nThen more.");
    kept("A sample:\n```\n<think>\nhm\n</think>\n```\nThat is all.");
}

/// A server that keeps reasoning apart leaves an answer in the content, and a tag it shows is the answer's.
#[test]
fn nothing_is_cut_from_an_answer_whose_reasoning_came_apart() {
    for answer in [
        "End the block with:\n```\n</think>\n```\nThat is all.",
        "<think> is the tag some models put before reasoning.",
    ] {
        let text = canonical(&wb_base::Value::string(answer));
        for apart in [
            format!(r#"{{"content": {text}, "reasoning_content": "hm"}}"#),
            format!(r#"{{"content": {text}, "reasoning": "hm"}}"#),
            format!(r#"{{"content": [{{"type": "thinking", "thinking": []}}, {{"type": "text", "text": {text}}}]}}"#),
        ] {
            assert_eq!(read(&apart, r#""stop""#).0, answer, "{apart}");
        }
        // an empty field says nothing came apart
        let empty = format!(r#"{{"content": {text}, "reasoning_content": "", "reasoning": null}}"#);
        // (a block that never closes is kept either way, in a reply that ended of itself)
        assert_eq!(read(&empty, r#""stop""#).0 == answer, answer.starts_with("<think>"));
    }
    // a whole block first is a second copy of the reasoning
    let twice = r#"{"content": "<think>hm</think>yes", "reasoning": "hm"}"#;
    assert_eq!(read(twice, r#""stop""#).0, "yes");
}

/// Losing part of an answer is as bad as showing reasoning: a block that never closes, in a reply that ended of itself,
/// is the answer naming the tag.
#[test]
fn a_leading_block_that_never_closes_is_cut_only_from_a_reply_that_was_cut_short() {
    let answer = "<think> is the tag some models put before reasoning.";
    let message = format!(r#"{{"content": "{answer}"}}"#);
    assert_eq!(read(&message, r#""stop""#).0, answer);
    assert_eq!(read(&message, "null").0, answer);
    assert_eq!(read(&message, r#""length""#).0, "");
    let after = r#"{"content": "<think>hm</think><think> is a tag"}"#;
    assert_eq!(read(after, r#""stop""#).0, "<think> is a tag");
}

/// Reasoning opened in the prompt may name the tag that opens it.
#[test]
fn a_mention_of_the_open_tag_within_a_line_does_not_open_a_block() {
    let message = r#"{"content": "they ask what <think> does.\n</think>\n\nIt opens reasoning."}"#;
    assert_eq!(read(message, r#""stop""#).0, "It opens reasoning.");
}

#[test]
fn a_lone_surrogate_in_a_reply_reads() {
    assert_eq!(read(r#"{"content": "cut \ud83d"}"#, r#""length""#).0, "cut \u{fffd}");
}
