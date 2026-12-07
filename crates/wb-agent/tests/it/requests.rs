//! Request state: what a page draws (`shown`, `gone`, `can_ask`), one request at a time, an error's act, undo.

use wb_agent::{Done, Phase, Requests, Step};

fn ready() -> Requests {
    let mut r = Requests::default();
    r.set_enabled(true);
    r.set_file_open(true);
    r
}

fn step(applied: u32) -> Step {
    Step {
        code: "c".into(),
        result: "r".into(),
        error: false,
        applied,
    }
}

fn fail(code: &str) -> Done {
    Done::Failed {
        code: Some(code.into()),
        reason: None,
        text: None,
    }
}

#[test]
fn the_feature_is_shown_for_an_open_file_once_sample_is_available() {
    let mut r = Requests::default();
    assert!(!r.state().shown, "no sample yet");
    r.set_enabled(true);
    assert!(!r.state().shown, "no file open");
    r.set_file_open(true);
    let s = r.state();
    assert!(s.shown && s.can_ask && !s.gone);
    assert!(s.request.is_none());
}

#[test]
fn nothing_is_asked_while_the_workbench_loads_or_a_request_runs() {
    let mut r = ready();
    r.set_loading(true);
    assert!(!r.state().can_ask);
    assert_eq!(r.begin("go"), None, "does nothing while loading");
    r.set_loading(false);
    let id = r.begin("  go  ").unwrap();
    let s = r.state();
    assert!(!s.can_ask, "one request at a time");
    assert_eq!(s.request.as_ref().unwrap().words, "go");
    assert_eq!(s.request.unwrap().phase, Phase::Running);
    assert_eq!(r.begin("again"), None);
    r.finish(
        id,
        Done::Answered {
            text: "ok".into(),
            truncated: false,
        },
    );
    assert!(r.state().can_ask);
}

#[test]
fn empty_words_ask_nothing() {
    let mut r = ready();
    assert_eq!(r.begin("   "), None);
    assert!(r.state().request.is_none());
}

#[test]
fn a_request_shows_its_steps_text_and_answer() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.text(id, "think");
    assert_eq!(r.state().request.unwrap().answer, "think");
    r.step(id, step(1));
    r.step(id, step(0));
    r.finish(
        id,
        Done::Answered {
            text: "done".into(),
            truncated: true,
        },
    );
    let q = r.state().request.unwrap();
    assert_eq!(
        (q.phase, q.answer.as_str(), q.truncated, q.applied, q.steps.len()),
        (Phase::Done, "done", true, 1, 2)
    );
    assert!(q.can_undo);
}

#[test]
fn the_next_request_replaces_what_is_shown_and_its_undo() {
    let mut r = ready();
    let a = r.begin("one").unwrap();
    r.step(a, step(1));
    r.finish(
        a,
        Done::Answered {
            text: "x".into(),
            truncated: false,
        },
    );
    let b = r.begin("two").unwrap();
    assert_ne!(a, b);
    let q = r.state().request.unwrap();
    assert_eq!((q.words.as_str(), q.applied), ("two", 0));
}

#[test]
fn opening_another_workbench_drops_the_request_and_says_to_abort() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    assert_eq!(r.opened(), Some(id), "the page aborts the sample call of this one");
    assert!(r.state().request.is_none());
    // what arrives late is ignored
    r.step(id, step(1));
    r.finish(
        id,
        Done::Answered {
            text: "x".into(),
            truncated: false,
        },
    );
    assert!(r.state().request.is_none());
    assert_eq!(r.opened(), None, "nothing runs");
}

#[test]
fn a_stop_aborts_and_a_cancel_says_nothing() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    assert!(r.accepts_calls(id));
    assert_eq!(r.stop(), Some(id));
    assert!(!r.accepts_calls(id), "nothing more is written once stopped");
    r.finish(id, fail("cancelled"));
    let q = r.state().request.unwrap();
    assert_eq!(q.phase, Phase::Stopped);
    assert_eq!(q.notice, None);
    assert_eq!(r.stop(), None, "nothing runs");
}

#[test]
fn an_error_that_tells_keeps_the_control_and_says_so() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.finish(
        id,
        Done::Failed {
            code: Some("rate_limited".into()),
            reason: Some("usage_limit".into()),
            text: Some("part".into()),
        },
    );
    let s = r.state();
    assert!(s.can_ask && !s.gone);
    let q = s.request.unwrap();
    assert_eq!(q.phase, Phase::Failed);
    assert_eq!(q.answer, "part");
    assert!(q.notice.unwrap().contains("usage limit"));
}

#[test]
fn a_page_bug_is_logged_for_the_caller() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    let out = r.finish(id, fail("invalid_request"));
    assert!(out.log.unwrap().contains("invalid_request"));
    assert!(r.state().request.unwrap().notice.unwrap().contains("bug"));
}

#[test]
fn a_hiding_error_drops_a_request_that_changed_nothing() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.finish(id, fail("not_granted"));
    let s = r.state();
    assert!(s.gone && !s.shown && !s.can_ask);
    assert!(s.request.is_none());
}

#[test]
fn a_hiding_error_keeps_a_request_that_changed_the_text_with_its_undo() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.step(id, step(2));
    r.finish(id, fail("not_granted"));
    let s = r.state();
    assert!(s.gone && s.shown && !s.can_ask, "nothing more can be asked");
    let q = s.request.unwrap();
    assert!(q.notice.unwrap().contains("no longer available"));
    assert!(q.can_undo);
}

#[test]
fn undo_is_offered_after_the_request_ends_and_counts_once() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.step(id, step(1));
    assert!(!r.state().request.unwrap().can_undo, "not while it runs");
    assert!(r.undo_begin().is_none());
    r.finish(
        id,
        Done::Answered {
            text: "x".into(),
            truncated: false,
        },
    );
    let u = r.undo_begin().unwrap();
    assert!(!r.state().can_ask, "no request while an undo runs");
    assert!(!r.state().request.unwrap().can_undo);
    r.undo_end(u, Ok(()));
    let q = r.state().request.unwrap();
    assert!(q.undone && !q.can_undo && q.undo_why.is_none());
}

#[test]
fn a_refused_undo_keeps_its_reason_and_may_be_tried_again() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.step(id, step(1));
    r.finish(
        id,
        Done::Answered {
            text: "x".into(),
            truncated: false,
        },
    );
    let u = r.undo_begin().unwrap();
    r.undo_end(u, Err("another step is in force since".into()));
    let q = r.state().request.unwrap();
    assert!(!q.undone && q.can_undo);
    assert_eq!(q.undo_why.as_deref(), Some("another step is in force since"));
}

#[test]
fn a_request_that_changed_nothing_has_no_undo() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.step(id, step(0));
    r.finish(
        id,
        Done::Answered {
            text: "x".into(),
            truncated: false,
        },
    );
    assert!(!r.state().request.unwrap().can_undo);
}

#[test]
fn a_preset_is_not_a_file_so_nothing_is_shown() {
    let mut r = ready();
    r.set_file_open(false);
    assert!(!r.state().shown);
}

#[test]
fn the_request_has_a_ledger_for_the_steps_its_writes_made() {
    let mut r = ready();
    let id = r.begin("go").unwrap();
    r.ledger(id).unwrap().note(4);
    assert_eq!(r.ledger(id).unwrap().last(), Some(4));
    r.opened();
    assert!(r.ledger(id).is_none());
}
