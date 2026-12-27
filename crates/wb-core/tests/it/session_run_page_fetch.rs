//! A plain page's fetch in the run worker (bench/HOST.md `[host.page-fetch]`): what is handed to the page, the question
//! for a key ahead of everything that could hold or count a request, *Not now*, and what each answer of the page's comes
//! to. The fake page is `fetch_page`'s; its answers are the test's.

use crate::approval::{held, shows};
use crate::fetch_page::*;
use wb_abi::{Performer, RunFile, RunJob};
use wb_base::{Value, parse};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

const KEYED: &str =
    "Endpoint(origin: \\\"https://a.example\\\", auth: .header(name: \\\"X-Key\\\", key: Secret(name: \\\"a_key\\\")))";

/// `ask` against an endpoint that is sent a key.
fn keyed(ask: &str) -> String {
    let endpoint = KEYED.replace("\\\"", "\"");
    app(ask)
        .replace("Endpoint(origin: \"https://a.example\")", &endpoint)
        .replace("use host { Endpoint,", "use host { Endpoint, Secret,")
}

const GET: &str = "if st.n == 0 {
      st.n = 1
      asks.push(api.get(\"/rate\", \"rate\"))
    }";

/// Two reads at the first tick and one more at the third.
const READS: &str = "st.n += 1
    if st.n == 1 {
      asks.push(api.get(\"/one\", \"one\"))
      asks.push(api.get(\"/two\", \"two\"))
    }
    if st.n == 3 {
      asks.push(api.get(\"/three\", \"three\"))
    }";

fn opened_in(make: fn(&[Capability]) -> SessionRun, denied: &[Capability], text: &str) -> Page {
    let mut p = Page::denying(denied);
    p.make = make;
    p.run = make(denied);
    p.open(text);
    p.frames(1.5);
    p.confirm(Ok(()));
    p
}

impl Page {
    /// The page's answer to the `at`th request performed.
    fn fetched(&mut self, at: usize, reply: &str, body: &[u8]) {
        let tag = self.performed[at].0;
        let f = self.run.fetched_frame(tag, reply, body.to_vec()).expect("a fetch out");
        self.carry(&f);
        self.drain();
    }

    fn call(&self, at: usize) -> Value {
        parse(&self.calls[at].1).expect("a call")
    }
}

const OK: &str = r#"{"status": 200, "headers": [["content-type", "text/plain"]]}"#;

fn text_of<'v>(v: &'v Value, key: &str) -> &'v str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

#[test]
fn a_page_performs_a_granted_read_and_asks_nothing() {
    let p = held(&app(GET));
    assert!(p.keys.is_empty() && !shows(&p), "{}", p.run.held_markup());
    assert_eq!(p.tags(), ["rate"]);
    assert_eq!(p.by[0].1, Performer::Fetch);
    let call = p.call(0);
    assert_eq!(text_of(&call, "method"), "GET");
    assert_eq!(text_of(&call, "url"), "https://a.example/rate");
}

#[test]
fn a_write_is_held_for_the_person_and_sent_once_on_a_yes() {
    let mut p = held(&app(POST));
    assert!(p.performed.is_empty() && shows(&p));
    p.press(HeldAct::Send);
    p.frames(2.0);
    assert_eq!(p.tags(), ["pay"]);
    assert_eq!(text_of(&p.call(0), "method"), "POST");
    p.fetched(0, OK, b"paid");
    p.frames(1.5);
    assert_eq!(p.said(), "|done pay");
    assert_eq!(p.performed.len(), 1);
}

/// The key is asked for by the request, before the store, the limit and the approval: nothing is shown, counted or
/// sent until the page says it holds one.
#[test]
fn a_key_is_asked_for_ahead_of_everything_else() {
    let limited = keyed(POST).replace("Endpoint(origin", "Endpoint(limit: .(perHour: 1), origin");
    let mut p = held(&limited);
    assert_eq!(p.keys.len(), 1);
    let (_, file, origin, secret) = &p.keys[0];
    assert_eq!(
        (file.as_str(), origin.as_str(), secret.as_str()),
        ("app.bench", "https://a.example", "a_key")
    );
    assert!(!shows(&p) && p.performed.is_empty(), "{}", p.run.held_markup());
    p.frames(2.0);
    assert!(p.keys.len() == 1 && p.performed.is_empty());
    p.keyed(0, true);
    p.confirm(Ok(()));
    assert!(shows(&p) && p.performed.is_empty(), "the yes is still to be had");
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    let call = p.call(0);
    let auth = call.get("auth").expect("auth");
    assert_eq!(text_of(auth, "header"), "X-Key");
    assert_eq!(text_of(auth, "secret"), "a_key");
    assert_eq!(text_of(auth, "file"), "app.bench");
}

#[test]
fn requests_that_need_one_key_wait_on_one_question_in_the_order_they_were_pushed() {
    let mut p = held(&keyed(READS));
    assert_eq!(p.keys.len(), 1);
    p.keyed(0, true);
    assert_eq!(p.tags(), ["one", "two"]);
    // the core keeps no word that a key is held: the next request asks again, and the page answers at once
    p.frames(2.0);
    assert_eq!(p.keys.len(), 2);
    p.keyed(1, true);
    assert_eq!(p.tags(), ["one", "two", "three"]);
}

#[test]
fn not_now_declines_that_request_and_later_ones_and_no_other() {
    let both = keyed(READS)
        .replace(
            "let api:",
            "let open: Endpoint = Endpoint(origin: \"https://b.example\")\nlet api:",
        )
        .replace(
            "asks.push(api.get(\"/two\", \"two\"))",
            "asks.push(api.get(\"/two\", \"two\"))\n      asks.push(open.get(\"/free\", \"free\"))",
        );
    let mut p = held(&both);
    assert_eq!(p.tags(), ["free"], "a read of an endpoint with no auth goes");
    p.keyed(0, false);
    p.frames(5.0);
    assert_eq!(p.tags(), ["free"]);
    assert_eq!(p.keys.len(), 1, "it is not asked again");
    assert_eq!(count(&p.said(), "|refused declined"), 3, "{}", p.said());
}

/// A Program that asks again on a refusal is answered by the run itself and comes to rest.
#[test]
fn not_now_does_not_loop() {
    let again = "bench 1
use host { Endpoint, Secret, Fetch, Fetched, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: \"https://a.example\", auth: .bearer(key: Secret(name: \"a_key\")))

record State { n: int = 0 }
pub builder App { x: int = 0 }
pub language App {
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, s: [Started max 1], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for x in s { asks.push(api.get(\"/a\", \"a\")) }
    for a in got {
      st.n += 1
      asks.push(api.get(\"/a\", \"a\"))
    }
  }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }
}
";
    let again = again.replace("use host { Endpoint,", "use host { get, Endpoint,");
    let mut p = held(&again);
    p.keyed(0, false);
    p.frames(3.0);
    assert!(p.run.waiting_answers() > 0, "the rest wait for something from outside");
    assert_eq!(p.keys.len(), 1);
    assert!(p.performed.is_empty());
}

#[test]
fn not_now_is_forgotten_when_a_run_is_started_afresh() {
    let mut p = held(&keyed(GET));
    p.keyed(0, false);
    let mut j = job(2, &keyed(GET));
    j.name = "other.bench".into();
    p.take(&j);
    p.frames(1.5);
    p.confirm(Ok(()));
    assert_eq!(p.keys.len(), 2, "{:?}", p.keys);
    assert_eq!(p.keys[1].1, "other.bench");
}

#[test]
fn a_question_is_answered_once_and_a_late_answer_performs_nothing() {
    let mut p = held(&keyed(GET));
    let tag = p.keys[0].0;
    // a new run ends the old one's question
    let edited = keyed(GET).replace("/// Board", "/// Panel");
    assert_eq!(p.take(&job(2, &edited)), Taken::Restarted);
    assert!(p.run.keyed_frame(tag, true).is_none());
    assert!(p.performed.is_empty());
    p.frames(1.5);
    p.confirm(Ok(()));
    let tag = p.keys[1].0;
    assert_ne!(tag, p.keys[0].0, "a tag is not used again");
    p.keyed(1, true);
    assert!(p.run.keyed_frame(tag, true).is_none() && p.run.keyed_frame(tag, false).is_none());
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn a_write_is_not_performed_before_its_values_are_stored() {
    let mut p = Page::asking();
    p.open(&keyed(POST));
    p.frames(1.5);
    p.keyed(0, true);
    assert!(!shows(&p) && p.performed.is_empty());
    p.confirm(Ok(()));
    assert!(shows(&p) && p.performed.is_empty());
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn an_artifact_neither_offers_nor_attempts_a_fetch() {
    fn artifact(denied: &[Capability]) -> SessionRun {
        SessionRun::new()
            .with_host(Place::Artifact, denied.to_vec())
            .with_performer()
    }
    let mut p = Page::new();
    p.make = artifact;
    p.run = artifact(&[]);
    p.open(&keyed(GET));
    let markup = p.run.pane_markup();
    assert!(markup.contains("host.net.call is not offered here"), "{markup}");
    p.approve();
    p.frames(2.0);
    assert!(p.performed.is_empty() && p.keys.is_empty());
    assert_eq!(p.said(), "|refused notOffered");
}

#[test]
fn a_denied_fetch_asks_for_no_key() {
    let mut p = Page::denying(&[Capability::NetCall]);
    p.open(&keyed(GET));
    p.approve();
    p.frames(2.0);
    assert!(p.performed.is_empty() && p.keys.is_empty());
    assert_eq!(p.said(), "|refused notOffered");
}

#[test]
fn a_session_with_no_performer_refuses() {
    fn bare(denied: &[Capability]) -> SessionRun {
        SessionRun::new().with_host(Place::Page, denied.to_vec())
    }
    let mut p = opened_in(bare, &[], &keyed(GET));
    p.frames(1.5);
    assert!(p.performed.is_empty() && p.keys.is_empty());
    assert_eq!(p.said(), "|refused notOffered");
}

/// Each fact the page may answer with, on a read and on a write.
#[test]
fn what_the_page_answers_is_the_outcome() {
    for (reply, read, write) in [
        (OK, "|done rate", "|done pay"),
        (
            r#"{"why": "unsent", "header": "Date"}"#,
            "|failed rate the browser would not send the header `Date` as it is written; nothing was sent",
            "|failed pay the browser would not send the header `Date` as it is written; nothing was sent",
        ),
        (r#"{"why": "noKey"}"#, "|refused declined", "|refused declined"),
        (r#"{"why": "tooLarge"}"#, "|refused tooLarge", "it may have been done"),
        (r#"{"why": "redirect"}"#, "|failed rate", "it was sent"),
        ("nonsense", "could not be read", "it may have been done"),
    ] {
        for (ask, want) in [(GET, read), (POST, write)] {
            let mut p = held(&app(ask));
            if shows(&p) {
                p.press(HeldAct::Send);
            }
            p.fetched(0, reply, b"");
            p.frames(1.5);
            assert!(p.said().contains(want), "{reply}: {}", p.said());
            assert!(
                p.run.fetched_frame(p.performed[0].0, OK, Vec::new()).is_none(),
                "one outcome for a request: {reply}"
            );
        }
    }
}

/// An answer that says nothing was sent is still the request's one outcome: a recovery adds none and sends nothing.
#[test]
fn a_write_answered_as_never_sent_has_that_outcome_alone_after_a_loss() {
    for reply in [r#"{"why": "noKey"}"#, r#"{"why": "unsent", "header": "Date"}"#] {
        let mut p = held(&app(POST));
        p.press(HeldAct::Send);
        p.fetched(0, reply, b"");
        p.frames(1.5);
        let said = p.said();
        p.lose(&app(POST));
        p.loaded(Some("{}"));
        p.frames(2.0);
        assert_eq!(p.said(), said, "{reply}");
        assert_eq!(p.performed.len(), 1);
        assert!(!shows(&p));
    }
}

#[test]
fn a_replay_performs_nothing_and_a_question_lost_with_its_worker_sent_nothing() {
    let mut p = held(&app(GET));
    p.lose(&app(GET));
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert_eq!(p.performed.len(), 1);
    assert_eq!(p.said(), "|failed rate interrupted");

    for (ask, want) in [(POST, "|refused declined"), (GET, "|failed rate interrupted")] {
        let mut p = held(&keyed(ask));
        p.lose(&keyed(ask));
        p.loaded(Some("{}"));
        p.frames(2.0);
        assert!(p.performed.is_empty());
        assert_eq!(p.keys.len(), 1, "a replay asks for no key");
        assert_eq!(p.said(), want);
    }
}

const WORKBENCH: &str = "bench 1
use workbench { Workbench }
use rates { Rates }

let one = Rates()

pub let w = Workbench()
  .part(one)
  .show(one.view.board)
";

const PART: &str = "bench 1
use host { Endpoint, Secret, Fetch, Fetched, Started, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: \"https://a.example\", auth: .bearer(key: Secret(name: \"a_key\")))

record State { said: String = \"\" }
export builder Rates { x: int = 0 }
pub language Rates {
  fn init(p: Rates) -> State { return State() }
  fn step(st: inout State, p: Rates, s: [Started max 1], asks: inout [Fetch max 2], got: [Fetched max 4]) {
    for x in s { asks.push(api.get(\"/rate\", \"rate\")) }
    for a in got {
      match a {
        .done(request, response) => st.said = \"|done\"
        .refused(request, why) => st.said = \"|refused\"
        .failed(request, why) => st.said = \"|failed\"
      }
    }
  }
  fn text(st: State, p: Rates) -> String { return st.said }
}

pub ui Rates {
  /// Board
  fn board(st: State, p: Rates, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

#[test]
fn a_workbench_s_part_fetches_as_a_program_does() {
    let mut p = Page::new();
    let job = RunJob {
        files: vec![RunFile {
            pkg: 0,
            path: "rates/rates.bench".into(),
            bytes: PART.into(),
        }],
        ..job(1, WORKBENCH)
    };
    let a = p.run.take(&job, None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.frames(0.5);
    assert_eq!(p.keys.len(), 1, "{:?}", p.run.take_effect_events());
    p.keyed(0, true);
    assert_eq!(p.performed.len(), 1);
    p.run.take_effect_events();
    p.fetched(0, OK, b"1.1");
    p.frames(0.5);
    let events = format!("{:?}", p.run.take_effect_events());
    assert!(
        events.contains("Answered") && events.contains("status: 200"),
        "{events}"
    );
}

/// A write the person said *Send* to, the page's answer to it, and then an edit that restarts the run, which pushes an
/// equal write and shows it.
fn sent_then_restarted(reply: &str, key: bool) -> (Page, String) {
    let text = if key { keyed(POST) } else { app(POST) };
    // opened through the editor core, so that its edits are the run's next jobs
    let mut p = Page::new();
    p.sends = false;
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p.frames(1.5);
    p.confirm(Ok(()));
    if key {
        p.keyed(0, true);
        p.confirm(Ok(()));
    }
    p.press(HeldAct::Send);
    p.fetched(0, reply, b"");
    p.frames(1.5);
    assert!(p.said().starts_with('|'), "one outcome: {}", p.said());
    let restarted = text.replace("/// Board", "/// Panel");
    restart(&mut p, &restarted, 10_000.0, key);
    (p, restarted)
}

fn restart(p: &mut Page, text: &str, now: f64, key: bool) {
    let asked = p.keys.len();
    assert_eq!(p.edit(text, now), Taken::Restarted);
    p.loaded(Some("{}"));
    p.frames(2.0);
    if key {
        p.keyed(asked, true);
    }
    p.confirm(Ok(()));
    assert!(shows(p), "{}", p.run.held_markup());
}

fn already_sent(p: &Page) -> bool {
    p.run.held_markup().contains("already sent")
}

/// `[host.outcome]`: what the page says never left it is not tallied as handed over, in the worker or the editor core.
#[test]
fn a_write_that_never_left_the_page_is_not_said_to_be_already_sent() {
    for (reply, key) in [
        (r#"{"why": "unsent", "url": true}"#, false),
        (r#"{"why": "noKey"}"#, true),
    ] {
        let (mut p, restarted) = sent_then_restarted(reply, key);
        assert!(!already_sent(&p), "{reply}: {}", p.run.held_markup());
        // by the editor core's tally too, which a fresh worker goes by
        p.press(HeldAct::Decline);
        p.trap();
        let again = restarted.replace("/// Panel", "/// Third");
        p.edit(&again, 40_000.0);
        p.loaded(Some("{}"));
        p.frames(2.0);
        if key {
            p.keyed(p.keys.len() - 1, true);
        }
        p.confirm(Ok(()));
        assert!(shows(&p), "{reply}: {}", p.said());
        assert!(!already_sent(&p), "{reply}: {}", p.run.held_markup());
    }
}

/// The editor core did not take it, so it counts nothing and the worker alone takes its own count back.
#[test]
fn a_write_the_editor_core_did_not_record_is_not_said_to_be_already_sent() {
    let (p, _) = sent_then_restarted(r#"{"why": "not_remembered"}"#, false);
    assert!(!already_sent(&p), "{}", p.run.held_markup());
}

#[test]
fn a_write_that_may_have_left_is_still_said_to_be_already_sent() {
    for reply in [OK, r#"{"why": "unread"}"#, r#"{"why": "redirect"}"#, "nonsense"] {
        let (p, _) = sent_then_restarted(reply, false);
        assert!(already_sent(&p), "{reply}: {}", p.run.held_markup());
    }
}

/// One of two equal writes that never left takes back its own count and not the other's.
#[test]
fn an_unsent_write_does_not_take_back_one_that_left() {
    let (mut p, restarted) = sent_then_restarted(OK, false);
    p.press(HeldAct::Send);
    p.fetched(1, r#"{"why": "unsent", "url": true}"#, b"");
    p.frames(1.5);
    restart(&mut p, &restarted.replace("/// Panel", "/// Third"), 20_000.0, false);
    assert!(already_sent(&p), "{}", p.run.held_markup());
}
