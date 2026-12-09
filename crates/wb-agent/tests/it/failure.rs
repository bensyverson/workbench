//! The retired JS agent module's error table: every `SampleErrorCode`, an unknown code as `upstream_error`, the text left on screen.

use wb_agent::{FailureAct, SAMPLE_FAILURES, failure_of};

#[test]
fn every_sample_error_code_has_its_act() {
    let act = |c: &str| SAMPLE_FAILURES.iter().find(|(n, _)| *n == c).map(|(_, a)| *a);
    for c in [
        "not_granted",
        "sampling_disabled",
        "not_declared",
        "capability_disabled",
        "capability_removed",
        "tools_unavailable",
    ] {
        assert_eq!(act(c), Some(FailureAct::Hide), "{c}");
    }
    for c in [
        "rate_limited",
        "session_expired",
        "image_rejected",
        "refused",
        "empty_completion",
        "invalid_json",
        "upstream_error",
    ] {
        assert_eq!(act(c), Some(FailureAct::Tell), "{c}");
    }
    assert_eq!(act("cancelled"), Some(FailureAct::Silent));
    for c in [
        "invalid_request",
        "prompt_too_large",
        "transform_error",
        "queue_overflow",
        "images_unavailable",
    ] {
        assert_eq!(act(c), Some(FailureAct::Bug), "{c}");
    }
    assert_eq!(SAMPLE_FAILURES.len(), 19);
}

#[test]
fn an_unknown_code_is_an_upstream_error() {
    let f = failure_of(Some("something_new"), None, None);
    assert_eq!(f.code, "upstream_error");
    assert_eq!(f.act, FailureAct::Tell);
    assert!(f.notice.unwrap().contains("connection to Claude failed"));
    assert_eq!(failure_of(None, None, None).code, "upstream_error");
}

#[test]
fn a_usage_limit_is_said_as_one() {
    let f = failure_of(Some("rate_limited"), Some("usage_limit"), None);
    assert!(f.notice.unwrap().contains("usage limit"));
    let g = failure_of(Some("rate_limited"), None, None);
    assert!(g.notice.unwrap().contains("not taking more requests"));
}

#[test]
fn a_bug_names_its_code_and_a_cancel_says_nothing() {
    let f = failure_of(Some("prompt_too_large"), None, None);
    assert_eq!(f.act, FailureAct::Bug);
    assert!(f.notice.unwrap().contains("(prompt_too_large)"));
    let c = failure_of(Some("cancelled"), None, Some("half"));
    assert_eq!(c.act, FailureAct::Silent);
    assert_eq!(c.notice, None);
    assert_eq!(c.text, "half");
}

#[test]
fn the_answer_left_on_screen_is_the_errors_text_and_none_for_refused() {
    assert_eq!(failure_of(Some("upstream_error"), None, Some("so far")).text, "so far");
    assert_eq!(failure_of(Some("refused"), None, Some("no")).text, "");
    assert_eq!(failure_of(Some("upstream_error"), None, None).text, "");
}
