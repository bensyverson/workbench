//! A fresh run worker in a page that is given a job without the editor core's tally of writes cannot know what was
//! handed over before it, so it holds a Program that fetches for the person (bench/HOST.md `[host.outcome]`). No
//! ordinary path sends one. An ask is a read: it is remembered for its stored answer, and never held back; a job the page dropped is told of once, whatever else
//! it dropped; headless keeps the tally through `play`.

use crate::fetch_page::*;
use wb_abi::{LogEntry, LogTail, Request, RunJob};
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session::Session;
use wb_core::session_run::{SessionRun, Taken, log_kind};
use wb_host::Place;

fn card(p: &Page) -> bool {
    p.run.pane_node(PaneAct::RunAnyway).is_some()
}

fn titled(title: &str) -> String {
    STARTED.replace("/// Board", &format!("/// {title}"))
}

fn untallied(n: u32, text: &str) -> RunJob {
    RunJob {
        tally: false,
        ..job(n, text)
    }
}

#[test]
fn a_fresh_worker_given_a_job_without_the_tally_holds_a_fetching_program_until_the_press() {
    let mut p = Page::new();
    assert_eq!(p.take(&untallied(1, STARTED)), Taken::NoRun);
    assert!(card(&p), "{}", p.run.pane_markup());
    // the next text is held as well
    assert_eq!(p.take(&untallied(2, &titled("Panel"))), Taken::NoRun);
    assert!(p.performed.is_empty(), "{:?}", p.tags());
    p.approve();
    p.loaded(Some("{}"));
    p.frames(1.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
    assert!(!card(&p), "{}", p.run.pane_markup());
}

#[test]
fn a_fresh_worker_without_the_tally_still_runs_what_does_not_fetch() {
    let quiet = "bench 1
use view { Node, View, el, text }

record State { n: int = 0 }
pub builder App { x: int = 0 }
pub language App {
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App) {}
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }
}
";
    let mut p = Page::new();
    assert_eq!(p.take(&untallied(1, quiet)), Taken::Opened);
    assert!(!card(&p), "{}", p.run.pane_markup());
}

#[test]
fn a_tally_that_comes_after_a_first_job_without_one_is_still_taken() {
    let mut p = opened(STARTED);
    let carried = settled(&mut p.core, Some(&titled("Two")), 2000.0);
    assert!(carried.tally);
    let quiet = untallied(carried.job, "bench 1\n");
    p.trap();
    assert_eq!(p.take(&quiet), Taken::NoRun);
    p.take(&carried);
    p.approve_if_held();
    p.frames(1.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

#[test]
fn headless_is_not_held() {
    let mut run = SessionRun::new().with_host(Place::Headless, Vec::new());
    assert_eq!(run.take(&untallied(1, STARTED), None).taken, Taken::Opened);
    run.show_frame(0);
    while run.has_more() {
        run.continue_frame();
    }
    assert_eq!(run.take_fetches().len(), 1);
}

/// Every job the editor core makes for a worker that has not answered one says it carries the tally, so no ordinary
/// open, edit, recovery or reopen shows the card.
#[test]
fn no_ordinary_path_shows_the_card() {
    let mut p = opened(STARTED);
    assert!(!card(&p), "open");
    p.edit(&titled("Two"), 2000.0);
    assert!(!card(&p), "edit");
    p.lose(&titled("Two"));
    assert!(!card(&p), "recovery");
    p.edit(&titled("Three"), 6000.0);
    assert!(!card(&p), "edit after a recovery");
    p.trap();
    p.edit(&titled("Four"), 8000.0);
    assert!(!card(&p), "edit after a trap");
    let units: Vec<u16> = STARTED.encode_utf16().collect();
    p.core.load("app.bench", &units, 10000.0);
    let j = settled(&mut p.core, None, 11000.0);
    p.take(&j);
    p.drain();
    assert!(!card(&p), "reopen");
    p.trap();
    p.core.load("app.bench", &units, 13000.0);
    let j = settled(&mut p.core, None, 14000.0);
    p.take(&j);
    p.drain();
    assert!(!card(&p), "reopen under a lost worker");
    assert_eq!(p.tags().len(), 3, "the open and each reopen: {:?}", p.tags());
}

fn job_in(f: &wb_abi::Frame) -> RunJob {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job")
}

/// Two jobs dropped at one loss, the other one told of first: the recovery that never ran still did not fail.
#[test]
fn a_drop_of_another_job_does_not_settle_what_became_of_a_recovery() {
    let mut p = opened(STARTED);
    let other = settled(&mut p.core, Some(&titled("Two")), 2000.0);
    let recovery = job_in(&p.core.run_lost(3000.0).expect("a recovery"));
    p.trap();
    p.core.run_dropped(other.job, p.replaced, 0.0);
    let f = p.core.run_dropped(recovery.job, p.replaced, 0.0).expect("made again");
    let taken = p.take(&job_in(&f));
    assert!(matches!(taken, Taken::Recovered | Taken::Deferred), "{taken:?}");
    p.drain();
    assert!(!card(&p), "{}", p.run.pane_markup());
}

/// The remade job meets a second loss before it arrives: it is made a third time, a recovery still, with the tally.
#[test]
fn a_remade_job_that_is_dropped_again_is_made_again_and_nothing_repeats() {
    let mut p = opened(STARTED);
    let queued = job_in(&p.core.run_lost(1000.0).expect("a recovery"));
    p.trap();
    let remade = job_in(&p.core.run_dropped(queued.job, p.replaced, 0.0).expect("made again"));
    p.trap();
    let taken = p.remake(&remade);
    assert_eq!(taken, Taken::Recovered);
    p.frames(1.0);
    p.edit(&titled("Panel"), 5000.0);
    p.frames(1.0);
    assert!(!card(&p), "{}", p.run.pane_markup());
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

/// The entry the run worker hands over for `request`, as `Session::handed` reads it.
fn handed(core: &mut Session, opens: u32, request: &str) -> bool {
    let value = format!(
        "{{\"T\":\"1\",\"answers\":\"got\",\"endpoints\":[],\"file\":\"app.bench\",\"opens\":{opens},\
         \"request\":{request},\"run\":1,\"tag\":{}}}",
        request.len()
    );
    let entry = LogEntry {
        stamp: 1000,
        kind: log_kind::HANDED,
        name: "asks".into(),
        value,
    };
    core.handed(
        &LogTail {
            cut_to: 0,
            entries: vec![entry],
        }
        .encode(),
    )
}

#[test]
fn an_ask_handed_over_is_remembered_apart_from_the_writes() {
    let job_at = |core: &mut Session, now| settled(core, Some(&format!("{STARTED}\n// {now}\n")), now);
    let writes = |core: &mut Session, now| {
        let entries = job_at(core, now).log.entries;
        entries.iter().filter(|e| e.kind == log_kind::WRITES).count()
    };
    let mut p = opened(STARTED);
    p.trap();
    let opens = job_at(&mut p.core, 1900.0).opens;
    p.trap();
    let before = writes(&mut p.core, 2000.0);
    assert!(handed(
        &mut p.core,
        opens,
        "{\"messages\":[],\"to\":{\"tier\":\"fast\"}}"
    ));
    p.trap();
    // one more entry, under a key of its own that no write's can equal
    let entries = job_at(&mut p.core, 3000.0).log.entries;
    assert_eq!(
        entries.iter().filter(|e| e.value.contains("\"ask:")).count(),
        1,
        "{entries:?}"
    );
    p.trap();
    assert_eq!(writes(&mut p.core, 4000.0), before + 1);
    assert!(handed(
        &mut p.core,
        opens,
        "{\"method\":\"post\",\"path\":\"/other\",\"to\":{\"origin\":\"x\"}}"
    ));
    p.trap();
    assert_eq!(writes(&mut p.core, 6000.0), before + 2);
}

/// A headless `play` replays on a fresh run of the same session: what was handed over before it is still held.
#[test]
fn headless_play_keeps_the_tally() {
    use wb_core::headless::{Page as Headless, Row};
    use wb_core::texts::{Doc, Open};
    let doc = |path: &str, bytes: Vec<u8>| Doc {
        path: path.into(),
        bytes,
    };
    let open = |book| Open {
        program: Some(("app.bench".into(), STARTED.into())),
        packages: Vec::new(),
        book,
    };
    let rows = |page: &mut Headless, script: &str| -> Vec<Row> {
        page.run_script(script)
            .blocks
            .into_iter()
            .flat_map(|b| b.rows)
            .collect()
    };
    let recorded = rows(
        &mut Headless::open(open(Vec::new())),
        "wait for=1\nrecord file=r.json\n",
    );
    let story = recorded
        .iter()
        .find_map(|r| match r {
            Row::File { bytes, .. } => wb_base::parse(&String::from_utf8_lossy(bytes)).ok(),
            _ => None,
        })
        .expect("a record");
    let story = wb_base::canonical(story.get("log").expect("a log")).into_bytes();
    let mut page = Headless::open(open(vec![
        doc("book/quick-start.md", b"# Q\n".to_vec()),
        doc("book/story.json", story),
    ]));
    let script = "wait for=1\nplay log=book/story.json\n\
                  edit file=app.bench find=\"/// Board\" with=\"/// Panel\"\nwait for=1\nstate\n";
    let after = format!("{:?}", rows(&mut page, script));
    assert_eq!(count(&after, "interrupted"), 1, "{after}");
}

impl Page {
    fn approve_if_held(&mut self) {
        if card(self) {
            self.approve();
        }
    }
}

fn broken(text: &str) -> Vec<u16> {
    format!("{text}\nlet broken = \n").encode_utf16().collect()
}

/// A recovery with no log whose newest run only held: it takes that run's number, holds again and writes on.
#[test]
fn a_logless_recovery_of_a_run_that_only_held() {
    let first = unkept(EVERY);
    let mut p = opened(&first);
    p.frames(2.0);
    p.log_arrives = false;
    let two = first.replace("/// Board", "/// Two");
    assert_eq!(p.edit(&two, 2000.0), Taken::Restarted);
    p.frames(1.0);
    p.log_arrives = true;
    let n = p.performed.len();
    p.lose(&two);
    p.frames(6.0);
    once_each(&p);
    assert!(p.performed.len() > n, "new writes go: {:?}", p.tags());
}

/// Writes made after a person's open that started no run, then a lost worker, then the mending edit.
#[test]
fn writes_after_a_broken_reopen_survive_a_lost_worker() {
    let first = unkept(EVERY);
    let mut p = opened(&first);
    p.frames(1.0);
    p.core
        .load("app.bench", &"bench 1\n".encode_utf16().collect::<Vec<_>>(), 2000.0);
    p.core.replace_text(&broken(&first), 0, 2500.0);
    let j = settled(&mut p.core, None, 3000.0);
    assert_eq!(p.take(&j), Taken::Kept);
    let at_open = p.performed.len();
    p.frames(2.0);
    let since = p.tags().split_off(at_open);
    assert!(!since.is_empty());
    p.trap();
    p.edit(&first.replace("/// Board", "/// Two"), 8000.0);
    p.frames(6.0);
    for tag in &since {
        let n = p.tags().iter().filter(|t| *t == tag).count();
        assert_eq!(n, 1, "{tag} of {since:?}: {:?}", p.tags());
    }
}

/// Two losses before the person's reopen is taken: the card may come, and the press lets it go.
#[test]
fn a_reopen_under_two_lost_workers_still_starts_on_a_press() {
    let mut p = opened(STARTED);
    let units: Vec<u16> = STARTED.encode_utf16().collect();
    p.core.load("app.bench", &units, 2000.0);
    let queued = settled(&mut p.core, None, 3000.0);
    p.trap();
    p.trap();
    p.remake(&queued);
    p.approve_if_held();
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
    assert!(!card(&p));
}

/// The press after a failed recovery lets go for good: no card at the next edit or loss.
#[test]
fn the_card_stays_gone_after_the_press() {
    let mut p = opened(STARTED);
    p.core.run_gave_up();
    p.trap();
    p.edit(STARTED, 2000.0);
    p.approve();
    p.frames(1.0);
    p.edit("bench 1\n", 4000.0);
    p.edit(STARTED, 6000.0);
    assert!(!card(&p), "{}", p.run.pane_markup());
    p.trap();
    p.edit(&titled("Two"), 8000.0);
    assert!(!card(&p), "{}", p.run.pane_markup());
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}

/// A report the old worker sent, heard after the loss, does not stop the tally going to the fresh one.
#[test]
fn an_old_workers_report_does_not_count_for_the_fresh_one() {
    let mut p = opened(STARTED);
    let first = settled(&mut p.core, Some(&titled("Two")), 2000.0);
    let old = p.run.take(&first, None);
    p.trap();
    p.core.apply_report(&old.report.encode()).expect("a report");
    let next = settled(&mut p.core, Some(&titled("Three")), 4000.0);
    assert!(next.tally);
    assert!(next.log.entries.iter().any(|e| e.kind == log_kind::WRITES));
}

/// A reopen with a text that does not check, under a lost worker: the text that mends it starts the person's run,
/// as it does with a healthy worker.
#[test]
fn a_broken_reopen_under_a_lost_worker_starts_the_persons_run_once_mended() {
    let mut p = opened(STARTED);
    p.core.load("app.bench", &broken(STARTED), 2000.0);
    let queued = settled(&mut p.core, None, 3000.0);
    p.trap();
    p.remake(&queued);
    p.loaded(Some("{}"));
    p.edit(STARTED, 6000.0);
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}
