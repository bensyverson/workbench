//! An `Ask` in a page (bench/HOST.md `[host.ask]`): the editor core remembers it before the page's performer calls
//! `sample`, what `sample` said goes back to the run that asked, a lost worker's ask is interrupted and never asked
//! again, and an edit does not spend the person's usage twice. The fake page is `fetch_page`'s; no model is called.

use crate::fetch_page::*;
use wb_abi::schema::job_kind;
use wb_abi::{Request, RunFile, RunJob};
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

const APP: &str = "bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record State { n: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, asks: inout [Ask max 4], got: [Answered max 4]) {
    st.n += 1
    PUSH
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + \"|done {request.tag} \" + answer.text
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

const ASK: &str = "asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")], tag: \"one\"))";

/// One ask at the first tick.
fn once() -> String {
    APP.replace("PUSH", &format!("if st.n == 1 {{ {ASK} }}"))
}

/// The same ask at the first tick and the third.
fn twice() -> String {
    APP.replace("PUSH", &format!("if st.n == 1 || st.n == 3 {{ {ASK} }}"))
}

fn titled(text: &str, title: &str) -> String {
    text.replace("/// Board", &format!("/// {title}"))
}

fn artifact(denied: &[Capability]) -> SessionRun {
    SessionRun::new()
        .with_host(Place::Artifact, denied.to_vec())
        .with_model_performer()
}

fn page_in(make: fn(&[Capability]) -> SessionRun) -> Page {
    let mut p = Page::new();
    p.make = make;
    p.run = make(&[]);
    p
}

fn open_in(make: fn(&[Capability]) -> SessionRun, text: &str) -> Page {
    let mut p = page_in(make);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p
}

fn open(text: &str) -> Page {
    open_in(artifact, text)
}

fn answer(p: &mut Page, at: usize, reply: &str) {
    let tag = p.performed[at].0;
    let f = p.run.performed_frame(tag, reply).expect("an ask this run waits on");
    p.carry(&f);
    p.drain();
    p.frames(0.2);
}

fn call(p: &Page, at: usize) -> &str {
    &p.calls[at].1
}

const YES: &str = r#"{"result":{"text":"yo"}}"#;

fn card(p: &Page) -> bool {
    p.run.pane_node(PaneAct::RunAnyway).is_some()
}

#[test]
fn an_ask_is_remembered_then_performed_with_the_call_the_core_made() {
    let mut p = open(&once());
    p.frames(1.5);
    assert!(!card(&p), "{}", p.run.pane_markup());
    assert_eq!(p.performed.len(), 1, "{}", p.said());
    assert!(
        call(&p, 0).contains(r#""modelTier":"quick""#) && call(&p, 0).contains(r#""refresh":true"#),
        "{}",
        call(&p, 0)
    );
    assert_eq!(p.said(), "", "no outcome before the place answers");
    answer(&mut p, 0, YES);
    assert_eq!(p.said(), "|done one yo");
}

#[test]
fn a_second_answer_and_a_tag_that_is_no_ask_say_nothing() {
    let mut p = open(&once());
    p.frames(1.5);
    let tag = p.performed[0].0;
    assert!(p.run.performed_frame(tag + 1, YES).is_none());
    assert!(
        p.run
            .fetched_frame(tag, r#"{"status": 200, "headers": []}"#, Vec::new())
            .is_none()
    );
    answer(&mut p, 0, YES);
    assert!(p.run.performed_frame(tag, YES).is_none());
    assert_eq!(p.said(), "|done one yo");
}

#[test]
fn what_sample_says_becomes_the_one_outcome() {
    for (reply, said) in [
        (r#"{"error":{"code":"not_granted"}}"#, "|refused declined"),
        (r#"{"error":{"code":"rate_limited"}}"#, "|refused limited"),
        (r#"{"missing":"sample"}"#, "|refused notOffered"),
        ("garbage", "|failed the place's answer did not read"),
    ] {
        let mut p = open(&once());
        p.frames(1.5);
        answer(&mut p, 0, reply);
        assert_eq!(p.said(), said, "{reply}");
    }
}

#[test]
fn a_plain_page_offers_no_model_and_calls_nothing() {
    let plain: fn(&[Capability]) -> SessionRun = |d| {
        SessionRun::new()
            .with_host(Place::Page, d.to_vec())
            .with_model_performer()
    };
    let mut p = open_in(plain, &once());
    assert!(card(&p), "{}", p.run.pane_markup());
    assert!(p.run.pane_markup().contains("host.model is not offered here"));
    p.approve();
    p.frames(2.0);
    assert!(p.performed.is_empty());
    assert_eq!(p.said(), "|refused notOffered");
}

#[test]
fn an_artifact_without_a_performer_or_told_to_deny_refuses() {
    let bare: fn(&[Capability]) -> SessionRun = |d| SessionRun::new().with_host(Place::Artifact, d.to_vec());
    let denied: fn(&[Capability]) -> SessionRun = |_| {
        SessionRun::new()
            .with_host(Place::Artifact, vec![Capability::Model])
            .with_model_performer()
    };
    for make in [bare, denied] {
        let mut p = open_in(make, &once());
        if card(&p) {
            p.approve();
        }
        p.frames(2.0);
        assert!(p.performed.is_empty());
        assert_eq!(p.said(), "|refused notOffered");
    }
}

#[test]
fn a_fetch_is_still_refused_where_asks_are_performed() {
    let mut p = open(STARTED);
    if card(&p) {
        p.approve();
    }
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert!(p.performed.is_empty(), "{:?}", p.tags());
    assert_eq!(p.said(), "|refused notOffered");
}

#[test]
fn a_lost_worker_s_ask_is_interrupted_once_and_never_asked_again() {
    for log_arrives in [true, false] {
        let mut p = page_in(artifact);
        p.log_arrives = log_arrives;
        let units: Vec<u16> = once().encode_utf16().collect();
        p.core.load("app.bench", &units, 0.0);
        let j = settled(&mut p.core, None, 1000.0);
        p.take(&j);
        p.frames(2.5);
        assert_eq!(p.performed.len(), 1);
        p.lose(&once());
        p.frames(3.0);
        assert_eq!(p.performed.len(), 1, "asked again (log {log_arrives})");
        assert_eq!(p.said(), "|failed interrupted", "log {log_arrives}");
        p.lose(&once());
        p.frames(2.0);
        assert_eq!(p.performed.len(), 1);
        assert_eq!(p.said(), "|failed interrupted");
    }
}

#[test]
fn an_ask_the_recovered_run_does_not_make_again_is_interrupted_as_well() {
    let mut p = page_in(artifact);
    p.log_arrives = false;
    let units: Vec<u16> = once().encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.frames(2.5);
    p.lose(&APP.replace("PUSH", ""));
    p.frames(2.0);
    assert_eq!(p.performed.len(), 1);
    assert_eq!(p.said(), "|failed interrupted");
}

#[test]
fn an_answered_ask_keeps_its_answer_through_a_recovery() {
    let mut p = open(&once());
    p.frames(1.5);
    answer(&mut p, 0, YES);
    p.lose(&once());
    p.frames(2.0);
    assert_eq!(p.performed.len(), 1);
    assert_eq!(p.said(), "|done one yo");
}

#[test]
fn an_edit_that_restarts_the_run_takes_the_stored_answer_and_a_repeat_in_one_run_does_not() {
    let mut p = open(&twice());
    p.frames(3.5);
    assert_eq!(p.performed.len(), 2);
    for at in [0, 1] {
        assert!(call(&p, at).contains("refresh"), "{}", call(&p, at));
    }
    assert_eq!(p.edit(&titled(&twice(), "Panel"), 10_000.0), Taken::Restarted);
    p.frames(3.5);
    assert_eq!(p.performed.len(), 4, "{}", p.said());
    assert!(!call(&p, 2).contains("refresh"), "{}", call(&p, 2));
    assert!(call(&p, 3).contains("refresh"), "a repeat in one run: {}", call(&p, 3));
}

#[test]
fn a_run_a_person_starts_asks_afresh() {
    let mut p = open(&once());
    p.frames(1.5);
    let units: Vec<u16> = once().encode_utf16().collect();
    p.core.load("app.bench", &units, 10_000.0);
    let j = settled(&mut p.core, None, 11_000.0);
    p.take(&j);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2);
    assert!(call(&p, 1).contains("refresh"), "{}", call(&p, 1));
}

#[test]
fn an_edit_that_adds_a_model_raises_the_tier_or_adds_search_is_held_on_the_card() {
    for (to, named) in [
        ("Model(tier: .best)", "host.model best"),
        ("Model(tier: .fast, search: true)", "host.model fast with search"),
        ("Model(tier: .balanced)", "host.model balanced"),
    ] {
        let mut p = open(&once());
        p.frames(1.5);
        let edited = titled(&once().replace("Model(tier: .fast)", to), "Two");
        assert_eq!(p.edit(&edited, 10_000.0), Taken::Kept, "{to}");
        assert!(p.run.pane_markup().contains(named), "{}", p.run.pane_markup());
        p.frames(1.0);
        assert_eq!(p.performed.len(), 1, "asked a model nobody approved");
        p.approve();
        p.frames(2.0);
        let last = p.calls.last().expect("asked").1.clone();
        assert!(last.contains("modelTier"), "{last}");
    }
}

const ASKER: &str = "bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }
export builder Asker { x: int = 0 }

let ai: Model = Model(tier: .fast)
record State { n: int = 0, said: String = \"\" }
pub language Asker {
  fn clock(p: Asker) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Asker) -> State { return State() }
  fn step(st: inout State, p: Asker, asks: inout [Ask max 4], got: [Answered max 4]) {
    st.n += 1
    if st.n == 1 { asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")])) }
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + \"|done \" + answer.text
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
  fn text(st: State, p: Asker) -> String { return st.said }
}
pub ui Asker {
  /// Board
  fn board(st: State, p: Asker, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

const BENCH: &str = "bench 1
use workbench { Workbench }
use asker { Asker }

let one = Asker()

pub let w = Workbench()
  .part(one)
  .show(one.view.board)
";

fn bench_job(n: u32, part: &str) -> RunJob {
    RunJob {
        files: vec![RunFile {
            pkg: 0,
            path: "asker/asker.bench".into(),
            bytes: part.into(),
        }],
        ..job(n, BENCH)
    }
}

fn bench_open(part: &str) -> Page {
    let mut p = page_in(artifact);
    let a = p.run.take(&bench_job(1, part), None);
    assert!(a.report.diags.iter().all(|d| d.severity != 0), "{:?}", a.report.diags);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p
}

#[test]
fn a_workbench_s_ask_is_performed_and_answered() {
    let mut p = bench_open(ASKER);
    p.frames(1.5);
    assert_eq!(p.performed.len(), 1, "{:?}", p.run.take_effect_events());
    let tag = p.performed[0].0;
    p.run.take_effect_events();
    let f = p.run.performed_frame(tag, YES).expect("waits");
    p.carry(&f);
    p.frames(1.5);
    let events = format!("{:?}", p.run.take_effect_events());
    assert!(events.contains("Answered") && events.contains("yo"), "{events}");
}

#[test]
fn a_workbench_s_ask_after_a_loss_is_asked_again_by_the_new_run_and_takes_the_stored_answer() {
    let mut p = bench_open(ASKER);
    p.frames(1.5);
    p.trap();
    // nothing of a workbench's run is kept to recover: the job is a plain one, with what the editor core remembers
    let kept = settled(&mut p.core, Some("bench 1\n// two\n"), 1000.0);
    assert_eq!(kept.kind, job_kind::TEXT);
    let mut next = bench_job(2, ASKER);
    next.log = kept.log;
    let a = p.run.take(&next, None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "the run starts over");
    assert!(!call(&p, 1).contains("refresh"), "{}", call(&p, 1));
}

#[test]
fn a_workbench_edit_that_names_a_better_model_is_held() {
    let mut p = bench_open(ASKER);
    p.frames(1.5);
    let better = ASKER.replace("tier: .fast", "tier: .best");
    assert_eq!(p.take(&bench_job(2, &better)), Taken::Kept);
    assert!(
        p.run.pane_markup().contains("host.model best"),
        "{}",
        p.run.pane_markup()
    );
    p.frames(2.0);
    assert!(p.calls.iter().all(|(_, c)| c.contains("quick")), "{:?}", p.calls);
}

#[test]
fn a_perform_is_only_ever_after_the_tail_that_says_what_to_forget() {
    let mut p = open(&once());
    let mut seen = false;
    for step in 1..=20 {
        let f = p.run.display_frame(f64::from(step * 100));
        seen |= f.requests.iter().any(|r| matches!(r, Request::Perform { .. }));
        p.carry(&f);
        p.drain();
    }
    assert!(seen);
}

#[test]
fn a_workbench_s_ask_has_an_outcome_even_where_the_place_s_answer_cannot_be_an_input() {
    let mut p = bench_open(ASKER);
    p.frames(1.5);
    let tag = p.performed[0].0;
    p.run.take_effect_events();
    // a response is no answer to an ask, so the input type rejects it
    let f = p.run.effect_answered(tag, done());
    p.carry(&f);
    p.frames(1.5);
    let events = format!("{:?}", p.run.take_effect_events());
    // logged: without an input the run takes, nothing is
    assert!(events.contains("Answered"), "{events}");
}

/// `text` with a State field more: taken in place, and the state derived anew.
fn anew(text: &str) -> String {
    text.replace("n: int = 0,", "n: int = 0, extra: int = 0,")
}

#[test]
fn a_write_is_held_where_an_edit_in_place_starts_the_state_over() {
    let mut p = opened(&app(POST));
    p.frames(1.5);
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["pay"]);
    let edited = anew(&app(POST));
    assert_eq!(p.edit(&edited, 10_000.0), Taken::InPlace);
    p.frames(2.0);
    p.confirm(Ok(()));
    p.frames(2.0);
    assert_eq!(p.tags(), ["pay"], "posted again: {}", p.said());
    // the person is asked about the one already sent, and does not send it
    assert_eq!(p.said(), "|refused declined");
    // what the run in force held, a recovery holds
    p.lose(&edited);
    p.frames(2.0);
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["pay"], "{}", p.said());
    // the held one's, and that of the first, which was still out when the worker went
    assert_eq!(p.said(), "|refused declined|failed pay interrupted");
}

#[test]
fn a_write_the_new_state_makes_different_goes() {
    let mut p = opened(&app(POST));
    p.frames(1.5);
    p.confirm(Ok(()));
    let edited = anew(&app(POST)).replace("/pay", "/refund");
    assert_eq!(p.edit(&edited, 10_000.0), Taken::InPlace);
    p.frames(2.0);
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["pay", "pay"], "{}", p.said());
}

#[test]
fn a_loss_right_after_such_an_edit_keeps_it_apart_from_what_was_handed_before() {
    let mut p = open(&once());
    p.frames(1.5);
    answer(&mut p, 0, YES);
    let edited = anew(&once());
    assert_eq!(p.edit(&edited, 10_000.0), Taken::InPlace);
    p.frames(3.0);
    assert_eq!(p.performed.len(), 2, "the guard is open again");
    assert!(!call(&p, 1).contains("refresh"), "{}", call(&p, 1));
    p.lose(&edited);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "asked again by a recovery");
}

#[test]
fn equal_asks_at_one_instant_after_a_restart_take_the_stored_answer_and_a_later_one_does_not() {
    // two at the first tick, one more at the third
    let text = APP.replace(
        "PUSH",
        &format!("if st.n == 1 {{ {ASK}\n {ASK} }}\n    if st.n == 3 {{ {ASK} }}"),
    );
    let mut p = open(&text);
    p.frames(3.5);
    assert_eq!(p.performed.len(), 3);
    assert_eq!(p.edit(&titled(&text, "Panel"), 10_000.0), Taken::Restarted);
    p.frames(3.5);
    let refreshed: Vec<bool> = p.calls[3..].iter().map(|c| c.1.contains("refresh")).collect();
    assert_eq!(refreshed, [false, false, true]);
}

fn preferring(more: &str) -> String {
    once().replace(
        "Model(tier: .fast)",
        &format!("Model(tier: .fast, prefer: \"small-local\"{more})"),
    )
}

#[test]
fn an_ask_of_a_preferring_model_goes_to_sample_as_any_other_and_comes_back_by_its_tier() {
    let mut plain = open(&once());
    plain.frames(1.5);
    let text = preferring("").replace("answer.text", "answer.text + \" {answer.by}\"");
    let mut p = open(&text);
    p.frames(1.5);
    assert_eq!(p.performed.len(), 1, "{}", p.said());
    assert_eq!(call(&p, 0), call(&plain, 0));
    answer(&mut p, 0, YES);
    assert_eq!(p.said(), "|done one yo tier");
}

#[test]
fn an_ask_of_a_model_that_must_not_fall_back_is_refused_in_an_artifact_and_never_sent() {
    let mut p = open(&preferring(", fallback: .refuse"));
    p.frames(2.0);
    assert!(p.performed.is_empty(), "{:?}", p.calls);
    assert!(!card(&p), "{}", p.run.pane_markup());
    assert_eq!(p.said(), "|refused notOffered");
}

#[test]
fn an_edit_that_changes_what_a_model_prefers_or_whether_it_falls_back_is_held_on_the_card() {
    let was = preferring("");
    for (to, named) in [
        (
            preferring("").replace("small-local", "other-model"),
            "host.model fast, preferring other-model",
        ),
        (preferring(", fallback: .refuse"), "host.model small-local only"),
        (once(), "host.model fast"),
    ] {
        let mut p = open(&was);
        p.frames(1.5);
        assert_eq!(p.edit(&titled(&to, "Two"), 10_000.0), Taken::Kept, "{named}");
        assert!(card(&p), "{named}");
        assert!(p.run.pane_markup().contains(named), "{}", p.run.pane_markup());
        p.frames(1.0);
        assert_eq!(p.performed.len(), 1, "{named}: asked a model nobody approved");
    }
}
