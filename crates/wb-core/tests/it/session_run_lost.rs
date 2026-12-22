//! A lost run worker, however it was lost (bench/HOST.md `[host.outcome]`): the next text recovers its run, and where
//! that cannot be done, or the editor core was restarted too, a Program that fetches waits for the person. With it,
//! what the recovered run has to hold on to: each file's endpoints, the chosen Program, the values the store holds.

use crate::fetch_page::*;
use wb_abi::schema::job_kind;
use wb_abi::{LogEntry, LogTail, Request, RunFile, RunJob};
use wb_core::session_run::{SessionRun, Taken, log_kind};
use wb_host::Place;
use wb_run::Outcome;

/// A GET at every second, nothing kept.
fn polls() -> String {
    unkept("asks.push(api.get(\"/a\", \"a\"))")
}

/// A Program that calls nothing: it counts.
const QUIET: &str = "bench 1
use view { Node, View, el, text }

record State { n: int = 0 }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App) { st.n += 1 }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }
}
";

/// Recovered at once, or with the text to take once the log is replayed.
#[track_caller]
fn assert_recovered(taken: Taken) {
    assert!(matches!(taken, Taken::Recovered | Taken::Deferred), "{taken:?}");
}

fn edited(text: &str) -> String {
    // taken in place by a run that has it: a renamed view would start a new one
    text.to_owned() + "// edited\n"
}

/// A new core after a panic: it loads the text again and says why (web/boot.js `recover`).
fn restarted(text: &str) -> (Page, Taken) {
    let mut p = Page::new();
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    p.core.panic_notice("boom");
    let job = settled(&mut p.core, None, 1000.0);
    let taken = p.take(&job);
    p.loaded(Some("{}"));
    (p, taken)
}

#[test]
fn the_text_after_a_trap_recovers_the_run() {
    let mut p = opened(&polls());
    p.frames(1.5);
    p.trap();
    assert_recovered(p.edit(&edited(&polls()), 10_000.0));
    let before = p.performed.len();
    p.frames(2.0);
    assert!(p.performed.len() > before, "{}", p.said());
}

#[test]
fn a_recovered_run_that_is_heard_from_recovers_again_after_another_trap() {
    let mut p = opened(&polls());
    p.frames(1.5);
    p.trap();
    assert_recovered(p.edit(&edited(&polls()), 10_000.0));
    p.frames(1.5);
    p.trap();
    assert_recovered(p.edit(&polls(), 20_000.0));
}

#[test]
fn a_recovery_that_traps_again_holds_the_next_run_until_the_person_runs_it() {
    let mut p = opened(&polls());
    p.frames(1.5);
    p.trap();
    let lost = settled(&mut p.core, Some(&edited(&polls())), 10_000.0);
    assert_eq!(lost.kind, job_kind::RECOVER_THEN_TEXT);
    // it traps too: nothing of it comes back
    p.trap();
    let before = p.performed.len();
    assert_eq!(p.edit(&polls(), 20_000.0), Taken::NoRun);
    p.frames(3.0);
    assert_eq!(p.performed.len(), before, "started by itself");
    let card = p.run.pane_markup();
    assert!(card.contains("Run anyway"), "{card}");
    assert!(card.contains("https://a.example"), "{card}");
    // another edit is held all the same
    assert_eq!(p.edit(&edited(&polls()), 30_000.0), Taken::NoRun);
    p.approve();
    p.frames(2.0);
    assert!(p.performed.len() > before, "{}", p.said());
}

#[test]
fn the_loss_cap_holds_the_next_run() {
    let mut p = opened(&polls());
    p.frames(1.5);
    p.core.run_replaced();
    p.core.run_gave_up();
    p.run = worker(&[]);
    let before = p.performed.len();
    assert_eq!(p.edit(&edited(&polls()), 10_000.0), Taken::NoRun);
    p.frames(3.0);
    assert_eq!(p.performed.len(), before);
    p.approve();
    p.frames(2.0);
    assert!(p.performed.len() > before);
}

#[test]
fn a_program_that_does_not_fetch_is_never_held() {
    let mut p = opened(QUIET);
    p.frames(1.5);
    p.core.run_replaced();
    p.core.run_gave_up();
    p.run = worker(&[]);
    assert_eq!(p.edit(&edited(QUIET), 10_000.0), Taken::Opened);
    let (_, taken) = restarted(QUIET);
    assert_eq!(taken, Taken::Opened);
}

/// A Program whose every run traps the worker: each text is one job, and no job is sent twice over the same loss.
#[test]
fn a_text_that_traps_the_worker_every_time_does_not_loop() {
    let mut p = opened(QUIET);
    p.frames(1.5);
    p.trap();
    let first = settled(&mut p.core, Some(&edited(QUIET)), 10_000.0);
    assert_eq!(first.kind, job_kind::RECOVER_THEN_TEXT);
    p.trap();
    let second = settled(&mut p.core, Some(QUIET), 20_000.0);
    assert_ne!(
        second.kind,
        job_kind::RECOVER_THEN_TEXT,
        "the log is not replayed again"
    );
    assert!(!second.log.entries.iter().any(|e| e.kind == log_kind::EVENT));
}

#[test]
fn the_first_run_after_the_editor_core_restarted_waits_for_the_person() {
    let (mut p, taken) = restarted(&polls());
    assert_eq!(taken, Taken::NoRun);
    p.frames(3.0);
    assert!(p.performed.is_empty());
    assert!(p.run.pane_markup().contains("Run anyway"));
    p.approve();
    p.frames(2.0);
    assert!(!p.performed.is_empty(), "{}", p.run.pane_markup());
    // the run is heard from: an edit is an edit like any other
    assert_eq!(p.edit(&edited(&polls()), 10_000.0), Taken::InPlace);
}

#[test]
fn a_log_that_cannot_be_recovered_holds_the_next_run() {
    let mut p = opened(&polls());
    p.core.log_tail(LogTail {
        cut_to: 0,
        entries: vec![LogEntry {
            stamp: 0,
            kind: log_kind::START,
            name: "app.bench".into(),
            value: wb_base::canonical(&wb_base::Value::string("bench 1\nlet (")),
        }],
    });
    p.trap();
    assert_eq!(p.edit(&edited(&polls()), 10_000.0), Taken::NoRun);
    p.frames(3.0);
    assert!(p.performed.is_empty());
    assert!(p.run.pane_markup().contains("Run anyway"));
}

#[test]
fn values_the_page_handed_back_are_confirmed_before_a_write() {
    let text = app("if st.n == 0 {
      st.n = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }");
    let mut p = Page::new();
    p.take(&job(1, &text));
    // the page's own copy of a write it never saw stored is handed back as if it were stored (web/keep.js `load`)
    p.loaded(Some("{\"app\":{\"sent\":3}}"));
    p.frames(2.0);
    assert!(p.performed.is_empty(), "performed with `sent` = 3 never confirmed");
    assert_eq!(p.confirms.len(), 1, "{:?}", p.confirms);
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["pay"]);
}

#[test]
fn a_recovered_write_confirms_the_values_the_replayed_run_holds() {
    // `sent` goes up and back down: the lost worker's last save of it never reached the page
    let text = app("st.n = st.n + 1
    if st.n == 1 { asks.push(api.get(\"/up\", \"up\")) }
    if st.n == 2 { asks.push(api.get(\"/down\", \"down\")) }
    if st.n == 6 { asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\")) }
    for a in got {
      match a {
        .done(request, response) => st.sent = if request.tag == \"up\" { 1 } else { 0 }
        .refused(request, why) => {}
        .failed(request, why) => {}
      }
    }");
    let mut p = Page::new();
    p.open(&text);
    p.frames(1.2);
    p.answer(0, Outcome::fetched(200, Vec::new(), Vec::new()));
    p.frames(1.0);
    p.answer(1, Outcome::fetched(200, Vec::new(), Vec::new()));
    p.frames(0.6);
    p.lose(&text);
    // the store holds the value in between
    p.loaded(Some("{}"));
    p.confirms.clear();
    let mut saved = Vec::new();
    for _ in 0..80 {
        p.wall += 100;
        let f = p.run.display_frame(f64::from(p.wall));
        for r in &f.requests {
            if let Request::KeptSave { bytes, .. } = r {
                saved.push(String::from_utf8_lossy(bytes).into_owned());
            }
        }
        p.carry(&f);
        p.drain();
    }
    assert!(p.performed.len() == 2, "waits for the store: {:?}", p.tags());
    assert_eq!(saved.last().map(String::as_str), Some("{\"sent\":0}"), "{saved:?}");
    p.confirm(Ok(()));
    assert_eq!(p.tags(), ["up", "down", "pay"]);
}

#[test]
fn each_files_endpoints_outlive_the_worker() {
    let first = polls();
    let second = first.replace("a.example", "b.example");
    let mut p = Page::new();
    p.take(&job(1, &first));
    p.frames(1.5);
    let mut other = job(2, QUIET);
    other.name = "other.bench".into();
    p.take(&other);
    p.frames(1.5);
    p.core.run_replaced();
    p.run = worker(&[]);
    // back to the first file, its text now naming an origin nobody approved
    let sent = settled(&mut p.core, Some(&second), 10_000.0);
    let mut back = sent.clone();
    back.name = "app.bench".into();
    back.kind = job_kind::TEXT;
    let before = p.performed.len();
    p.take(&back);
    p.frames(3.0);
    assert_eq!(p.performed.len(), before, "{:?}", p.origins());
    assert!(p.run.pane_markup().contains("https://b.example"));
}

#[test]
fn a_recovery_runs_the_program_that_was_chosen() {
    let text = polls() + "\npub let second = App().x(1)\n";
    let text = text.replace(
        "asks.push(api.get(\"/a\", \"a\"))",
        "asks.push(api.get(if p.x == 0 { \"/first\" } else { \"/second\" }, \"a\"))",
    );
    let mut p = Page::new();
    let mut chosen = job(1, &text);
    chosen.program = Some("second".into());
    // as the editor core's job says, after the `load` and the choice below
    chosen.opens = 3;
    p.core.load("app.bench", &text.encode_utf16().collect::<Vec<_>>(), 0.0);
    p.core.open_program("second", 0.0);
    p.take(&chosen);
    p.frames(2.5);
    p.lose_chosen(&text, "second");
    p.frames(3.0);
    let paths: Vec<String> = p.performed.iter().map(|(_, a)| field(a, "path")).collect();
    assert!(paths.iter().all(|path| path == "/second"), "{paths:?}");
}

#[test]
fn two_equal_requests_of_one_step_are_both_handed_over() {
    let text = unkept(
        "if st.n == 0 {
      st.n = 1
      asks.push(api.get(\"/a\", \"a\"))
      asks.push(api.get(\"/a\", \"a\"))
    }",
    );
    let mut p = Page::new();
    p.take(&job(1, &text));
    p.frames(1.5);
    assert_eq!(p.tags(), ["a", "a"]);
}

#[test]
fn a_write_confirmed_after_a_branch_is_remembered() {
    let text = app("st.n = st.n + 1
    st.sent = st.sent + 1
    asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\"))");
    let mut p = Page::new();
    p.open(&text);
    p.frames(3.5);
    p.confirm(Ok(()));
    let f = p.run.book_url_frame("wb:seek?t=1.5");
    p.carry(&f);
    p.drain();
    let mut edit = job(2, &text.replace("/pay", "/again"));
    edit.moves = 1;
    assert_eq!(p.take(&edit), Taken::InPlace);
    let f = p.run.book_url_frame("wb:resume");
    p.carry(&f);
    p.drain();
    p.frames(1.5);
    p.confirm(Ok(()));
    let before = p.tags();
    p.lose(&text.replace("/pay", "/again"));
    p.loaded(Some("{}"));
    p.frames(3.0);
    p.confirm(Ok(()));
    p.frames(1.0);
    let after = p.tags();
    for tag in &after[before.len()..] {
        let was = before.iter().rev().take(1).any(|t| t == tag);
        assert!(!was, "performed again: {before:?} then {after:?}");
    }
}

const CALLER: &str = "bench 1
use host { Endpoint, Fetch, Fetched, get }
use view { Node, View, el, text }

record State { n: int = 0 }
let here: Endpoint = Endpoint(origin: \"https://a.example\")
export builder Caller { api: Endpoint = here }
pub language Caller {
  fn clock(p: Caller) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Caller) -> State { return State() }
  fn step(st: inout State, p: Caller, asks: inout [Fetch max 4], got: [Fetched max 4]) {
    st.n += 1
    asks.push(p.api.get(\"/x\", \"\"))
    for a in got {}
  }
  fn text(st: State, p: Caller) -> String { return \"{st.n}\" }
}
pub ui Caller {
  /// Board
  fn board(st: State, p: Caller, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }
}
";

const BENCH: &str = "bench 1
use workbench { Workbench }
use caller { Caller }

let one = Caller()

pub let w = Workbench()
  .part(one)
  .show(one.view.board)
";

#[test]
fn run_anyway_locks_a_workbench_to_the_approved_list() {
    let of = |n: u32, part: &str| RunJob {
        files: vec![RunFile {
            pkg: 0,
            path: "caller/caller.bench".into(),
            bytes: part.into(),
        }],
        ..job(n, BENCH)
    };
    let mut p = Page::new();
    let a = p.run.take(&of(1, CALLER), None);
    assert!(a.report.diags.iter().all(|d| d.severity != 0), "{:?}", a.report.diags);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.frames(2.0);
    let second = CALLER.replace("a.example", "b.example");
    assert_eq!(p.take(&of(2, &second)), Taken::Kept);
    p.approve();
    p.run.take_effect_events();
    p.frames(3.0);
    let after = format!("{:?}", p.run.take_effect_events());
    assert!(after.contains("b.example"), "{after}");
    assert!(
        !after.contains("after the run opened"),
        "approved, yet refused: {after}"
    );
}

#[test]
fn an_edit_between_the_watchdog_and_the_recovery_does_not_start_a_new_run() {
    let mut p = opened(&polls());
    p.frames(1.5);
    // the watchdog replaced the worker; the page has not asked for the recovery yet
    p.core.run_replaced();
    let job = settled(&mut p.core, Some(&edited(&polls())), 10_000.0);
    assert_eq!(job.kind, job_kind::RECOVER_THEN_TEXT);
}

#[test]
fn a_headless_session_is_never_held() {
    let mut s = SessionRun::new().with_host(Place::Headless, vec![]);
    let mut lost = job(1, &polls());
    lost.kind = job_kind::TEXT_AFTER_LOSS;
    assert_eq!(s.take(&lost, None).taken, Taken::Opened);
}

#[test]
fn a_watchdog_recovery_that_opens_no_run_holds_the_next_one() {
    let mut p = opened(&polls());
    let start = LogEntry {
        stamp: 0,
        kind: log_kind::START,
        name: "app.bench".into(),
        value: wb_base::canonical(&wb_base::Value::string("bench 1\nlet (")),
    };
    p.core.log_tail(LogTail {
        cut_to: 0,
        entries: vec![start],
    });
    let f = p.core.run_lost(0.0).expect("a recovery");
    let recovery = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job");
    p.run = worker(&[]);
    assert_eq!(p.take(&recovery), Taken::NoRun);
    assert_eq!(p.edit(&edited(&polls()), 10_000.0), Taken::NoRun);
    p.frames(3.0);
    assert!(p.performed.is_empty());
    assert!(p.run.pane_markup().contains("Run anyway"));
}
