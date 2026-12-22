//! Reviewer b's probes of the fetch seam.

use crate::fetch_page::*;
use wb_core::session_run::Taken;

/// Reads at the first two ticks, whose first answer changes a kept value; a write three ticks on.
const LATER: &str = "st.n = st.n + 1
    if st.n == 1 { asks.push(api.get(\"/rate\", \"rate\")) }
    if st.n == 2 { asks.push(api.get(\"/more\", \"more\")) }
    if st.n == 5 { asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\")) }";

#[test]
fn probe_a_value_whose_save_was_lost_is_stored_before_a_write_after_recovery() {
    let text = app(LATER).replace(
        r#".done(request, response) => st.said = st.said + "|done {request.tag}""#,
        r#".done(request, response) => {
          if request.tag == "rate" { st.sent = 7 }
          st.said = st.said + "|done {request.tag}"
        }"#,
    );
    assert!(text.contains("st.sent = 7"));
    let mut p = Page::new();
    p.open(&text);
    p.frames(1.2);
    assert_eq!(p.tags(), ["rate"]);
    p.answer(0, done());
    // the next tick takes it: `sent` changes, and the save it causes never reaches the store
    p.frames(1.0);
    assert_eq!(p.tags(), ["rate", "more"]);
    p.answer(1, done());
    p.frames(0.2);
    p.lose(&text);
    p.loaded(Some("{}"));
    p.confirms.clear();
    let mut unconfirmed_write = false;
    for _ in 0..60 {
        p.frames(0.1);
        unconfirmed_write |= p.tags().contains(&"pay".to_string()) && p.confirms.is_empty();
    }
    assert!(
        !unconfirmed_write,
        "the write went with `sent` = 7 never stored: {:?} {}",
        p.tags(),
        p.said()
    );
}

const QUIET: &str = "bench 1
use view { Node, View, el, text }

record State { n: int = 0 }
pub builder App { x: int = 0 }
pub language App {
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App) { st.n += 1 }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }
}
";

#[test]
fn probe_a_started_write_is_not_performed_again_by_an_edit_after_a_trap() {
    let mut p = opened(STARTED);
    p.frames(0.5);
    assert_eq!(p.tags(), ["start"]);
    p.trap();
    p.edit(&(STARTED.to_owned() + "// edited\n"), 10_000.0);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

// Soundness checks, expected to pass.

#[test]
fn check_answered_writes_with_bodies_and_headers_are_not_answered_twice() {
    let ask = "st.n = st.n + 1
    var q = Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\")
    q.headers.push(Header(name: \"x-n\", value: \"{st.n}\"))
    q.query.push(Query(name: \"z\", value: \"a b\"))
    q.want.push(\"x-rate\")
    asks.push(q)";
    let text = unkept(ask).replace("Fetch, Fetched,", "Fetch, Fetched, Header, Query,");
    let mut p = Page::new();
    p.open(&text);
    p.frames(0.5);
    for _ in 0..4 {
        p.frames(1.0);
        let last = p.performed.len() - 1;
        p.answer(last, done());
    }
    p.frames(0.5);
    p.lose(&text);
    p.frames(3.0);
    // the fourth was pushed after the last answer: interrupted, once
    for t in 1..=3 {
        assert_eq!(count(&p.said(), &format!("|done {t}")), 1, "{}", p.said());
        assert_eq!(count(&p.said(), &format!("|failed {t}")), 0, "{}", p.said());
    }
    assert_eq!(count(&p.said(), "|failed 4 interrupted"), 1, "{}", p.said());
}

#[test]
fn check_identical_polls_across_two_losses() {
    let text = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let mut p = Page::new();
    p.take(&job(1, &text));
    p.frames(3.5);
    p.answer(1, done());
    p.frames(0.5);
    let n = p.performed.len();
    p.lose(&text);
    p.frames(2.0);
    let outcomes = count(&p.said(), "|done") + count(&p.said(), "|failed");
    assert_eq!(outcomes, n, "{} performed, said {}", n, p.said());
}

#[test]
fn check_the_same_edit_without_a_trap_is_held() {
    let mut p = opened(QUIET);
    p.frames(0.5);
    let second = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let j = settled(&mut p.core, Some(&second), 10_000.0);
    assert_eq!(p.take(&j), Taken::Kept);
    p.frames(3.0);
    assert!(p.performed.is_empty(), "{:?}", p.origins());
}

#[test]
fn probe_run_anyway_after_a_scrub_takes_the_edit_or_leaves_the_list() {
    let first = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let second = first.replace("a.example", "b.example");
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(4.5);
    assert_eq!(p.take(&job(2, &second)), Taken::Kept);
    // the person scrubs the timeline with the card up, then presses it
    let f = p.run.book_url_frame("wb:seek?t=1.5");
    p.carry(&f);
    p.drain();
    p.approve();
    let f = p.run.book_url_frame("wb:resume");
    p.carry(&f);
    p.drain();
    let before = p.performed.len();
    p.frames(12.0);
    let new = p.origins().split_off(before);
    let card = p.run.pane_markup().contains("https://b.example");
    assert!(
        new.iter().any(|o| o == "https://b.example") || (card && !new.is_empty()),
        "approved, yet: new calls {new:?}, card up {card}, said {}",
        p.said()
    );
}
