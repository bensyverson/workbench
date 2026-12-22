//! `Ask` in a run worker with no performer (bench/HOST.md `[host.model]`, `[host.ask]`; with one, `session_run_model.rs`):
//! a place that cannot ask refuses; an edit that names a model the run may not ask is held; a run lost with an ask unanswered recovers interrupted.

use wb_abi::schema::job_kind;
use wb_abi::{LogEntry, LogTail, Request, RunJob};
use wb_core::session_run::{SessionRun, Taken};
use wb_host::Place;

const HELP: &str = "bench 1
use host { Model, Tier, Ask, Answered, Started }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record State { said: String = \"\" }
pub builder Help { x: int = 0 }
pub language Help {
  fn init(p: Help) -> State { return State() }
  fn step(st: inout State, p: Help, s: [Started max 1], asks: inout [Ask max 2], got: [Answered max 4]) {
    for x in s {
      asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")]))
    }
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + \"|done\"
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
}
pub let help = Help()

pub ui Help {
  /// Board
  fn board(st: State, p: Help, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

fn program(n: u32) -> RunJob {
    RunJob {
        job: n,
        name: "help.bench".into(),
        text: HELP.into(),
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

/// A page that has run the text of job 1: a plain page asks first, on its card, which is accepted; an artifact offers
/// models and runs.
fn accepted(place: Place) -> SessionRun {
    let mut s = SessionRun::new().with_host(place, vec![]);
    s.take(&program(1), None);
    s.show_frame(0);
    if place == Place::Page {
        assert!(s.live().is_none(), "the card asks first");
        let node = s
            .pane_node(wb_core::chrome::run_pane::PaneAct::RunAnyway)
            .expect("the card");
        s.event_frame(&super::session_run_host::click(node)).expect("the pane");
    } else {
        assert!(s.live().is_some(), "an artifact offers models");
    }
    s
}

#[test]
fn a_place_with_no_performer_refuses_an_ask_as_not_offered() {
    for place in [Place::Page, Place::Artifact] {
        let mut s = accepted(place);
        let asked = frames(&mut s, 0, &mut Vec::new());
        assert!(asked.is_empty(), "{asked:?}");
        assert_eq!(said(&s), "|refused notOffered", "{place:?}");
    }
}

#[test]
fn an_edit_that_names_a_higher_tier_or_search_is_held_and_one_that_names_the_same_is_not() {
    for model in ["Model(tier: .best)", "Model(tier: .fast, search: true)"] {
        let mut s = accepted(Place::Artifact);
        frames(&mut s, 0, &mut Vec::new());
        let mut job = program(2);
        job.text = HELP.replace("Model(tier: .fast)", model);
        let a = s.take(&job, None);
        let said: Vec<&str> = a.report.diags.iter().map(|d| d.message.as_str()).collect();
        let want = if model.contains("search") {
            "the edit adds a destination this run may not call: host.model fast with search"
        } else {
            "the edit adds a destination this run may not call: host.model best"
        };
        assert!(said.iter().any(|m| m.contains(want)), "{model}: {said:?}");
    }
    let mut s = accepted(Place::Artifact);
    frames(&mut s, 0, &mut Vec::new());
    let mut job = program(2);
    job.text = HELP.replace("|done", "|answered");
    let a = s.take(&job, None);
    let said: Vec<&str> = a.report.diags.iter().map(|d| d.message.as_str()).collect();
    assert!(!said.iter().any(|m| m.contains("adds a destination")), "{said:?}");
}

#[test]
fn a_run_lost_with_an_ask_unanswered_recovers_interrupted_once_and_asks_nothing_again() {
    let mut log = Vec::new();
    let (lost, asked) = run(Place::Headless, program(1), &mut log);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(said(&lost), "");
    for n in 2..4 {
        let (s, asked) = recover(Place::Headless, program(n), &mut log);
        assert!(asked.is_empty(), "{asked:?}");
        assert_eq!(said(&s), "|failed interrupted");
    }
}
