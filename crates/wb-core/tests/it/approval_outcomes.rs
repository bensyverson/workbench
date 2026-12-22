//! What a Program is told of a write, and when the dialog says it was already sent (bench/HOST.md `[host.outcome]`,
//! `[host.approval]`): never `.declined` for one that may have left, one outcome each, and a warning until the person
//! says yes.

use crate::approval::{held, nothing_sent, shows};
use crate::fetch_page::*;
use crate::session_run_host::click;
use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Request, RunJob};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::session_run::{Taken, log_kind};
use wb_run::{Outcome, Refusal};

/// An equal POST at the first tick and at the fourth.
const TWICE: &str = "st.n = st.n + 1
    if st.n == 1 || st.n == 4 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
    }";

/// Two equal POSTs of one step.
const PAIR: &str = "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
    }";

/// A page whose editor core holds `text`, as it must for an edit from a scrubbed moment to branch.
fn loaded_from_the_editor(text: &str) -> Page {
    let mut p = Page::asking();
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p
}

/// Loses the worker twice; the Program has `want` both times.
#[track_caller]
fn survives_loss(p: &mut Page, text: &str, want: &str) {
    for round in ["a loss", "a second loss"] {
        p.lose(text);
        p.loaded(Some("{}"));
        p.frames(3.0);
        assert_eq!(p.said(), want, "after {round}");
    }
}

/// Makes `text` the run's from the moment `t`, leaving the history after it behind.
fn branch_at(p: &mut Page, t: f64, text: &str) {
    let patches = p.run.seek(t);
    let announced = p.run.take_step();
    p.carry(&wb_abi::Frame {
        patches,
        ..wb_abi::Frame::default()
    });
    p.drain();
    let f = p.run.show_frame(0);
    p.carry(&f);
    if let Some((step, _)) = announced.or(p.run.take_step()) {
        p.core.at_step(step, p.run.moves(), 80_000.0);
    }
    assert_ne!(p.edit(&format!("{text}\n// branched\n"), 90_000.0), Taken::Stale);
}

#[test]
fn a_performer_that_declines_gives_no_third_outcome() {
    let text = unkept(TWICE);
    let mut p = Page::asking();
    p.open(&text);
    p.frames(1.5);
    p.press(HeldAct::Decline);
    p.frames(4.0);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    p.answer(0, Outcome::Refused(Refusal::Declined));
    p.frames(2.0);
    survives_loss(&mut p, &text, "|refused declined|refused declined");
}

#[test]
fn a_write_past_its_limit_does_not_answer_for_an_equal_one_that_was_sent() {
    let text = app(PAIR).replace(
        "origin: \"https://a.example\")",
        "origin: \"https://a.example\", limit: .(perHour: 1))",
    );
    let mut p = held(&text);
    p.press(HeldAct::Send);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 1);
    assert_eq!(p.said(), "|refused limited");
    survives_loss(&mut p, &text, "|refused limited|failed t interrupted");
}

/// The declined outcome is logged after the second write was pushed, and a branch from between logs it again.
#[test]
fn a_branch_that_logs_a_declined_outcome_again_keeps_its_mark() {
    let text = unkept(
        "st.n = st.n + 1
    if st.n == 1 || st.n == 2 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
    }",
    );
    let mut p = loaded_from_the_editor(&text);
    p.frames(3.5);
    p.press(HeldAct::Decline);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    p.frames(1.0);
    branch_at(&mut p, 2.5, &text);
    p.frames(2.0);
    assert_eq!(p.said(), "|refused declined");
    let edited = format!("{text}\n// branched\n");
    p.lose(&edited);
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(p.said(), "|refused declined|failed t interrupted");
}

/// The first of two writes is answered after the second was handed over, and after a recovery a branch cuts that
/// answer from the log: the first is still remembered.
#[test]
fn an_answered_write_a_branch_cuts_the_outcome_of_is_never_said_to_be_declined() {
    let text = unkept(
        "st.n = st.n + 1
    if st.n == 1 {
      asks.push(Fetch(to: api, method: .post, path: \"/first\", tag: \"1\", body: \"once\".utf8))
    }
    if st.n == 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/second\", tag: \"2\"))
    }",
    );
    let mut p = loaded_from_the_editor(&text);
    p.frames(1.5);
    p.press(HeldAct::Send);
    p.frames(2.0);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 2);
    p.answer(0, done());
    p.frames(2.0);
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(1.0);
    branch_at(&mut p, 2.0, &text);
    p.frames(1.0);
    let edited = format!("{text}\n// branched\n");
    p.lose(&edited);
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert!(!p.said().contains("declined"), "{}", p.said());
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

/// What the editor core carries to a recovery for the writes handed over: entries and their bytes.
fn carried(p: &mut Page) -> (usize, String) {
    let frame = p.core.run_lost(0.0).expect("a frame");
    let job = frame
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => RunJob::decode(bytes).ok(),
            _ => None,
        })
        .expect("a job");
    let handed = job.log.entries.iter().filter(|e| e.kind == log_kind::HANDED);
    (handed.clone().count(), handed.map(|e| e.value.as_str()).collect())
}

#[test]
fn an_answered_write_is_kept_without_its_request() {
    let text = app("st.n = st.n + 1
    if st.n <= 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/beat\", tag: \"{st.n}\", body: \"0123456789\".repeat(100).utf8))
    }");
    let mut p = Page::asking();
    p.open(&text);
    p.frames(1.5);
    p.confirm(Ok(()));
    p.press(HeldAct::SendAll);
    let mut answered = 0;
    for _ in 0..5 {
        p.frames(1.0);
        p.confirm(Ok(()));
        while answered < p.performed.len() {
            p.answer(answered, done());
            answered += 1;
        }
    }
    p.frames(2.0);
    assert_eq!(answered, 3);
    let (held, kept) = carried(&mut p);
    assert_eq!(held, 3);
    assert!(!kept.contains("/beat") && !kept.contains("blobs"), "{kept}");
    assert!(kept.len() < 3 * 250, "{} bytes: {kept}", kept.len());
    assert_eq!(
        kept.matches("endpoints").count(),
        1,
        "the latest alone names the run's list: {kept}"
    );
}

/// An outcome a branch logs again is no new answer: the equal write still out keeps its request.
#[test]
fn an_outcome_logged_again_answers_no_second_write() {
    let text = unkept(
        "st.n = st.n + 1
    if st.n == 1 || st.n == 2 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
    }",
    );
    let mut p = loaded_from_the_editor(&text);
    p.frames(2.5);
    p.press(HeldAct::Send);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 2);
    p.frames(1.0);
    p.answer(0, done());
    // between the second push and the first's answer
    branch_at(&mut p, 1.5, &text);
    let (held, kept) = carried(&mut p);
    assert_eq!(held, 2);
    assert_eq!(count(&kept, "\"request\""), 1, "{kept}");
}

/// A scrub cuts the outcome from the kept log and playing on sends it again: still the first write's answer.
#[test]
fn an_outcome_sent_again_after_a_scrub_answers_no_second_write() {
    let text = unkept(
        "st.n = st.n + 1
    if st.n == 1 || st.n == 2 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"t\"))
    }",
    );
    let mut p = loaded_from_the_editor(&text);
    p.frames(2.5);
    p.press(HeldAct::Send);
    p.press(HeldAct::Send);
    p.answer(0, done());
    p.frames(1.0);
    let patches = p.run.seek(1.5);
    p.carry(&wb_abi::Frame {
        patches,
        ..wb_abi::Frame::default()
    });
    p.drain();
    p.frames(0.5);
    let patches = p.run.seek(1e9);
    p.carry(&wb_abi::Frame {
        patches,
        ..wb_abi::Frame::default()
    });
    p.drain();
    p.frames(1.0);
    assert_eq!(p.said(), "|done t");
    let (held, kept) = carried(&mut p);
    assert_eq!(held, 2);
    assert_eq!(count(&kept, "\"request\""), 1, "{kept}");
}

// An equal write already sent: said until the person says yes to one.

/// A run that posted `/pay` once, then an edit that starts a new run of `second`, its kept values stored.
fn sent_then(second: &str) -> Page {
    let first = "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }";
    let mut p = Page::asking();
    p.open(&unkept(first));
    p.frames(1.5);
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    let edited = unkept(second).replace("n: int = 0,", "n: int = 0,\n  extra: int = 0,");
    let mut j = job(2, &edited);
    j.kind = job_kind::TEXT;
    p.take(&j);
    p.frames(1.5);
    p
}

fn warns(p: &Page) -> bool {
    p.run.held_markup().contains("already sent")
}

#[test]
fn a_declined_already_sent_write_still_says_so_and_send_all_leaves_it() {
    let mut p = sent_then(
        "st.n = st.n + 1
    if st.n == 1 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
      asks.push(Fetch(to: api, method: .post, path: \"/other\", tag: \"o\"))
    }
    if st.n == 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }",
    );
    assert!(warns(&p), "{}", p.run.held_markup());
    p.press(HeldAct::Decline);
    p.press(HeldAct::SendAll);
    p.frames(3.0);
    assert_eq!(p.tags(), ["pay", "o"], "sent again with no word");
    assert!(warns(&p), "{}", p.run.held_markup());
}

#[test]
fn after_a_yes_an_equal_write_is_an_ordinary_one() {
    let mut p = sent_then(
        "st.n = st.n + 1
    if st.n <= 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }",
    );
    assert!(warns(&p), "{}", p.run.held_markup());
    p.press(HeldAct::Send);
    p.frames(1.0);
    assert!(shows(&p) && !warns(&p), "{}", p.run.held_markup());
    p.press(HeldAct::SendAll);
    p.frames(3.0);
    assert!(!shows(&p), "{}", p.run.held_markup());
    assert_eq!(p.performed.len(), 4);
}

/// Both wait before either is answered: the second says so while the first is not sent, and no longer once it is.
#[test]
fn a_queued_write_is_judged_when_it_is_shown() {
    let pair = "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }";
    let mut p = sent_then(pair);
    p.press(HeldAct::Decline);
    assert!(warns(&p), "{}", p.run.held_markup());
    let mut p = sent_then(pair);
    p.press(HeldAct::Send);
    assert!(shows(&p) && !warns(&p), "{}", p.run.held_markup());
}

#[test]
fn send_all_given_before_an_already_sent_write_leaves_it_on_the_dialog() {
    let mut p = sent_then(
        "st.n = st.n + 1
    if st.n == 1 {
      asks.push(Fetch(to: api, method: .post, path: \"/x\", tag: \"x\"))
    }
    if st.n == 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }",
    );
    p.press(HeldAct::SendAll);
    p.frames(4.0);
    assert_eq!(p.tags(), ["pay", "x"]);
    assert!(warns(&p), "{}", p.run.held_markup());
}

#[test]
fn send_all_leaves_an_already_sent_write_that_waits_behind() {
    let mut p = sent_then(
        "if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/x\", tag: \"x\"))
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }",
    );
    p.press(HeldAct::SendAll);
    assert_eq!(p.tags(), ["pay", "x"]);
    assert!(warns(&p), "{}", p.run.held_markup());
}

/// Posts once per state, to a path read at build time. On a demand clock moving the param builds the Program again and
/// `init` runs, with no new job from the editor core; the next input, the first write's answer, steps it.
fn once_per_state(path: &str) -> String {
    let push = "asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"start\"))";
    assert!(STARTED.contains(push));
    STARTED
        .replace("for x in s {", "if st.pushed == false {\n      st.pushed = true")
        .replace(push, &push.replace("\"/pay\"", path))
        .replace(
            "record State { said: String = \"\" }",
            "let size = param(1, in: 0...9)\nlet base: int = size.value\n\nrecord State { pushed: bool = false, said: String = \"\" }",
        )
}

/// Sends the first write with *Send all*, then moves the param.
fn sent_all_then_started_over(path: &str) -> Page {
    let mut p = held(&once_per_state(path));
    p.press(HeldAct::SendAll);
    assert!(!shows(&p));
    assert_eq!(p.performed.len(), 1);
    let (slider, _) = p.run.live().expect("a run").slider_nodes("size").expect("its slider");
    let ev = wb_core::session_run::book::node_event(slider, event::INPUT, "2");
    let f = p.run.event_frame(&ev).expect("the slider");
    p.carry(&f);
    p.drain();
    p.answer(0, done());
    p.confirm(Ok(()));
    p
}

#[test]
fn a_state_that_starts_over_ends_send_all() {
    let p = sent_all_then_started_over("\"/pay{base}\"");
    assert!(shows(&p) && !warns(&p), "{}", p.run.held_markup());
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn a_write_sent_before_the_state_started_over_is_one_already_sent() {
    let p = sent_all_then_started_over("\"/pay\"");
    assert!(shows(&p) && warns(&p), "{}", p.run.held_markup());
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn a_write_waiting_for_the_store_that_a_branch_leaves_is_never_shown() {
    let text = app("st.n = st.n + 1
    if st.n == 3 {
      st.sent = st.sent + 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"3\"))
    }");
    let mut p = loaded_from_the_editor(&text);
    p.frames(3.5);
    assert!(!shows(&p), "the store first");
    branch_at(&mut p, 1.5, &text);
    p.confirm(Ok(()));
    assert!(!shows(&p), "{}", p.run.held_markup());
    nothing_sent(&p);
}

#[test]
fn only_the_dialog_itself_says_it_was_painted() {
    let mut p = held(&app(POST));
    let (_, serial) = p.run.held_shown().expect("a dialog");
    let button = p.run.held_node(HeldAct::Send).expect("the button");
    p.dialog_event(button, event::CHANGE_VALUE, format!("{serial} 1000"));
    p.press_at(HeldAct::Send, 5000.0);
    nothing_sent(&p);
}

/// *Send none* declines with nobody acting, so those answers are the run's own, and a Program that asks again with
/// each comes to rest.
#[test]
fn a_program_that_asks_again_under_send_none_comes_to_rest() {
    let again = STARTED.replace(
        "st.said = st.said + \"|refused {why}\"",
        "asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"again\"))",
    );
    assert_ne!(again, STARTED);
    let mut p = held(&again);
    p.painted(1000.0);
    // the press without the harness's drain, which a run that never rests would not come out of
    let press = Event {
        kind: event::ACTIVATE,
        value: "1600".into(),
        ..click(p.run.held_node(HeldAct::SendNone).expect("the button"))
    };
    let f = p.run.event_frame(&press).expect("a frame");
    p.carry(&f);
    for _ in 0..1000 {
        if !p.run.has_more() {
            break;
        }
        let f = p.run.continue_frame();
        p.carry(&f);
    }
    assert!(!p.run.has_more(), "the run never rests");
    assert!(p.run.waiting_answers() > 0);
    nothing_sent(&p);
}

/// Two outcomes alike in every field are two: each branch logs both again.
#[test]
fn equal_outcomes_each_outlive_a_second_branch() {
    let text = app(PAIR).replace("persist sent", "sent");
    let mut p = loaded_from_the_editor(&text);
    p.frames(1.5);
    p.press(HeldAct::SendNone);
    p.frames(2.0);
    assert_eq!(p.said(), "|refused declined|refused declined");
    for round in ["one", "two"] {
        branch_at(&mut p, 0.5, &format!("{text}\n// {round}\n"));
        p.frames(2.0);
        assert_eq!(p.said(), "|refused declined|refused declined", "after branch {round}");
    }
}

/// An edit from an earlier moment leaves a held write behind, and its replay goes in slices: a press that comes before
/// the dialog is drawn again sends nothing.
#[test]
fn a_press_on_a_write_a_branch_just_left_behind_sends_nothing() {
    let text = unkept(
        "st.n = st.n + 1
    if st.n == 3 {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"3\"))
    }",
    );
    let mut p = loaded_from_the_editor(&text);
    p.frames(3.5);
    assert!(shows(&p));
    p.painted(1000.0);
    let patches = p.run.seek(1.5);
    let announced = p.run.take_step();
    p.carry(&wb_abi::Frame {
        patches,
        ..wb_abi::Frame::default()
    });
    p.drain();
    if let Some((step, _)) = announced.or(p.run.take_step()) {
        p.core.at_step(step, p.run.moves(), 8000.0);
    }
    let j = settled(&mut p.core, Some(&format!("{text}\n// edited\n")), 9000.0);
    let taken = p.run.take(&j, None).taken;
    assert_ne!(taken, Taken::Stale);
    p.press_at(HeldAct::Send, 9000.0);
    p.drain();
    nothing_sent(&p);
}
