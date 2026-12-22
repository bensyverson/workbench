//! A run that really calls out (bench/HOST.md `[host.outcome]`, `[host.effect-when]`, `[host.destination]`): the page's
//! performer takes each request only after the editor core has remembered it, a write waits for the store, an edited
//! endpoint waits for the person, and a lost run worker performs nothing twice. The performer here keeps a list of what
//! it was given; the editor core is the real one.

use crate::fetch_page::*;
use wb_abi::{LogEntry, LogTail, Request, RunJob};
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

// A write waits for the store (`[host.effect-when]`).

#[test]
fn a_write_waits_until_the_store_confirms_the_kept_values() {
    let mut p = Page::new();
    p.open(&app(POST));
    p.frames(1.5);
    assert!(p.performed.is_empty(), "performed before the store said so");
    assert_eq!(p.confirms.len(), 1, "{:?}", p.confirms);
    p.frames(2.0);
    assert!(p.performed.is_empty());
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["pay"]);
    p.answer(0, done());
    p.frames(2.0);
    assert_eq!(p.said(), "|done pay");
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn a_read_does_not_wait_for_the_store() {
    let mut p = Page::new();
    p.open(&app(BOTH));
    p.frames(1.5);
    assert_eq!(p.tags(), ["rate"]);
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["rate", "pay"]);
}

#[test]
fn a_write_of_a_program_that_keeps_nothing_goes_at_once() {
    let mut p = Page::new();
    p.take(&job(1, &unkept(POST)));
    p.frames(1.5);
    assert_eq!(p.tags(), ["pay"]);
    assert!(p.confirms.is_empty());
}

#[test]
fn a_write_still_waiting_when_the_worker_is_lost_is_performed_at_most_once() {
    // a second write, some ticks on: the recovered run performs what is new
    let text = app("st.n = st.n + 1
    if st.n == 1 || st.n == 4 {
      st.sent = st.sent + 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\"))
    }");
    let mut p = Page::new();
    p.open(&text);
    p.frames(1.5);
    assert!(p.performed.is_empty());
    p.lose(&text);
    p.frames(1.0);
    assert!(p.performed.is_empty(), "the store is not read yet");
    p.loaded(Some("{}"));
    p.frames(4.0);
    p.confirm(Ok(()));
    p.frames(2.0);
    // the one lost while it waited never left, and is told so; only the later one goes
    assert_eq!(count(&p.said(), "|refused declined"), 1, "{}", p.said());
    assert_eq!(p.tags(), ["4"], "{}", p.said());
}

#[test]
fn a_failed_save_answers_the_write_failed_with_the_reason() {
    let mut p = Page::new();
    p.open(&app(POST));
    p.frames(1.5);
    p.confirm(Err("quota_exceeded"));
    p.frames(2.0);
    assert!(p.performed.is_empty());
    assert_eq!(count(&p.said(), "|failed pay"), 1, "{}", p.said());
    assert!(p.said().contains("quota_exceeded"), "{}", p.said());
}

#[test]
fn a_store_that_cannot_be_read_answers_the_write_failed() {
    let mut p = Page::new();
    p.take(&job(1, &app(POST)));
    p.loaded(None);
    p.frames(3.0);
    assert!(p.performed.is_empty());
    assert!(p.said().contains("|failed pay"), "{}", p.said());
    assert!(p.said().contains("could not be read"), "{}", p.said());
}

#[test]
fn a_denied_store_answers_the_write_failed() {
    let mut p = Page::denying(&[Capability::Store]);
    p.take(&job(1, &app(BOTH)));
    p.approve();
    p.frames(3.0);
    assert_eq!(p.tags(), ["rate"], "the read is not the store's to stop");
    assert!(p.said().contains("|failed pay"), "{}", p.said());
    assert!(p.said().contains("denied"), "{}", p.said());
}

#[test]
fn values_past_the_cap_answer_the_write_failed() {
    let text = app(POST)
        .replace("  n: int = 0,", "  n: int = 0,\n  persist blob: [String max 8] = [],")
        .replace(
            "st.n = 1",
            "st.n = 1\n      var long = \"0123456789\"\n      for i in 0 ..< 14 {\n        long = long + long\n      }\n      st.blob.push(long)",
        );
    let mut p = Page::new();
    p.open(&text);
    p.frames(3.0);
    assert!(p.performed.is_empty());
    assert!(p.said().contains("|failed pay"), "{}", p.said());
}

#[test]
fn a_headless_session_with_a_store_waits_for_it_too() {
    let store = wb_base::parse("{}").expect("an object");
    let mut s = SessionRun::new().with_host(Place::Headless, vec![]).with_store(store);
    s.take(&job(1, &app(POST)), None);
    s.show_frame(0);
    let mut seqs = Vec::new();
    for ms in (0..=1500).step_by(100) {
        for r in s.display_frame(f64::from(ms)).requests {
            if let Request::KeptSave { seq, .. } = r {
                seqs.extend((seq != 0).then_some(seq));
            }
        }
    }
    assert!(s.take_fetches().is_empty(), "performed before the store said so");
    for seq in seqs {
        s.kept_saved(seq, Ok(()));
    }
    assert_eq!(s.take_fetches().len(), 1);
}

// An edited endpoint waits for the person (`[host.destination]`, `[host.refuse-up-front]`).

#[test]
fn an_edit_that_adds_an_origin_is_held_and_approving_it_changes_the_runs_list() {
    let first = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let second = first.replace("a.example", "b.example");
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(1.5);
    let taken = p.take(&job(2, &second));
    assert_eq!(taken, Taken::Kept, "held, the run goes on");
    let card = p.run.pane_markup();
    assert!(card.contains("https://b.example"), "the card names it: {card}");
    p.frames(3.0);
    assert!(
        p.origins().iter().all(|o| o == "https://a.example"),
        "{:?}",
        p.origins()
    );
    let before = p.performed.len();
    p.approve();
    p.frames(3.0);
    let new: Vec<String> = p.origins().split_off(before);
    assert!(!new.is_empty(), "{}", p.said());
    assert!(new.iter().all(|o| o == "https://b.example"), "{new:?}");
    // the approved list outlives the worker
    let before = p.performed.len();
    p.lose(&second);
    p.frames(5.0);
    let new: Vec<String> = p.origins().split_off(before);
    assert!(!new.is_empty(), "{}", p.said());
    assert!(new.iter().all(|o| o == "https://b.example"), "{new:?}");
}

#[test]
fn an_edit_not_approved_never_reaches_its_origin_through_loss_and_recovery() {
    let first = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let second = first.replace("a.example", "b.example");
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(1.5);
    p.take(&job(2, &second));
    p.frames(2.0);
    let before = p.performed.len();
    p.lose(&second);
    p.frames(5.0);
    // a fresh worker that is only given the text, with the list the editor core's log holds
    assert!(p.performed.len() > before, "the run goes on: {}", p.said());
    assert!(
        p.origins().iter().all(|o| o == "https://a.example"),
        "{:?}",
        p.origins()
    );
}

#[test]
fn a_log_with_no_endpoint_list_recovers_to_none() {
    let text = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let mut p = Page::new();
    // the start entry as it was written before it carried the list
    p.core.log_tail(LogTail {
        cut_to: 0,
        entries: vec![LogEntry {
            stamp: 0,
            kind: wb_core::session_run::log_kind::START,
            name: "app.bench".into(),
            value: wb_base::canonical(&wb_base::Value::string(text.clone())),
        }],
    });
    p.lose(&text);
    p.frames(3.0);
    assert!(p.performed.is_empty(), "{:?}", p.origins());
    assert!(p.said().contains("after the run opened"), "{}", p.said());
}

#[test]
fn an_unedited_run_recovers_and_goes_on() {
    let text = unkept("asks.push(api.get(\"/a\", \"a\"))");
    let mut p = Page::new();
    p.take(&job(1, &text));
    p.frames(1.5);
    p.answer(0, done());
    p.frames(0.5);
    let before = p.performed.len();
    p.lose(&text);
    p.frames(3.0);
    assert!(p.performed.len() > before);
    assert!(p.origins().iter().all(|o| o == "https://a.example"));
}

#[test]
fn the_refusal_says_what_to_do_in_each_place() {
    let why =
        wb_host::request_problem(&wb_base::Value::object([] as [(&str, wb_base::Value); 0]), &[], 0).expect("refused");
    assert!(why.contains("after the run opened"), "{why}");
    assert!(why.contains("Run anyway") && why.contains("headless"), "{why}");
}

// Nothing is performed twice (`[host.outcome]`).

#[test]
fn a_ticks_write_past_the_last_logged_input_is_not_performed_again() {
    let text = unkept(EVERY);
    let mut p = Page::new();
    p.take(&job(1, &text));
    p.frames(2.5);
    let lost = p.tags();
    assert_eq!(lost, ["1", "2"], "none answered: nothing is logged past the start");
    p.lose(&text);
    p.frames(4.0);
    once_each(&p);
    assert!(p.tags().len() > lost.len(), "the run goes on: {:?}", p.tags());
    for tag in &lost {
        assert_eq!(
            count(&p.said(), &format!("|failed {tag} interrupted")),
            1,
            "{}",
            p.said()
        );
    }
    // a second loss performs none again and answers none again
    p.lose(&text);
    p.frames(4.0);
    once_each(&p);
    for tag in &lost {
        assert_eq!(
            count(&p.said(), &format!("|failed {tag} interrupted")),
            1,
            "{}",
            p.said()
        );
    }
}

#[test]
fn a_started_write_whose_log_never_arrived_is_not_performed_again() {
    let mut p = Page::new();
    p.log_arrives = false;
    p.take(&job(1, STARTED));
    p.frames(0.5);
    assert_eq!(p.tags(), ["start"]);
    p.log_arrives = true;
    p.lose(STARTED);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"]);
    assert_eq!(p.said(), "|failed interrupted");
    p.lose(STARTED);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"]);
    assert_eq!(p.said(), "|failed interrupted");
}

#[test]
fn a_request_the_recovered_run_does_not_make_again_is_still_answered() {
    let mut p = Page::new();
    p.take(&job(1, &unkept(EVERY)));
    p.frames(1.5);
    assert_eq!(p.tags(), ["1"]);
    // the log's text is the run's: a recovery replays it, so make the kept state differ from what pushed
    let mut entry = None;
    let f = p.core.run_lost(0.0).expect("a recovery");
    for r in &f.requests {
        if let Request::Run { bytes, .. } = r {
            let job = RunJob::decode(bytes).expect("a job");
            entry = job.log.entries.first().cloned();
        }
    }
    let mut start = entry.expect("a start entry");
    start.value = start.value.replace("st.n = st.n + 1", "st.n = st.n + 7");
    p.core.log_tail(LogTail {
        cut_to: 0,
        entries: vec![start],
    });
    p.lose(&unkept(EVERY));
    p.frames(3.0);
    assert_eq!(count(&p.said(), "|failed 1 interrupted"), 1, "{}", p.said());
    once_each(&p);
}

#[test]
fn a_new_run_is_not_held_to_what_the_one_before_it_handed_over() {
    let text = unkept(EVERY);
    let mut p = Page::new();
    p.take(&job(1, &text));
    p.frames(3.5);
    // another file, then this one again: a new run of its own
    let mut other = job(2, &text);
    other.name = "other.bench".into();
    p.take(&other);
    p.frames(1.5);
    let before = p.performed.len();
    p.lose(&text);
    p.frames(2.0);
    assert!(p.performed.len() > before, "{}", p.said());
    assert!(!p.said().contains("|failed 3 interrupted"), "{}", p.said());
}

#[test]
fn a_run_resumed_from_an_earlier_moment_performs_that_branch_again_after_a_loss() {
    let text = unkept(EVERY);
    let mut p = Page::new();
    p.take(&job(1, &text));
    p.frames(9.0);
    let before_branch = p.performed.len();
    let f = p.run.book_url_frame("wb:seek?t=1.5");
    p.carry(&f);
    p.drain();
    // an edit from the earlier moment is a branch: what came after it is gone, and its instants run again
    let mut edit = job(2, &text.replace("/pay", "/again"));
    // the editor core has heard of the one move of the timeline
    edit.moves = 1;
    let taken = p.take(&edit);
    assert_eq!(taken, Taken::InPlace);
    let f = p.run.book_url_frame("wb:resume");
    p.carry(&f);
    p.drain();
    let before = p.performed.len();
    p.frames(1.5);
    assert!(p.performed.len() > before, "the branch performs its own requests");
    let edited = text.replace("/pay", "/again");
    let last: u32 = p.tags().last().and_then(|t| t.parse().ok()).expect("a tag");
    let left = p.tags()[..before_branch]
        .iter()
        .filter_map(|t| t.parse::<u32>().ok())
        .max();
    assert!(
        left > Some(last + 1),
        "the branch is behind what it left: {:?}",
        p.tags()
    );
    let before = p.performed.len();
    p.lose(&edited);
    p.frames(4.0);
    // nothing of the branch left behind holds the new one back
    assert_eq!(
        p.tags().get(before),
        Some(&(last + 1).to_string()),
        "{:?} {}",
        p.tags(),
        p.said()
    );
}

// An endpoint made while the Program plays (`[host.destination]`).

#[test]
fn an_endpoint_made_at_run_time_shows_neither_its_origin_nor_its_secret() {
    let text = "bench 1
use host { Endpoint, Fetch, Fetched, Secret, get }
use view { Node, View, el, text }

fn mk(n: int) -> Endpoint {
  return Endpoint(origin: \"https://h{n}.hidden.example\", auth: .bearer(key: Secret(name: \"sk-hidden-{n}\")))
}
builder Maker { make: (int) -> Endpoint }
let maker: Maker = Maker().make(mk)

record State { n: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, asks: inout [Fetch max 4], got: [Fetched max 4]) {
    st.n = st.n + 1
    asks.push(maker.make(st.n).get(\"/a\", \"a\"))
    for a in got {
      match a {
        .done(request, response) => {}
        .refused(request, why) => {}
        .failed(request, why) => st.said = why + \" \" + request.to.origin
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
    let mut p = Page::new();
    p.take(&job(1, text));
    p.frames(3.5);
    assert!(p.performed.is_empty());
    assert!(p.said().contains("after the run opened"), "{}", p.said());
    assert!(!p.said().contains("hidden"), "{}", p.said());
    let shown = format!("{:?}", p.run.take_effect_events());
    assert!(shown.contains("Fetch"), "{shown}");
    assert!(!shown.contains("hidden"), "{shown}");
    let record = format!("{:?}", p.run.live().expect("a run").log_from(0));
    assert!(!record.contains("hidden"), "{record}");
}

const ANSWERED: &str = r#"{"status": 200, "headers": []}"#;

/// The answer the page's performer gives goes in under the fetch's tag.
#[test]
fn a_performers_response_is_the_requests_outcome_without_its_credentials() {
    let mut p = opened(STARTED);
    let tag = p.performed[0].0;
    assert!(
        p.run.fetched_frame(tag + 1, ANSWERED, Vec::new()).is_none(),
        "no such fetch"
    );
    let reply = r#"{"status": 201, "headers": [["Content-Type","text/plain"],["Set-Cookie","k=1"]]}"#;
    let f = p.run.fetched_frame(tag, reply, b"ok".to_vec()).expect("the fetch");
    p.carry(&f);
    p.drain();
    assert!(p.said().contains("|done"), "{}", p.said());
    let log = format!("{:?}", p.run.live().expect("a run").record());
    assert!(log.contains("content-type") && !log.contains("k=1"), "{log}");
    assert!(
        p.run.fetched_frame(tag, ANSWERED, Vec::new()).is_none(),
        "answered already"
    );
}

#[test]
fn a_performers_reason_is_the_requests_failure() {
    let mut p = opened(STARTED);
    let tag = p.performed[0].0;
    let f = p
        .run
        .fetched_frame(tag, r#"{"why": "unread"}"#, Vec::new())
        .expect("the fetch");
    p.carry(&f);
    p.drain();
    assert!(
        p.said().contains("|failed the server could not be reached"),
        "{}",
        p.said()
    );
}
