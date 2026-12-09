//! The run worker's half of a book link (leaf cf3U7N, rev75a's findings): what a held control leaves queued, how long a hold
//! may be, and what the run worker says when it cannot do a link. Driven on `SessionRun` directly, the page's run worker.

use wb_abi::schema::job_kind;
use wb_abi::{Request, RunJob};
use wb_core::session_run::{SessionRun, Taken};

const DEV: &str = include_str!("headless_verbs.bench");

fn job(n: u32, name: &str, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: name.into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

fn link(url: &str) -> wb_verbs::Command {
    wb_verbs::parse_url(url, wb_verbs::Surface::Link).expect("a link")
}

fn opened_dev() -> SessionRun {
    let mut s = SessionRun::new();
    assert_eq!(s.take(&job(1, "dev.bench", DEV), None).taken, Taken::Opened);
    // the form is drawn when the page shows the views
    let views = s.live().expect("a run").views().len();
    for i in 0..views {
        s.show(i);
    }
    s
}

#[test]
fn a_new_run_forgets_the_release_a_held_control_queued_for_the_one_before() {
    let mut s = opened_dev();
    s.book_frame(&link("wb:control?name=notes&index=1&hold=0.5"))
        .expect("the trigger is held");
    s.pause();
    assert!(s.wants_frames(), "the release waits for display frames");
    // another Program's run takes the slot: the old node ids mean other nodes now
    let again = s.take(&job(2, "other.bench", DEV), None);
    assert_eq!(again.taken, Taken::Opened);
    s.pause();
    assert!(!s.wants_frames(), "nothing queued on the old run reaches the new one");
}

#[test]
fn the_run_worker_refuses_a_hold_the_headless_clock_would_refuse() {
    let mut s = opened_dev();
    let why = s
        .book_frame(&link("wb:control?name=notes&index=1&hold=7200"))
        .expect_err("two hours is more than one move may make");
    assert!(why.contains("more than one move may make"), "{why}");
    s.pause();
    assert!(!s.wants_frames(), "no pointer was left held");
    assert!(
        s.book_frame(&link("wb:control?name=notes&index=1&hold=0.5")).is_ok(),
        "a short hold still plays"
    );
}

#[test]
fn a_link_the_run_worker_cannot_do_is_told_to_the_editor_core_as_a_request() {
    let mut s = opened_dev();
    let f = s.book_url_frame("wb:action?name=nosuch");
    let said: Vec<&str> = f
        .requests
        .iter()
        .filter_map(|r| match r {
            Request::BookRefused { message } => Some(message.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 1, "{:?}", f.requests);
    assert!(said[0].contains("nosuch"), "{}", said[0]);
    let f = s.book_url_frame("wb:control?name=notes&index=1&hold=0.5");
    assert!(
        f.requests.iter().all(|r| !matches!(r, Request::BookRefused { .. })),
        "a link that works says nothing"
    );
}
