//! Review of `persist` (73b22a77): a text superseded while the store is read, and the red probes of what is filed.

use wb_abi::schema::job_kind;
use wb_abi::{Request, RunJob};
use wb_core::session_run::SessionRun;
use wb_host::Place;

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

fn recovery(entries: Vec<wb_abi::LogEntry>) -> RunJob {
    RunJob {
        kind: job_kind::RECOVER,
        log: wb_abi::LogTail { cut_to: 0, entries },
        ..job(2, TICKER)
    }
}

fn plain() -> String {
    TICKER.replace("persist n", "n")
}

fn saves(requests: &[Request]) -> Vec<String> {
    requests
        .iter()
        .filter_map(|r| match r {
            Request::KeptSave { bytes, .. } => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .collect()
}

fn frames(s: &mut SessionRun, from: u32, to: u32, step: u32) -> Vec<Request> {
    (from..=to)
        .step_by(step as usize)
        .flat_map(|ms| s.display_frame(f64::from(ms)).requests)
        .collect()
}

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
fn a_newer_text_supersedes_the_one_waiting_for_the_store() {
    let mut s = SessionRun::new().with_host(Place::Artifact, vec![]);
    s.take(&job(1, TICKER), None);
    s.show_frame(0);
    // `persist` is taken out while the store is read: this text waits for nothing
    let newer = plain().replace("n {st.n}", "NEW {st.n}");
    s.take(&job(2, &newer), None);
    s.kept_loaded(Some(br#"{}"#));
    let r = s.requests();
    let live = s.live().expect("the newer text's run");
    assert!(live.opened_text().contains("NEW "));
    assert!(live.log_from(0).is_empty(), "the older text was not played over it");
    assert!(!r.iter().any(|r| matches!(r, Request::Report { .. })), "{r:?}");
}

#[test]
#[ignore = "red probe for zPxHfW"]
fn red_probe_a_field_marked_persist_by_an_edit_writes_over_the_store() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, &plain()), None);
    s.show_frame(0);
    frames(&mut s, 0, 500, 100);
    s.take(&job(2, TICKER), None);
    let mut r = s.requests();
    s.kept_loaded(Some(br#"{"day": {"n": 1000}}"#));
    r.extend(s.requests());
    r.extend(frames(&mut s, 600, 2000, 100));
    // `[host.store-places]`: what was stored for it is read at the next new run, so it must still be there
    assert!(saves(&r).iter().all(|t| t.contains("\"n\":1000")), "{:?}", saves(&r));
}

#[test]
#[ignore = "red probe for zPxHfW"]
fn red_probe_a_recovery_after_an_unreadable_store_writes_over_it() {
    let mut s = SessionRun::new().with_host(Place::Artifact, vec![]);
    s.take(&job(1, TICKER), None);
    let mut log = Vec::new();
    kept_log(&s.show_frame(0).requests, &mut log);
    s.kept_loaded(None);
    kept_log(&s.requests(), &mut log);
    kept_log(&frames(&mut s, 0, 500, 100), &mut log);

    let mut fresh = SessionRun::new().with_host(Place::Artifact, vec![]);
    fresh.take(&recovery(log), None);
    let mut r = fresh.requests();
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    r.extend(fresh.requests());
    // the store answers this time, to a run that never restored from it
    fresh.kept_loaded(Some(br#"{"day": {"n": 1000}}"#));
    r.extend(fresh.requests());
    r.extend(frames(&mut fresh, 5000, 7000, 100));
    assert!(saves(&r).is_empty(), "{:?}", saves(&r));
}

#[test]
#[ignore = "red probe for zPxHfW"]
fn red_probe_a_recovery_with_no_inputs_never_reads_the_store() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, TICKER), None);
    let mut log = Vec::new();
    kept_log(&s.show_frame(0).requests, &mut log);
    s.kept_loaded(Some(br#"{}"#));
    kept_log(&s.requests(), &mut log);

    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    fresh.take(&recovery(log), None);
    let mut r = fresh.requests();
    r.extend(fresh.show_frame(0).requests);
    r.extend(frames(&mut fresh, 0, 2000, 100));
    let loads = r.iter().filter(|r| matches!(r, Request::KeptLoad)).count();
    assert_eq!(loads, 1);
}
