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
            Request::KeptSave { program, bytes, .. } => {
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
    // still out: a report that closed the job here would leave the held run's own report, and its views, dropped
    assert_eq!(a.taken, Taken::Deferred);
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
    // two steps past the last time the playing run was asked
    let played = frames(&mut s, 0, 1200, 100);
    let n = n_of(&s);
    let (_, behind) = saves(&played).last().cloned().expect("kept while playing");
    assert_ne!(
        behind,
        format!("{{\"n\":{n}}}"),
        "the playing run is asked only so often"
    );
    s.pause();
    let paused = s.requests();
    let (_, text) = saves(&paused).last().cloned().expect("pausing keeps at once");
    assert_eq!(text, format!("{{\"n\":{n}}}"));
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

fn pair_files(package: &str) -> Vec<wb_abi::RunFile> {
    vec![
        wb_abi::RunFile {
            pkg: 1,
            path: "days/day.bench".into(),
            bytes: package.into(),
        },
        wb_abi::RunFile {
            pkg: 1,
            path: "days/wb-package.json".into(),
            bytes: br#"{"name": "days", "modules": ["day.bench"]}"#.to_vec(),
        },
    ]
}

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
    j.files = pair_files(PAIR_PKG);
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

/// A page session of `text` that was told what the store holds.
fn visit(text: &str, stored: &str) -> SessionRun {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, text), None);
    s.show_frame(0);
    s.kept_loaded(Some(stored.as_bytes()));
    s.requests();
    s.show_frame(0);
    s
}

#[test]
fn a_first_visit_with_an_empty_store_keeps_what_it_steps_to() {
    // nothing at all, and a store that holds only another Program's document
    for stored in ["{}", r#"{"other": {"n": 3}}"#] {
        let mut s = visit(TICKER, stored);
        let r = frames(&mut s, 0, 1000, 100);
        let (program, last) = saves(&r).last().cloned().expect("kept");
        assert_eq!(program, "day");
        assert!(last.starts_with("{\"n\":"), "{last}");
        // a visit closed after one step: the playing run has not been asked yet, and the page asks as it hides
        let mut s = visit(TICKER, stored);
        assert!(saves(&frames(&mut s, 0, 100, 100)).is_empty());
        assert_eq!(saves(&s.kept_frame().requests).len(), 1);
    }
}

#[test]
fn a_recovery_of_a_first_visit_goes_on_keeping() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, TICKER), None);
    let mut log = Vec::new();
    kept_log(&s.show_frame(0).requests, &mut log);
    s.kept_loaded(Some(br#"{}"#));
    kept_log(&s.requests(), &mut log);
    kept_log(&frames(&mut s, 0, 500, 100), &mut log);

    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    let mut recovery = job(2, TICKER);
    recovery.kind = job_kind::RECOVER;
    recovery.log = wb_abi::LogTail {
        cut_to: 0,
        entries: log,
    };
    fresh.take(&recovery, None);
    let mut r = fresh.requests();
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    r.extend(fresh.requests());
    assert_eq!(loads(&r), 1, "{r:?}");
    fresh.kept_loaded(Some(br#"{}"#));
    let mut r = fresh.requests();
    r.extend(frames(&mut fresh, 5000, 7000, 100));
    assert!(!saves(&r).is_empty(), "{r:?}");
}

/// Leaf Q14T8X: a persist value a lost worker had logged but not yet kept (a loss within `KEEP_EVERY_MS` of a
/// change) must be written after the recovery, not only if it changes again.
#[test]
fn a_value_the_lost_worker_had_not_yet_kept_is_kept_after_recovery() {
    let text = TICKER.replace("st.n += p.step", "if st.n < 3 { st.n += p.step }");
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, &text), None);
    let mut log = Vec::new();
    kept_log(&s.show_frame(0).requests, &mut log);
    s.kept_loaded(Some(br#"{}"#));
    kept_log(&s.requests(), &mut log);
    let r = frames(&mut s, 0, 400, 100);
    kept_log(&r, &mut log);
    assert_eq!(n_of(&s), 3);
    assert!(saves(&r).is_empty(), "not asked yet: {r:?}");

    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    let mut recovery = job(2, &text);
    recovery.kind = job_kind::RECOVER;
    recovery.log = wb_abi::LogTail {
        cut_to: 0,
        entries: log,
    };
    fresh.take(&recovery, None);
    let mut r = fresh.requests();
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    fresh.kept_loaded(Some(br#"{}"#));
    r.extend(fresh.requests());
    r.extend(frames(&mut fresh, 5000, 9000, 100));
    r.extend(fresh.kept_frame().requests);
    assert!(!saves(&r).is_empty(), "{r:?}");
}

#[test]
fn a_recovery_of_a_log_with_only_its_start_asks_for_the_store() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut recovery = job(2, TICKER);
    recovery.kind = job_kind::RECOVER;
    s.take(&recovery, None);
    let mut r = s.requests();
    r.extend(s.show_frame(0).requests);
    assert_eq!(loads(&r), 1, "{r:?}");
    // and it never read the store before its first instant, so it writes nothing over it
    s.kept_loaded(Some(br#"{"day": {"n": 1000}}"#));
    let mut r = s.requests();
    r.extend(frames(&mut s, 0, 2000, 100));
    assert!(saves(&r).is_empty(), "{r:?}");
}

/// Parts whose kept text came from the store: each within the cap, the two together past it.
const PADDED_PKG: &str = "bench 1
use view { Node, View, el, text }

record State { persist n: int = 0, persist pad: String = \"\" }
export builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day) {
    if st.n != 102 { st.n += p.step }
    if st.n == 12 { st.pad = \"\" }
  }
}

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

#[test]
fn the_cap_holds_the_whole_document_and_what_waited_is_written_when_it_fits() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = pair_files(PADDED_PKG);
    s.take(&j, None);
    s.show_frame(0);
    let pad = "x".repeat(40_000);
    // `a` empties its pad at its twelfth step; `c` stops changing at 102, long before
    let stored = format!(r#"{{"day.bench": {{"a.n": 0, "a.pad": "{pad}", "c.n": 100, "c.pad": "{pad}"}}}}"#);
    s.kept_loaded(Some(stored.as_bytes()));
    let mut r = s.requests();
    r.extend(s.show_frame(0).requests);
    r.extend(frames(&mut s, 0, 600, 100));
    assert!(saves(&r).is_empty(), "two parts past the cap together are not written");
    assert_eq!(refusals(&r).len(), 1, "said once: {r:?}");
    assert!(refusals(&r)[0].contains("65536"), "{}", refusals(&r)[0]);
    let r = frames(&mut s, 700, 3000, 100);
    let (_, last) = saves(&r).last().cloned().expect("it fits now");
    assert!(last.contains("\"c.n\":102"), "{}", &last[..200]);
    assert!(last.contains("\"a.pad\":\"\""));
}

/// The said names of the fields dropped from a document that held fields the Program no longer keeps (leaf 3ODX8b).
fn drops(requests: &[Request]) -> Vec<String> {
    refusals(requests)
        .into_iter()
        .filter(|m| m.contains("dropped"))
        .collect()
}

#[test]
fn a_field_the_program_no_longer_keeps_is_dropped_when_it_blocks_a_write() {
    let stored = format!(r#"{{"left": "{}"}}"#, "x".repeat(65_530));
    let mut s = SessionRun::new().with_store(wb_base::parse(&stored).unwrap());
    s.take(&job(1, TICKER), None);
    s.show_frame(0);
    let mut r = frames(&mut s, 0, 2000, 100);
    // the stale field blocks every write, so it is dropped and the write goes
    let (_, last) = saves(&r).last().cloned().expect("the write goes: {r:?}");
    assert!(!last.contains("left"), "{last}");
    assert!(last.contains("\"n\":"), "{last}");
    // the person is told once, and by name
    assert_eq!(drops(&r).len(), 1, "said once: {r:?}");
    assert!(drops(&r)[0].contains("left"), "{}", drops(&r)[0]);
    assert!(
        !refusals(&r).iter().any(|m| m.contains("past the cap")),
        "the write went, it was not refused: {r:?}"
    );
    // and nothing is said again on the writes after
    r = frames(&mut s, 2000, 6000, 100);
    assert!(drops(&r).is_empty(), "{r:?}");
}

#[test]
fn a_workbench_drops_the_stale_fields_of_every_part_when_they_block_a_write() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = pair_files(PAIR_PKG);
    s.take(&j, None);
    s.show_frame(0);
    let stale = "x".repeat(40_000);
    let stored = format!(r#"{{"day.bench": {{"a.n": 0, "a.old": "{stale}", "c.n": 0, "c.old": "{stale}"}}}}"#);
    s.kept_loaded(Some(stored.as_bytes()));
    s.requests();
    let r = frames(&mut s, 0, 2000, 100);
    let (program, last) = saves(&r).last().cloned().expect("the write goes: {r:?}");
    assert_eq!(program, "day.bench");
    assert!(!last.contains("old"), "{last}");
    assert!(last.contains("\"a.n\":") && last.contains("\"c.n\":"), "{last}");
    let said = drops(&r);
    assert_eq!(said.len(), 1, "said once: {r:?}");
    assert!(said[0].contains("a.old") && said[0].contains("c.old"), "{}", said[0]);
}

#[test]
fn an_edit_taken_in_place_goes_on_keeping() {
    let mut single = visit(TICKER, "{}");
    frames(&mut single, 0, 600, 100);
    let a = single.take(&job(2, &TICKER.replace("n {st.n}", "NEW {st.n}")), None);
    assert_eq!(a.taken, Taken::InPlace);
    single.requests();
    assert!(!saves(&frames(&mut single, 700, 2000, 100)).is_empty());

    // a workbench's edited package has its parts built again
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = pair_files(PAIR_PKG);
    s.take(&j, None);
    s.show_frame(0);
    s.kept_loaded(Some(br#"{}"#));
    s.requests();
    s.show_frame(0);
    frames(&mut s, 0, 600, 100);
    let mut edit = job(2, PAIR);
    edit.files = pair_files(&PAIR_PKG.replace("st.n += p.step", "st.n += p.step * 2"));
    assert_eq!(s.take(&edit, None).taken, Taken::InPlace);
    s.requests();
    let (_, last) = saves(&frames(&mut s, 700, 3000, 100)).last().cloned().expect("kept");
    assert!(last.contains("\"a.n\":") && last.contains("\"c.n\":"), "{last}");
}

#[test]
fn a_workbenchs_first_visit_keeps_each_parts_fields() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = pair_files(PAIR_PKG);
    s.take(&j, None);
    s.show_frame(0);
    s.kept_loaded(Some(br#"{}"#));
    s.requests();
    s.show_frame(0);
    let r = frames(&mut s, 0, 2000, 100);
    let (program, last) = saves(&r).last().cloned().expect("kept");
    assert_eq!(program, "day.bench");
    assert!(last.contains("\"a.n\":") && last.contains("\"c.n\":"), "{last}");
}
