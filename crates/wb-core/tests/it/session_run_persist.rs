//! `persist` in the page's run worker (bench/HOST.md `[host.persist]`): a run waits for what the page keeps, restores it
//! before its first instant, and asks the page to keep what changed at the live end, never from a scrub, a replay or a
//! place that was denied the store.

use wb_abi::schema::job_kind;
use wb_abi::{Request, RunJob};
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};
use wb_run::Seconds;

const TICKER: &str = "bench 1
use view { Node, View, el, text }

record State { persist n: int = 0, seen: int = 0 }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day) { st.n += p.step\n    st.seen += 1 }
}
pub let day = Day()

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

const PLAIN: &str = "bench 1
use view { Node, View, el, text }

record State { n: int = 0 }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day) { st.n += p.step }
}
pub let day = Day()

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

fn job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "day.bench".into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

fn n_of(s: &SessionRun) -> i64 {
    let state = s.live().expect("a run").state_json();
    state.get("n").and_then(|v| v.as_f64()).expect("n") as i64
}

fn loads(requests: &[Request]) -> usize {
    requests.iter().filter(|r| matches!(r, Request::KeptLoad)).count()
}

fn saves(requests: &[Request]) -> Vec<(String, String)> {
    requests
        .iter()
        .filter_map(|r| match r {
            Request::KeptSave { program, bytes } => {
                Some((program.clone(), String::from_utf8_lossy(bytes).into_owned()))
            }
            _ => None,
        })
        .collect()
}

fn refusals(requests: &[Request]) -> Vec<String> {
    requests
        .iter()
        .filter_map(|r| match r {
            Request::KeptRefused { message } => Some(message.clone()),
            _ => None,
        })
        .collect()
}

/// Display frames every `step` ms from `from` to `to`: every request they carried.
fn frames(s: &mut SessionRun, from: u32, to: u32, step: u32) -> Vec<Request> {
    (from..=to)
        .step_by(step as usize)
        .flat_map(|ms| s.display_frame(f64::from(ms)).requests)
        .collect()
}

/// A page session that has opened the ticker and been told what the page keeps.
fn opened(stored: &str) -> SessionRun {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, TICKER), None);
    assert_eq!(loads(&s.show_frame(0).requests), 1);
    s.kept_loaded(Some(stored.as_bytes()));
    s.requests();
    s.show_frame(0);
    s
}

/// The editor core's copy of the log, from the tails the frames carried.
fn kept_log(requests: &[Request], log: &mut Vec<wb_abi::LogEntry>) {
    for r in requests {
        if let Request::Log { bytes } = r {
            let tail = wb_abi::LogTail::decode(bytes).expect("a tail");
            log.truncate(tail.cut_to as usize);
            log.extend(tail.entries);
        }
    }
}

#[test]
fn a_run_that_keeps_values_waits_for_the_pages_store() {
    let mut s = SessionRun::new().with_host(Place::Artifact, vec![]);
    let a = s.take(&job(1, TICKER), None);
    assert_eq!(a.taken, Taken::NoRun);
    assert!(
        s.live().is_none(),
        "no run starts on init's values while the store is read"
    );
    let asked = s.show_frame(0).requests;
    assert_eq!(loads(&asked), 1, "{asked:?}");
    assert_eq!(loads(&s.requests()), 0, "asked once");
    s.kept_loaded(Some(br#"{"day": {"n": 41, "other": 1}}"#));
    assert!(s.live().is_some(), "the held job is taken");
    assert_eq!(n_of(&s), 41);
    // its report goes to the editor core as the answer to a job that waited does
    assert!(s.requests().iter().any(|r| matches!(r, Request::Report { .. })));
    // the view the page draws is of the restored state, not of what `init` gave
    let drawn = format!("{:?}", s.show_frame(0).patches);
    assert!(drawn.contains("n 41"), "{drawn}");
}

#[test]
fn a_program_that_keeps_nothing_and_a_denied_store_ask_for_nothing() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    assert_eq!(s.take(&job(1, PLAIN), None).taken, Taken::Opened);
    assert_eq!(loads(&s.show_frame(0).requests), 0);

    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Store]);
    s.take(&job(1, TICKER), None);
    // denied is a missing input: the card asks first, and running anyway keeps nothing
    assert!(s.live().is_none());
    s.show_frame(0);
    let node = s
        .pane_node(wb_core::chrome::run_pane::PaneAct::RunAnyway)
        .expect("the card");
    let f = s.event_frame(&super::session_run_host::click(node)).expect("the pane");
    assert_eq!(loads(&f.requests), 0);
    assert!(s.live().is_some());
    let r = frames(&mut s, 0, 2000, 100);
    assert!(saves(&r).is_empty(), "{r:?}");
}

#[test]
fn the_live_end_asks_the_page_to_keep_what_changed_coalesced() {
    let mut s = opened(r#"{"day": {"n": 5, "other": 1}}"#);
    let r = frames(&mut s, 0, 2000, 20);
    let kept = saves(&r);
    assert!(!kept.is_empty(), "a changing value is kept without the run stopping");
    assert!(kept.len() <= 5, "not every step: {} saves in two seconds", kept.len());
    let (program, last) = kept.last().cloned().unwrap();
    assert_eq!(program, "day");
    // what the store held beside the Program's fields stays
    assert!(last.contains("\"other\":1"), "{last}");
    assert!(last.contains("\"n\":"), "{last}");
    assert!(!last.contains("seen"), "only the persist fields: {last}");
}

#[test]
fn pausing_keeps_the_last_value_at_once_and_a_scrub_keeps_nothing() {
    let mut s = opened(r#"{}"#);
    frames(&mut s, 0, 1000, 100);
    s.pause();
    let paused = s.requests();
    let n = n_of(&s);
    if let Some((_, text)) = saves(&paused).last() {
        assert!(text.contains(&format!("\"n\":{n}")), "{text} against {n}");
    }
    // everything the store has is now the paused value
    s.seek(0.3);
    assert!(saves(&s.requests()).is_empty(), "a scrub writes nothing");
    assert!(n_of(&s) < n);
    s.seek(0.5);
    assert!(saves(&s.requests()).is_empty());
}

#[test]
fn a_new_run_restores_the_values_kept_since() {
    let mut s = opened(r#"{"day": {"n": 100}}"#);
    frames(&mut s, 0, 1000, 100);
    s.pause();
    s.requests();
    let n = n_of(&s);
    assert!(n > 100);
    // another file name is another run
    let mut again = job(2, TICKER);
    again.name = "other.bench".into();
    s.take(&again, None);
    assert_eq!(n_of(&s), n, "restored from what was kept, without asking again");
    assert_eq!(loads(&s.requests()), 0);
}

#[test]
fn a_store_the_page_cannot_read_is_said_once_and_never_written() {
    let mut s = SessionRun::new().with_host(Place::Artifact, vec![]);
    s.take(&job(1, TICKER), None);
    s.show_frame(0);
    s.kept_loaded(None);
    assert!(s.live().is_some(), "the run goes on, keeping nothing");
    let mut r = s.requests();
    r.extend(s.show_frame(0).requests);
    r.extend(frames(&mut s, 0, 3000, 100));
    assert_eq!(refusals(&r).len(), 1, "{r:?}");
    assert!(saves(&r).is_empty(), "nothing is written over what could not be read");
}

#[test]
fn a_store_that_is_no_object_of_objects_is_treated_as_unreadable() {
    for bad in [&b"[1,2]"[..], b"not json", br#"{"day": 3}"#] {
        let mut s = SessionRun::new().with_host(Place::Page, vec![]);
        s.take(&job(1, TICKER), None);
        s.show_frame(0);
        s.kept_loaded(Some(bad));
        let mut r = s.requests();
        r.extend(frames(&mut s, 0, 2000, 100));
        assert!(saves(&r).is_empty(), "{bad:?}: {r:?}");
        assert_eq!(refusals(&r).len(), 1);
    }
}

#[test]
fn a_headless_session_takes_its_store_flat_and_keeps_into_it() {
    let mut s = SessionRun::new().with_store(wb_base::parse(r#"{"n": 7, "left": true}"#).unwrap());
    assert_eq!(s.take(&job(1, TICKER), None).taken, Taken::Opened);
    assert_eq!(loads(&s.show_frame(0).requests), 0);
    assert_eq!(n_of(&s), 7);
    let r = frames(&mut s, 0, 1000, 100);
    let (_, last) = saves(&r).last().cloned().expect("kept");
    assert!(last.contains("\"left\":true"), "{last}");
    // a headless run given no store keeps nothing
    let mut s = SessionRun::new();
    s.take(&job(1, TICKER), None);
    s.show_frame(0);
    assert!(saves(&frames(&mut s, 0, 1000, 100)).is_empty());
}

#[test]
fn the_runs_log_holds_the_restored_values() {
    let mut s = opened(r#"{"day": {"n": 9}}"#);
    frames(&mut s, 0, 500, 100);
    let record = s.live().unwrap().record();
    let first = &record.log.inputs[0];
    assert_eq!(first.name, wb_run::STORE_INPUT);
    assert_eq!(first.t, Seconds::ZERO);
}

#[test]
fn a_recovery_replays_the_restored_values_and_writes_nothing() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, TICKER), None);
    let mut log = Vec::new();
    kept_log(&s.show_frame(0).requests, &mut log);
    s.kept_loaded(Some(br#"{"day": {"n": 50}}"#));
    kept_log(&s.requests(), &mut log);
    kept_log(&s.show_frame(0).requests, &mut log);
    kept_log(&frames(&mut s, 0, 3000, 100), &mut log);
    s.pause();
    kept_log(&s.requests(), &mut log);
    let n = n_of(&s);
    assert!(n > 50);

    // a fresh worker, which the page tells what it keeps before the recovery
    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    fresh.kept_loaded(Some(format!("{{\"day\": {{\"n\": {n}}}}}").as_bytes()));
    let mut recovery = job(2, TICKER);
    recovery.kind = job_kind::RECOVER;
    recovery.log = wb_abi::LogTail {
        cut_to: 0,
        entries: log,
    };
    assert_eq!(fresh.take(&recovery, None).taken, Taken::Recovered);
    let mut r = fresh.requests();
    r.extend(fresh.show_frame(0).requests);
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    r.extend(fresh.requests());
    assert!(saves(&r).is_empty(), "a replay writes no store: {r:?}");
    assert_eq!(n_of(&fresh), n);
}

#[test]
fn a_recovered_run_asks_for_the_store_again_and_goes_on_keeping() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, TICKER), None);
    let mut log = Vec::new();
    kept_log(&s.show_frame(0).requests, &mut log);
    s.kept_loaded(Some(br#"{"day": {"n": 50}}"#));
    kept_log(&s.requests(), &mut log);
    kept_log(&frames(&mut s, 0, 1000, 100), &mut log);

    // the page's new worker has read nothing yet
    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    let mut recovery = job(2, TICKER);
    recovery.kind = job_kind::RECOVER;
    recovery.log = wb_abi::LogTail {
        cut_to: 0,
        entries: log,
    };
    fresh.take(&recovery, None);
    let mut r = fresh.requests();
    r.extend(fresh.show_frame(0).requests);
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    r.extend(fresh.requests());
    assert_eq!(loads(&r), 1, "{r:?}");
    assert!(saves(&r).is_empty(), "{r:?}");
    fresh.kept_loaded(Some(br#"{"day": {"n": 50}}"#));
    let mut r = fresh.requests();
    r.extend(frames(&mut fresh, 5000, 7000, 100));
    assert!(!saves(&r).is_empty(), "{r:?}");
}

const PAIR_PKG: &str = "bench 1
use view { Node, View, el, text }

record State { persist n: int = 0 }
export builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day) { st.n += p.step }
}

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

const PAIR: &str = "bench 1
use workbench { Workbench }
use days { Day }

let a = Day()
let c = Day()

pub let w = Workbench()
  .part(a)
  .part(c)
  .show(a)
";

#[test]
fn a_workbench_keeps_one_document_with_each_parts_fields_under_its_name() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = vec![
        wb_abi::RunFile {
            pkg: 1,
            path: "days/day.bench".into(),
            bytes: PAIR_PKG.into(),
        },
        wb_abi::RunFile {
            pkg: 1,
            path: "days/wb-package.json".into(),
            bytes: br#"{"name": "days", "modules": ["day.bench"]}"#.to_vec(),
        },
    ];
    let a = s.take(&j, None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let first = s.show_frame(0).requests;
    assert_eq!(loads(&first), 1, "{first:?}");
    s.kept_loaded(Some(br#"{"day.bench": {"a.n": 10, "c.n": 200}}"#));
    s.requests();
    let n = |s: &SessionRun, part: &str| {
        let b = s.bench().expect("a workbench");
        b.state_json(part).unwrap().get("n").and_then(|v| v.as_f64()).unwrap() as i64
    };
    s.show_frame(0);
    assert!(n(&s, "a") >= 10 && n(&s, "a") < 20);
    assert!(n(&s, "c") >= 200, "{}", n(&s, "c"));
    let r = frames(&mut s, 0, 2000, 100);
    let (program, last) = saves(&r).last().cloned().expect("kept");
    assert_eq!(program, "day.bench");
    assert!(last.contains("\"a.n\":") && last.contains("\"c.n\":"), "{last}");
}
