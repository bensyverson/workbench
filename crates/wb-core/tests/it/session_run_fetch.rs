//! `Fetch` in the page's run worker (bench/HOST.md `[host.outcome]`, `[host.fetch]`): the page calls out nowhere, so it
//! refuses, and a run lost with a fetch unanswered recovers with one interrupted outcome and performs nothing.

use wb_abi::schema::job_kind;
use wb_abi::{LogEntry, LogTail, Request, RunJob};
use wb_core::session_run::{SessionRun, Taken};
use wb_host::Place;

const WATCH: &str = "bench 1
use host { Endpoint, Fetch, Fetched, Started, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: \"https://status.example\")

record State { said: String = \"\" }
pub builder Watch { x: int = 0 }
pub language Watch {
  fn init(p: Watch) -> State { return State() }
  fn step(st: inout State, p: Watch, s: [Started max 1], asks: inout [Fetch max 2], got: [Fetched max 4]) {
    for x in s {
      asks.push(api.get(\"/a\", \"a\"))
    }
    for a in got {
      match a {
        .done(request, response) => st.said = st.said + \"|done\"
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
}
pub let watch = Watch()

pub ui Watch {
  /// Board
  fn board(st: State, p: Watch, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

fn program(n: u32) -> RunJob {
    RunJob {
        job: n,
        name: "watch.bench".into(),
        text: WATCH.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

/// The editor core's copy of the log, from the tails the frames carried.
fn kept_log(requests: &[Request], log: &mut Vec<LogEntry>) {
    for r in requests {
        if let Request::Log { bytes } = r {
            let tail = LogTail::decode(bytes).expect("a tail");
            log.truncate(tail.cut_to as usize);
            log.extend(tail.entries);
        }
    }
}

/// Frames for a second from `from`, with the work each left: the fetches they asked a host to answer.
fn frames(s: &mut SessionRun, from: u32, log: &mut Vec<LogEntry>) -> Vec<u32> {
    let mut fetches = s.take_fetches();
    for ms in (from..=from + 1000).step_by(100) {
        kept_log(&s.display_frame(f64::from(ms)).requests, log);
        fetches.extend(s.take_fetches());
        while s.has_more() {
            kept_log(&s.continue_frame().requests, log);
            fetches.extend(s.take_fetches());
        }
    }
    fetches
}

/// Takes `job` in a fresh worker, shows it and runs it, keeping the log.
fn run(place: Place, job: RunJob, log: &mut Vec<LogEntry>) -> (SessionRun, Vec<u32>) {
    let want = if job.kind == job_kind::RECOVER {
        Taken::Recovered
    } else {
        Taken::Opened
    };
    let mut s = SessionRun::new().with_host(place, vec![]);
    let a = s.take(&job, None);
    assert_eq!(a.taken, want, "{:?}", a.report.diags);
    kept_log(&s.requests(), log);
    kept_log(&s.show_frame(0).requests, log);
    let fetches = frames(&mut s, 0, log);
    (s, fetches)
}

/// A fresh worker replaying `log`; `log` is then what the editor core would keep.
fn recover(place: Place, job: RunJob, log: &mut Vec<LogEntry>) -> (SessionRun, Vec<u32>) {
    let recovery = RunJob {
        kind: job_kind::RECOVER,
        log: LogTail {
            cut_to: 0,
            entries: log.clone(),
        },
        ..job
    };
    run(place, recovery, log)
}

fn said(s: &SessionRun) -> String {
    let state = s.live().expect("a run").state_json();
    state.get("said").and_then(|v| v.as_str()).expect("said").to_owned()
}

#[test]
fn the_page_asks_first_then_refuses_a_fetch_as_not_offered() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&program(1), None);
    assert!(s.live().is_none(), "the card asks first");
    s.show_frame(0);
    let node = s
        .pane_node(wb_core::chrome::run_pane::PaneAct::RunAnyway)
        .expect("the card");
    s.event_frame(&super::session_run_host::click(node)).expect("the pane");
    let fetches = frames(&mut s, 0, &mut Vec::new());
    assert!(fetches.is_empty(), "{fetches:?}");
    assert_eq!(said(&s), "|refused notOffered");
}

#[test]
fn a_run_lost_with_a_fetch_unanswered_recovers_interrupted_once_and_performs_nothing() {
    for place in [Place::Headless, Place::Page] {
        // a host that is asked and never answers
        let mut log = Vec::new();
        let (lost, asked) = run(Place::Headless, program(1), &mut log);
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(said(&lost), "");

        let (s, asked) = recover(place, program(2), &mut log);
        assert!(asked.is_empty(), "{place:?}: {asked:?}");
        assert_eq!(said(&s), "|failed interrupted", "{place:?}");

        // the outcome is in the log now, so a second loss adds none
        let (s, asked) = recover(place, program(3), &mut log);
        assert!(asked.is_empty(), "{place:?}: {asked:?}");
        assert_eq!(said(&s), "|failed interrupted", "{place:?}");
    }
}

#[test]
fn a_recovery_with_an_empty_log_starts_once() {
    let mut log = Vec::new();
    let (mut s, asked) = recover(Place::Headless, program(1), &mut log);
    assert_eq!(asked.len(), 1, "{asked:?}");
    let again = frames(&mut s, 2000, &mut log);
    assert!(again.is_empty(), "{again:?}");
    // and the log it kept replays to no second one
    let (_, asked) = recover(Place::Headless, program(2), &mut log);
    assert!(asked.is_empty(), "{asked:?}");
}

#[test]
fn a_recovery_with_an_empty_log_in_a_page_starts_on_the_kept_values() {
    let mut job = program(1);
    job.text = WATCH
        .replace(
            "record State { said: String = \"\" }",
            "record State { said: String = \"\", persist seen: int = 0 }",
        )
        .replace("asks.push(api.get(\"/a\", \"a\"))", "st.said = \"seen {st.seen}\"");
    let recovery = RunJob {
        kind: job_kind::RECOVER,
        ..job
    };
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&recovery, None);
    s.show_frame(0);
    frames(&mut s, 0, &mut Vec::new());
    assert_eq!(said(&s), "", "Started waits for the store");
    s.kept_loaded(Some(br#"{"watch.bench": {"seen": 7}, "watch": {"seen": 7}}"#));
    frames(&mut s, 2000, &mut Vec::new());
    assert_eq!(said(&s), "seen 7");
}

/// `WATCH` with no `Started` input.
fn without_started() -> String {
    WATCH
        .replace("s: [Started max 1], ", "")
        .replace("for x in s {\n      asks.push(api.get(\"/a\", \"a\"))\n    }\n", "")
}

#[test]
fn an_edit_that_adds_started_before_any_instant_starts_once() {
    let mut first = program(1);
    first.text = without_started();
    let mut log = Vec::new();
    let (mut s, _) = run(Place::Headless, first, &mut log);
    s.take(&program(2), None);
    // the endpoint is in the text the run opened with, so the request is performed
    let asked = frames(&mut s, 2000, &mut log);
    assert_eq!(asked.len(), 1, "Started never arrived: {asked:?}");
    s.take(&program(3), None);
    let again = frames(&mut s, 4000, &mut log);
    assert!(again.is_empty(), "{again:?}");
    // the log holds it after the edit, and replays it once
    let (s, asked) = recover(Place::Headless, program(4), &mut log);
    assert!(asked.is_empty(), "{asked:?}");
    assert_eq!(said(&s), "|failed interrupted");
}

/// A Program that asks its endpoint at every second.
const POLL: &str = "bench 1
use host { Endpoint, Fetch, Fetched, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: \"https://a.example\")

record State { said: String = \"\" }
pub builder Poll { x: int = 0 }
pub language Poll {
  fn clock(p: Poll) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Poll) -> State { return State() }
  fn step(st: inout State, p: Poll, asks: inout [Fetch max 2], got: [Fetched max 4]) {
    asks.push(api.get(\"/a\", \"a\"))
    for a in got {
      match a {
        .done(request, response) => {}
        .refused(request, why) => {}
        .failed(request, why) => st.said = why
      }
    }
  }
}
pub let poll = Poll()

pub ui Poll {
  /// Board
  fn board(st: State, p: Poll, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

/// `POLL` with a second view Program, its origin `host`; `two` opens the second.
fn poll(n: u32, host: &str, two: bool) -> RunJob {
    let text = POLL
        .replace("a.example", host)
        .replace("pub let poll = Poll()", "pub let poll = Poll()\npub let other = Poll()");
    RunJob {
        job: n,
        name: "poll.bench".into(),
        text,
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        program: two.then(|| "other".into()),
        ..RunJob::default()
    }
}

/// The origins of the fetches the run asks a host to answer, over a second from `from`.
fn origins(s: &mut SessionRun, from: u32, log: &mut Vec<LogEntry>) -> Vec<String> {
    let tags = frames(s, from, log);
    tags.iter()
        .filter_map(|t| s.effect_of(*t))
        .map(|a| {
            a.request
                .get("to")
                .and_then(|t| t.get("origin"))
                .and_then(|o| o.as_str())
                .unwrap_or("")
                .to_owned()
        })
        .collect()
}

#[track_caller]
fn only_the_first(s: &mut SessionRun, from: u32, log: &mut Vec<LogEntry>) {
    let asked = origins(s, from, log);
    assert!(asked.iter().all(|o| o == "https://a.example"), "{asked:?}");
}

#[track_caller]
fn refuses_the_new(s: &mut SessionRun, from: u32, log: &mut Vec<LogEntry>) {
    let mut asked = origins(s, from, log);
    // the outcome is read at the next tick
    asked.extend(origins(s, from + 1100, log));
    assert!(asked.is_empty(), "{asked:?}");
    assert!(said(s).contains("after the run opened"), "{}", said(s));
}

#[test]
fn an_edit_taken_in_place_adds_no_origin_and_the_first_still_answers() {
    let mut log = Vec::new();
    let (mut s, _) = run(Place::Headless, poll(1, "a.example", false), &mut log);
    let a = s.take(&poll(2, "b.example", false), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    refuses_the_new(&mut s, 2000, &mut log);
    // a recovery replays onto the text the run opened on, and takes the edit again
    let (mut s, _) = recover(Place::Headless, poll(3, "b.example", false), &mut log);
    frames(&mut s, 5000, &mut log);
    only_the_first(&mut s, 7000, &mut log);
    let mut back = poll(4, "a.example", false);
    back.base_step = 3;
    let a = s.take(&back, None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    frames(&mut s, 8000, &mut log);
    let asked = origins(&mut s, 9100, &mut log);
    assert!(!asked.is_empty());
    only_the_first(&mut s, 11000, &mut log);
}

#[test]
fn an_edit_that_starts_a_new_run_adds_no_origin() {
    let mut log = Vec::new();
    let (mut s, _) = run(Place::Headless, poll(1, "a.example", false), &mut log);
    let a = s.take(&poll(2, "b.example", true), None);
    assert_eq!(a.taken, Taken::Restarted, "{:?}", a.report.diags);
    refuses_the_new(&mut s, 2000, &mut log);
    // the same worker's recovery of the new run holds to it too
    let lost = RunJob {
        kind: job_kind::RECOVER,
        log: LogTail {
            cut_to: 0,
            entries: log.clone(),
        },
        ..poll(3, "b.example", true)
    };
    s.take(&lost, None);
    s.show_frame(0);
    frames(&mut s, 5000, &mut log);
    only_the_first(&mut s, 7000, &mut log);
}

#[test]
fn a_run_resumed_from_an_earlier_moment_adds_no_origin() {
    let mut log = Vec::new();
    let (mut s, _) = run(Place::Headless, poll(1, "a.example", false), &mut log);
    frames(&mut s, 2000, &mut log);
    s.take(&poll(2, "b.example", false), None);
    frames(&mut s, 4000, &mut log);
    s.seek(2.5);
    while s.has_more() {
        s.continue_frame();
    }
    s.resume();
    only_the_first(&mut s, 6000, &mut log);
    only_the_first(&mut s, 8000, &mut log);
}

#[test]
#[ignore = "red probe for UK2Wfo: a fresh worker's recovery of a restarted run locks to the edited text's endpoints"]
fn red_probe_a_recovery_of_a_restarted_run_widens_the_endpoints() {
    let mut log = Vec::new();
    let (mut s, _) = run(Place::Headless, poll(1, "a.example", false), &mut log);
    // an edit that starts a new run: the same worker holds it to a.example
    let a = s.take(&poll(2, "b.example", true), None);
    assert_eq!(a.taken, Taken::Restarted, "{:?}", a.report.diags);
    kept_log(&s.requests(), &mut log);
    kept_log(&s.show_frame(0).requests, &mut log);
    refuses_the_new(&mut s, 2000, &mut log);
    // the worker is lost: the kept log starts on the edited text, and the new worker holds no list
    let (mut s, _) = recover(Place::Headless, poll(3, "b.example", true), &mut log);
    let mut asked = origins(&mut s, 7000, &mut log);
    asked.extend(origins(&mut s, 9000, &mut log));
    assert!(asked.iter().all(|o| o == "https://a.example"), "{asked:?}");
}
