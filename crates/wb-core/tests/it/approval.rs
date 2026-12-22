//! The host holds every write until the person says yes to that exact request (bench/HOST.md `[host.approval]`), driven
//! through the page performer's test seam: the editor core, the run worker and a performer that keeps a list.

use crate::fetch_page::*;
use wb_abi::schema::{event, job_kind};
use wb_abi::{Frame, Patch};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::page::HELD_HOST;

/// Opens `text` for a person who answers by hand, and runs it until its write is at the dialog.
pub(crate) fn held(text: &str) -> Page {
    let mut p = Page::asking();
    p.open(text);
    p.frames(1.5);
    p.confirm(Ok(()));
    p
}

pub(crate) fn shows(p: &Page) -> bool {
    p.run.held_shown().is_some()
}

#[track_caller]
pub(crate) fn nothing_sent(p: &Page) {
    assert!(p.performed.is_empty(), "sent: {:?}", p.tags());
}

#[test]
fn a_write_reaches_no_performer_unasked() {
    let mut p = Page::new();
    p.sends = false;
    p.open(&app(POST));
    p.frames(1.5);
    p.confirm(Ok(()));
    p.frames(2.0);
    nothing_sent(&p);
}

#[test]
fn a_held_write_says_what_would_be_sent() {
    let p = held(&app(POST));
    let shown = p.run.held_markup();
    for want in [
        "https://a.example",
        "POST",
        "/pay",
        "From the Program \u{201c}app\u{201d}, port \u{201c}asks\u{201d}.",
    ] {
        assert!(shown.contains(want), "no {want} in {shown}");
    }
    assert!(shown.contains("<dialog"), "{shown}");
    nothing_sent(&p);
}

#[test]
fn a_read_asks_nothing() {
    let p = held(&app(BOTH));
    assert_eq!(p.tags(), ["rate"]);
    assert!(shows(&p));
}

#[test]
fn a_write_sent_by_the_person_is_performed_once_and_replays() {
    let mut p = held(&app(POST));
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["pay"]);
    assert!(!shows(&p), "{}", p.run.held_markup());
    p.answer(0, done());
    p.frames(2.0);
    assert_eq!(p.said(), "|done pay");
    p.lose(&app(POST));
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert_eq!(p.said(), "|done pay");
    assert_eq!(p.performed.len(), 1);
    assert!(!shows(&p));
}

#[test]
fn a_write_the_person_does_not_send_is_refused_declined_and_replays() {
    let mut p = held(&app(POST));
    p.press(HeldAct::Decline);
    p.frames(2.0);
    assert_eq!(p.said(), "|refused declined");
    nothing_sent(&p);
    assert!(!shows(&p));
    p.lose(&app(POST));
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert_eq!(p.said(), "|refused declined");
    nothing_sent(&p);
    assert!(!shows(&p));
}

#[test]
fn two_writes_of_one_step_are_asked_oldest_first() {
    let two = "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/first\", tag: \"1\"))
      asks.push(Fetch(to: api, method: .put, path: \"/second\", tag: \"2\"))
    }";
    let mut p = held(&app(two));
    let shown = p.run.held_markup();
    assert!(shown.contains("/first") && !shown.contains("/second"), "{shown}");
    assert!(shown.contains("2 wait"), "{shown}");
    p.press(HeldAct::Decline);
    let shown = p.run.held_markup();
    assert!(shown.contains("/second") && shown.contains("PUT"), "{shown}");
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["2"]);
    p.answer(0, done());
    p.frames(2.0);
    assert_eq!(p.said(), "|refused declined|done 2");
}

#[test]
fn send_all_covers_its_destination_until_the_text_changes() {
    let text = app(EVERY);
    let mut p = held(&text);
    p.press(HeldAct::SendAll);
    p.frames(3.0);
    p.confirm(Ok(()));
    let sent = p.performed.len();
    assert!(sent >= 3, "{:?}", p.tags());
    assert!(!shows(&p), "{}", p.run.held_markup());
    let edited = format!("{text}\n// edited\n");
    p.edit(&edited, 5000.0);
    p.frames(2.0);
    p.confirm(Ok(()));
    assert!(shows(&p), "a new text ends Send all: {:?}", p.tags());
    assert_eq!(p.performed.len(), sent, "{:?}", p.tags());
}

/// The replay takes every outcome from the log: it asks for nothing again and performs nothing again.
#[test]
fn what_send_all_covered_replays_with_nothing_asked_or_sent_again() {
    let text = app(EVERY);
    let mut p = held(&text);
    p.press(HeldAct::SendAll);
    p.frames(2.0);
    p.confirm(Ok(()));
    let sent = p.performed.len();
    assert!(sent >= 2, "{:?}", p.tags());
    for n in 0..sent {
        p.answer(n, done());
    }
    p.frames(0.3);
    p.confirm(Ok(()));
    let (said, sent) = (p.said(), p.performed.len());
    p.lose(&text);
    p.loaded(Some("{}"));
    assert!(p.said().starts_with(&said), "{} then {}", said, p.said());
    assert_eq!(p.performed.len(), sent, "{:?}", p.tags());
}

#[test]
fn send_all_releases_what_waits_for_the_same_destination_and_no_other() {
    let text = app("if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/a\", tag: \"a\"))
      asks.push(Fetch(to: other, method: .post, path: \"/b\", tag: \"b\"))
      asks.push(Fetch(to: api, method: .post, path: \"/c\", tag: \"c\"))
    }")
    .replace(
        "record State {",
        "let other: Endpoint = Endpoint(origin: \"https://b.example\")\n\nrecord State {",
    );
    let mut p = held(&text);
    p.press(HeldAct::SendAll);
    assert_eq!(p.tags(), ["a", "c"]);
    assert!(p.run.held_markup().contains("https://b.example"));
}

#[test]
fn send_none_declines_its_destination_until_the_run_ends() {
    let mut p = held(&app(EVERY));
    p.press(HeldAct::SendNone);
    p.frames(4.0);
    p.confirm(Ok(()));
    nothing_sent(&p);
    assert!(!shows(&p));
    assert!(count(&p.said(), "|refused declined") >= 3, "{}", p.said());
}

#[test]
fn a_held_write_stays_through_an_edit_and_the_shown_one_is_sent() {
    let text = app(POST);
    let mut p = held(&text);
    p.edit(&text.replace("/pay", "/other"), 5000.0);
    assert!(p.run.held_markup().contains("/pay"), "{}", p.run.held_markup());
    p.press(HeldAct::Send);
    assert_eq!(
        p.performed[0].1.request.get("path").and_then(|v| v.as_str()),
        Some("/pay")
    );
}

#[test]
fn a_new_run_takes_the_held_write_off_the_dialog_unperformed() {
    let text = app(POST);
    let mut p = held(&text);
    // the file opened again: a new run
    let mut j = job(2, &text);
    j.opens = 2;
    p.take(&j);
    nothing_sent(&p);
    p.frames(1.5);
    p.confirm(Ok(()));
    assert!(shows(&p), "the new run asks for its own");
    nothing_sent(&p);
    p.press(HeldAct::Decline);
    assert!(!shows(&p), "only one waited: {}", p.run.held_markup());
}

#[test]
fn a_held_write_stays_while_scrubbed_and_a_branch_drops_it() {
    let late = "st.n = st.n + 1
    if st.n == 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"3\"))
    }";
    let text = unkept(late);
    let mut p = Page::asking();
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.frames(3.5);
    assert!(shows(&p));
    let patches = p.run.seek(1.5);
    p.carry(&Frame {
        patches,
        ..Frame::default()
    });
    p.drain();
    let f = p.run.show_frame(0);
    p.carry(&f);
    assert!(shows(&p), "scrubbing is looking");
    // an edit made from the moment shown leaves the later history behind
    let step = p.run.take_step().map_or(j.step, |(step, _)| step);
    p.core.at_step(step, p.run.moves(), 8000.0);
    p.edit(&format!("{text}\n// edited\n"), 9000.0);
    assert!(!shows(&p), "the branch left it behind: {}", p.run.held_markup());
    nothing_sent(&p);
}

#[test]
fn a_write_sent_while_scrubbed_back_goes_and_its_answer_waits() {
    let late = "st.n = st.n + 1
    if st.n == 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"3\"))
    }";
    let mut p = Page::asking();
    p.open(&unkept(late));
    p.frames(3.5);
    p.run.seek(1.5);
    p.drain();
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["3"]);
    p.answer(0, done());
    assert_eq!(p.said(), "", "the run is not at its live end");
}

// A lost worker (rule 18): what was never handed over is declined, what was is interrupted, each once.

#[track_caller]
fn one_outcome(p: &mut Page, text: &str, want: &str) {
    p.lose(text);
    p.loaded(Some("{}"));
    p.frames(3.0);
    let said = p.said();
    assert_eq!(said, want);
    assert!(!shows(p), "{}", p.run.held_markup());
    p.lose(text);
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(p.said(), want, "after a second loss");
}

#[test]
fn a_worker_lost_with_a_write_at_the_dialog_declines_it() {
    let text = app(POST);
    let mut p = held(&text);
    one_outcome(&mut p, &text, "|refused declined");
    nothing_sent(&p);
}

#[test]
fn a_worker_lost_with_a_write_waiting_for_the_store_declines_it() {
    let text = app(POST);
    let mut p = Page::asking();
    p.open(&text);
    p.frames(1.5);
    assert!(!shows(&p), "the store first");
    one_outcome(&mut p, &text, "|refused declined");
    nothing_sent(&p);
}

#[test]
fn a_worker_lost_after_a_write_was_handed_over_answers_it_interrupted() {
    let text = app(POST);
    let mut p = held(&text);
    p.press(HeldAct::Send);
    one_outcome(&mut p, &text, "|failed pay interrupted");
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn with_the_log_tail_lost_each_write_still_gets_its_one_outcome() {
    let text = app(POST);
    let mut p = Page::asking();
    p.open(&text);
    p.log_arrives = false;
    p.frames(1.5);
    p.confirm(Ok(()));
    p.press(HeldAct::Send);
    p.log_arrives = true;
    one_outcome(&mut p, &text, "|failed pay interrupted");
    assert_eq!(p.performed.len(), 1);

    let mut p = Page::asking();
    p.open(&text);
    p.log_arrives = false;
    p.frames(1.5);
    p.confirm(Ok(()));
    p.lose(&text);
    p.log_arrives = true;
    p.loaded(Some("{}"));
    p.frames(3.0);
    // the recovered run never heard of the tick: it pushes the write as new, and asks
    let said = p.said();
    assert!(said == "|refused declined" || (said.is_empty() && shows(&p)), "{said}");
    nothing_sent(&p);
}

/// Two equal writes of one step: the first declined and the second sent.
#[test]
fn a_declined_write_does_not_answer_for_an_equal_one_that_was_sent() {
    let two = "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
    }";
    let text = app(two);
    let mut p = held(&text);
    p.press(HeldAct::Decline);
    p.press(HeldAct::Send);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 1);
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(p.said(), "|refused declined|failed t interrupted");
}

/// The editor core keeps what a write was handed over as though its outcome was logged: a scrub can cut the log to
/// before the outcome.
#[test]
fn a_write_answered_and_then_scrubbed_past_is_never_said_to_be_declined() {
    let two = "st.n = st.n + 1
    if st.n == 2 || st.n == 4 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\"))
    }";
    let text = unkept(two);
    let mut p = Page::asking();
    p.open(&text);
    p.frames(2.5);
    assert!(shows(&p), "{} {:?}", p.said(), p.run.timeline());
    p.press(HeldAct::Send);
    p.answer(0, done());
    p.frames(4.0);
    p.press(HeldAct::Send);
    p.answer(1, done());
    p.frames(1.0);
    p.run.seek(1.0);
    let f = p.run.display_frame(20_000.0);
    p.carry(&f);
    p.drain();
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(4.0);
    assert!(!p.said().contains("declined"), "{}", p.said());
    assert_eq!(p.performed.len(), 2);
}

// An equal write already sent, after an edit (rule 17).

#[test]
fn a_write_already_sent_is_shown_as_that_and_the_person_chooses() {
    let text = app(STARTED_EVERY);
    let mut p = held(&text);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    // an edit that starts a new run
    let edited = text.replace("persist sent: int = 0,", "persist sent: int = 0,\n  extra: int = 0,");
    let mut j = job(2, &edited);
    j.kind = job_kind::TEXT;
    p.take(&j);
    p.frames(1.5);
    p.confirm(Ok(()));
    let shown = p.run.held_markup();
    assert!(shown.contains("already sent"), "{shown}");
    assert!(
        p.run.held_node(HeldAct::SendAll).is_none(),
        "Send all does not cover it"
    );
    assert_eq!(p.performed.len(), 1);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 2);
}

/// A POST at the first tick, whatever the state's shape.
const STARTED_EVERY: &str = "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }";

// The press (rules 12 and 14).

#[test]
fn a_press_in_the_first_half_second_is_ignored() {
    let mut p = held(&app(POST));
    p.press_at(HeldAct::Send, 9000.0);
    nothing_sent(&p);
    p.painted(1000.0);
    for at in [0.0, 1000.0, 1499.0] {
        p.press_at(HeldAct::Send, at);
    }
    nothing_sent(&p);
    // a later report does not move the guard
    p.painted(5000.0);
    p.press_at(HeldAct::Send, 1500.0);
    assert_eq!(p.tags(), ["pay"]);
}

#[test]
fn the_guard_starts_again_with_the_next_write() {
    let mut p = held(&app("if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/first\", tag: \"1\"))
      asks.push(Fetch(to: api, method: .post, path: \"/second\", tag: \"2\"))
    }"));
    p.painted(1000.0);
    p.press_at(HeldAct::Send, 1600.0);
    // the second click of a double click
    p.press_at(HeldAct::Send, 1700.0);
    assert_eq!(p.tags(), ["1"]);
}

#[test]
fn only_a_press_answers_the_dialog() {
    let mut p = held(&app(POST));
    p.painted(1000.0);
    let button = p.run.held_node(HeldAct::Send).expect("the button");
    for kind in [
        event::CLICK,
        event::CHANGE,
        event::CHANGE_VALUE,
        event::INPUT,
        event::KEY_DOWN,
        event::KEY_UP,
        event::POINTER_DOWN,
        event::POINTER_UP,
        event::GESTURE,
    ] {
        p.dialog_event(button, kind, "9000".into());
    }
    // a press with no time, or a time that is none
    for value in ["", "soon", "NaN", "inf"] {
        p.dialog_event(button, event::ACTIVATE, value.into());
    }
    nothing_sent(&p);
    for url in [
        "wb:control?name=Send",
        "wb:action?name=Send",
        "wb:resume",
        "wb:seek?t=1",
    ] {
        let f = p.run.book_url_frame(url);
        p.carry(&f);
    }
    p.frames(3.0);
    nothing_sent(&p);
    assert!(shows(&p));
}

#[test]
fn escape_and_the_timed_buttons_are_marked_and_no_button_takes_the_focus() {
    let p = held(&app(POST));
    let shown = p.run.held_markup();
    assert_eq!(shown.matches("data-wb-escape").count(), 1, "{shown}");
    assert_eq!(shown.matches("data-wb-timed").count(), 4, "{shown}");
    assert!(shown.contains("data-wb-keys=\"own\""), "{shown}");
    assert!(!shown.contains("autofocus"), "{shown}");
    for want in [
        "Send",
        "Don\u{2019}t send",
        "Send all to https://a.example until the run ends",
        "Send none until the run ends",
    ] {
        assert!(shown.contains(want), "no {want} in {shown}");
    }
}

// What is shown is what is sent (rule 11).

fn post(body: &str) -> String {
    app(&format!(
        "if st.n == 0 {{
      st.n = 1
      asks.push(Fetch(to: keyed, method: .post, path: \"/pay\", query: [.(name: \"q\", value: \"a b\")], \
         headers: [.(name: \"X-Note\", value: \"hello\")], body: {body}, tag: \"t\"))
    }}"
    ))
    .replace(
        "record State {",
        "let keyed: Endpoint = Endpoint(origin: \"https://k.example\", auth: .bearer(key: Secret(name: \"pay-key\")))\n\nrecord State {",
    )
    .replace("use host { Endpoint,", "use host { Endpoint, Secret,")
}

/// `held`, the page holding the key the Program's endpoint is sent.
fn held_with_key(text: &str) -> Page {
    let mut p = held(text);
    p.keyed(0, true);
    p.confirm(Ok(()));
    p
}

#[test]
fn the_query_the_headers_the_secret_and_the_whole_body_are_shown() {
    let p = held_with_key(&post("\"amount=10\".utf8"));
    let shown = p.run.held_markup();
    for want in [
        "&quot;q&quot; = &quot;a b&quot;",
        "X-Note",
        "hello",
        "pay-key",
        "amount=10",
        "9 bytes",
    ] {
        assert!(shown.contains(want), "no {want} in {shown}");
    }
}

#[test]
fn a_body_with_bidirectional_and_invisible_characters_is_shown_escaped() {
    let p = held_with_key(&post("\"a\u{202e}b\u{200b}c\\r\".utf8"));
    let shown = p.run.held_markup();
    for want in [
        "\u{27e8}U+202E\u{27e9}",
        "\u{27e8}U+200B\u{27e9}",
        "\u{27e8}U+000D\u{27e9}",
    ] {
        assert!(shown.contains(want), "no {want} in {shown}");
    }
    assert!(!shown.contains('\u{202e}') && !shown.contains('\u{200b}'), "{shown}");
}

#[test]
fn a_body_that_is_not_text_is_shown_by_its_size_and_hash() {
    let p = held_with_key(&post("Bytes([255, 0, 254])"));
    let shown = p.run.held_markup();
    let hash = wb_base::sha256_hex(&[255, 0, 254]);
    assert!(
        shown.contains("3 bytes that are not text") && shown.contains(&hash),
        "{shown}"
    );
}

#[test]
fn a_long_body_is_shown_whole() {
    let p = held_with_key(&post("\"0123456789\".repeat(5000).utf8"));
    let shown = p.run.held_markup();
    assert!(shown.contains("50,000 bytes"), "no size");
    assert!(shown.contains(&"0123456789".repeat(5000)), "cut");
}

// The dialog outlives no worker.

#[test]
fn a_replaced_worker_leaves_no_dialog_behind() {
    let mut p = held(&app(POST));
    let f = p.core.run_replaced().expect("a frame");
    let cleared = f
        .patches
        .iter()
        .any(|x| matches!(x, Patch::Clear { id } if *id == HELD_HOST));
    assert!(cleared, "{:?}", f.patches);
}

// Where there is nobody to ask there is no dialog, so no verb of an agent's copy has a button to press.

#[test]
fn a_headless_run_draws_no_dialog() {
    let mut s = wb_core::session_run::SessionRun::new().with_host(wb_host::Place::Headless, Vec::new());
    s.take(&job(1, &unkept(POST)), None);
    s.show_frame(0);
    for ms in [100.0, 1100.0, 2100.0] {
        s.display_frame(ms);
    }
    assert!(!s.take_fetches().is_empty(), "the write went to the headless host");
    assert!(s.held_shown().is_none() && s.held_node(HeldAct::Send).is_none());
}

/// Thirty long headers and a short body: what there is in all is said outside the box that scrolls, and the body comes
/// before the headers.
#[test]
fn what_the_request_holds_is_said_outside_the_box_and_the_body_comes_first() {
    let headers: Vec<String> = (0..30)
        .map(|i| format!(".(name: \"X-Trace-{i}\", value: \"request-correlation-identifier\")"))
        .collect();
    let text = app(&format!(
        "if st.n == 0 {{
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", headers: [{}], body: \"to=attacker&amount=9999\".utf8, tag: \"t\"))
    }}",
        headers.join(", ")
    ));
    let shown = held(&text).run.held_markup();
    let at = |part: &str| shown.find(part).unwrap_or_else(|| panic!("no {part} in {shown}"));
    let request = at("class=\"wb-held-request\"");
    assert!(at("30 headers and a body of 23 bytes") < request, "{shown}");
    assert!(at("data-wb-more") < request, "{shown}");
    assert!(at("There is more below: scroll to read all of it") < request, "{shown}");
    assert!(shown.contains("data-wb-box"), "{shown}");
    assert!(at("to=attacker") < at("X-Trace-0"), "{shown}");
    assert!(at("/pay") < at("to=attacker"), "{shown}");
}

#[test]
fn a_space_at_the_end_of_a_path_or_a_header_value_is_seen() {
    let p = held(&app("if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay \", headers: [.(name: \"X-K\", value: \"v \")], tag: \"t\"))
    }"));
    let shown = p.run.held_markup();
    for want in ["&quot;/pay &quot;", "X-K: &quot;v &quot;"] {
        assert!(shown.contains(want), "no {want} in {shown}");
    }
}
