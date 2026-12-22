//! Reviewer probes (rev-a) of the Fetch performer seam.

use crate::fetch_page::*;
use wb_abi::{Request, RunJob};
use wb_core::session_run::Taken;

/// A GET whose answer changes a kept value, and a POST some ticks later.
const LATE_POST: &str = "st.n = st.n + 1
    if st.n == 1 {
      asks.push(api.get(\"/a\", \"a\"))
    }
    for a in got {
      st.sent = st.sent + 1
    }
    if st.n == 5 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }";

/// One GET at the first tick.
const ONE_GET: &str = "if st.n == 0 {
      st.n = 1
      asks.push(api.get(\"/a\", \"a\"))
    }";

#[test]
fn rev_a_an_answered_request_has_one_outcome_after_approval_and_loss() {
    let first = unkept(ONE_GET);
    let second = first.replace("a.example", "b.example");
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(1.5);
    p.answer(0, done());
    p.frames(0.5);
    assert_eq!(p.said(), "|done a");
    assert_eq!(p.take(&job(2, &second)), Taken::Kept);
    p.approve();
    p.frames(1.5);
    assert_eq!(p.said(), "|done a");
    p.lose(&second);
    p.frames(3.0);
    assert_eq!(p.said(), "|done a");
}

#[test]
fn rev_a_a_write_of_another_file_does_not_wait_for_ever() {
    let writer = app("if st.n == 0 {
      st.n = 1
      st.sent = st.sent + 1
    }");
    // keeps a field it has not changed, and posts
    let poster = app("if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }");
    let poster = poster.replace("pub let app = App()", "pub let poster = App()");
    let mut p = Page::new();
    p.open(&writer);
    p.frames(1.5);
    let mut other = job(2, &poster);
    other.name = "other.bench".into();
    p.take(&other);
    p.frames(3.0);
    p.confirm(Ok(()));
    p.frames(3.0);
    assert!(
        p.tags() == ["pay"] || p.said().contains("|failed pay"),
        "neither performed nor answered; confirms asked {:?}, said {:?}",
        p.confirms,
        p.said()
    );
}

#[test]
fn rev_a_another_files_confirmation_does_not_cover_this_files_values() {
    // A: the first run only writes; a later run, which finds the value, posts
    let a = app("if st.n == 0 {
      st.n = 1
      if st.sent == 0 {
        st.sent = 1
      } else {
        asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"a\"))
      }
    }");
    let b = app(POST)
        .replace("tag: \\\"pay\\\"", "tag: \\\"b\\\"")
        .replace("tag: \"pay\"", "tag: \"b\"")
        .replace("pub let app = App()", "pub let second = App()");
    let mut p = Page::new();
    p.open(&a);
    p.frames(1.5);
    let mut other = job(2, &b);
    other.name = "other.bench".into();
    p.take(&other);
    p.frames(1.5);
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["b"]);
    // back to A: its one write was never confirmed
    p.take(&job(3, &a));
    p.frames(1.5);
    assert_eq!(p.tags(), ["b"], "A's POST went with no confirmation for A's values");
}

#[test]
fn rev_a_a_recovered_write_waits_for_values_never_confirmed() {
    let text = app(LATE_POST);
    let mut p = Page::new();
    p.open(&text);
    p.frames(0.5);
    assert_eq!(p.tags(), ["a"]);
    p.answer(0, done());
    p.frames(1.5);
    // the write of `sent` was asked of the store and never confirmed (it failed, or died with the page's queue)
    assert_eq!(p.tags(), ["a"]);
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(6.0);
    assert_eq!(p.tags(), ["a"], "the POST went with no store ever holding `sent`");
}

/// A worker is thrown away with no recovery (a trap, `onerror`), then an edit adds an origin.
fn new_origin_after_a_trap(first: &str, second: &str) -> Vec<String> {
    let mut p = opened(first);
    p.frames(1.5);
    p.trap();
    p.edit(second, 10_000.0);
    p.frames(3.0);
    p.origins()
}

#[test]
fn rev_a_control_a_new_origin_after_a_trap_is_held_when_the_run_had_a_list() {
    let first = unkept(ONE_GET);
    let second = first.replace("a.example", "b.example");
    let origins = new_origin_after_a_trap(&first, &second);
    assert!(!origins.iter().any(|o| o == "https://b.example"), "{origins:?}");
}

#[test]
fn rev_a_a_new_origin_after_a_trap_is_held_when_the_list_was_empty() {
    let second = unkept(ONE_GET);
    let first = unkept("st.n = 0").replace("let api: Endpoint = Endpoint(origin: \"https://a.example\")", "");
    // the same edit in the worker that ran `first` is held
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(1.5);
    assert_eq!(
        p.take(&job(2, &second)),
        Taken::Kept,
        "held in the worker that has the run"
    );
    let origins = new_origin_after_a_trap(&first, &second);
    assert!(origins.is_empty(), "performed with nobody asked: {origins:?}");
}

#[test]
fn rev_a_the_memory_of_handed_requests_does_not_grow_with_answered_reads() {
    let text = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let mut p = Page::new();
    p.take(&job(1, &text));
    for _ in 0..50 {
        p.frames(1.0);
        while !p.performed.is_empty() {
            p.answer(0, done());
            p.performed.remove(0);
        }
    }
    let f = p.core.run_lost(0.0).expect("a recovery");
    let job = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job");
    let handed = job
        .log
        .entries
        .iter()
        .filter(|e| e.kind == wb_core::session_run::log_kind::HANDED)
        .count();
    assert!(
        handed <= 1,
        "{handed} handed entries for requests all answered and logged"
    );
}

#[test]
fn rev_a_control_a_held_edit_left_alone_keeps_calling_after_a_scrub() {
    let first = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let second = first.replace("a.example", "b.example");
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(3.5);
    assert_eq!(p.take(&job(2, &second)), Taken::Kept);
    for url in ["wb:seek?t=1.5", "wb:resume"] {
        let f = p.run.book_url_frame(url);
        p.carry(&f);
        p.drain();
    }
    let before = p.performed.len();
    p.frames(9.0);
    assert!(p.performed.len() > before);
}

#[test]
fn rev_a_a_repeated_perform_message_is_accepted_once() {
    let mut p = Page::new();
    p.take(&job(1, &unkept("asks.push(api.get(\"/a\", \"a\"))")));
    let mut bytes = None;
    for ms in 1..20 {
        for r in p.run.display_frame(f64::from(ms) * 100.0).requests {
            if let Request::Perform { bytes: b, .. } = r {
                bytes = Some(b);
            }
        }
        if bytes.is_some() {
            break;
        }
    }
    let bytes = bytes.expect("a request handed over");
    assert!(p.core.handed(&bytes));
    assert!(
        !p.core.handed(&bytes),
        "accepted again: the performer would perform it again"
    );
}
