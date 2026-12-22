//! A run an edit restarts does not repeat the writes an earlier run of the file handed over (bench/HOST.md
//! `[host.outcome]`): the person is asked about each as one already sent (`[host.approval]`) until they say yes to an
//! equal one, and the harness's person does not send it, so it is `.refused(why: .declined)`. The memory
//! is the file's and outlives restarts, a text with no run and a lost worker; only a run a person started forgets it.

use crate::fetch_page::*;
use wb_abi::{Request, RunFile, RunJob};
use wb_core::session_run::{SessionRun, Taken, log_kind};
use wb_core::texts::{Doc, Open};
use wb_host::Place;

const START_PUSH: &str = "asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"start\"))";

/// The same text under another view title: an edit that restarts the run and changes nothing it asks.
fn titled(text: &str, title: &str) -> String {
    assert!(text.contains("/// Board"));
    text.replace("/// Board", &format!("/// {title}"))
}

/// `STARTED` pushing `pushes` at its start.
fn pushing(pushes: &[&str]) -> String {
    assert!(STARTED.contains(START_PUSH));
    STARTED
        .replace(
            "use host { Endpoint, Fetch, Fetched, Started }",
            "use host { Endpoint, Fetch, Fetched, Started, get }",
        )
        .replace(START_PUSH, &pushes.join("\n      "))
}

fn held(p: &Page) -> usize {
    count(&p.said(), "|refused declined")
}

/// The edit restarts the run, and whatever the store is asked is answered.
#[track_caller]
fn restart(p: &mut Page, text: &str, now: f64) {
    assert_eq!(p.edit(text, now), Taken::Restarted);
    p.frames(2.0);
}

#[test]
fn a_started_write_is_not_performed_again_by_an_edit_that_restarts_the_run() {
    let mut p = opened(STARTED);
    assert_eq!(p.tags(), ["start"]);
    restart(&mut p, &titled(STARTED, "Panel"), 2000.0);
    assert_eq!(p.tags(), ["start"], "performed again");
    assert_eq!(held(&p), 1, "{}", p.said());
}

#[test]
fn a_read_goes_again_beside_a_write_that_is_held() {
    let text = pushing(&[START_PUSH, "asks.push(api.get(\"/rate\", \"rate\"))"]);
    let mut p = opened(&text);
    // the read overtakes the write, which waits for the person
    assert_eq!(p.tags(), ["rate", "start"]);
    restart(&mut p, &titled(&text, "Panel"), 2000.0);
    assert_eq!(p.tags(), ["rate", "start", "rate"]);
    assert_eq!(held(&p), 1, "{}", p.said());
}

#[test]
fn a_write_the_edit_makes_different_is_new_and_goes() {
    let mut p = opened(STARTED);
    let changed = titled(STARTED, "Panel").replace("/pay", "/refund");
    restart(&mut p, &changed, 2000.0);
    assert_eq!(p.tags(), ["start", "start"]);
    assert_eq!(
        p.performed[1].1.request.get("path").and_then(|v| v.as_str()),
        Some("/refund")
    );
    assert_eq!(held(&p), 0, "{}", p.said());
}

#[test]
fn every_equal_write_is_held_until_the_person_says_yes_to_one() {
    let twice = pushing(&[START_PUSH, START_PUSH]);
    let mut p = opened(&twice);
    assert_eq!(p.performed.len(), 2);
    let thrice = pushing(&[START_PUSH, START_PUSH, START_PUSH]);
    restart(&mut p, &titled(&thrice, "Panel"), 2000.0);
    // this person says no to each, so the third is no newer than the others
    assert_eq!(p.performed.len(), 2, "{}", p.said());
    assert_eq!(held(&p), 3, "{}", p.said());
    restart(&mut p, &titled(&thrice, "Third"), 4000.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
    assert_eq!(held(&p), 3, "{}", p.said());
}

#[test]
fn a_second_and_a_third_restart_still_hold_the_write() {
    let mut p = opened(STARTED);
    for (i, title) in ["Two", "Three", "Four"].iter().enumerate() {
        restart(&mut p, &titled(STARTED, title), 2000.0 * (i + 1) as f64);
        assert_eq!(p.tags(), ["start"], "restart {title}");
        assert_eq!(held(&p), 1, "{}", p.said());
    }
}

#[test]
fn a_write_whose_outcome_is_logged_is_held_too() {
    let mut p = opened(STARTED);
    p.answer(0, done());
    assert!(p.said().contains("|done"), "{}", p.said());
    restart(&mut p, &titled(STARTED, "Panel"), 2000.0);
    assert_eq!(p.tags(), ["start"]);
    assert_eq!(held(&p), 1, "{}", p.said());
    // and by a fresh worker, which has it from the editor core
    p.trap();
    p.edit(&titled(STARTED, "Again"), 6000.0);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

#[test]
fn a_text_with_no_run_and_then_one_that_opens_it_again_still_holds_the_write() {
    let mut p = opened(STARTED);
    assert_eq!(p.edit("bench 1\n", 2000.0), Taken::NoRun);
    assert_eq!(p.edit(STARTED, 4000.0), Taken::Opened);
    p.frames(1.0);
    assert_eq!(p.tags(), ["start"]);
    assert_eq!(held(&p), 1, "{}", p.said());
}

/// The recovery covers what the old run pushed; the restart that follows it, only the tally holds.
#[test]
fn a_worker_lost_while_the_text_had_no_run_holds_the_write_of_the_edit_after() {
    let mut p = opened(STARTED);
    assert_eq!(p.edit("bench 1\n", 2000.0), Taken::NoRun);
    p.trap();
    p.edit(&titled(STARTED, "Panel"), 4000.0);
    p.frames(1.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
    assert_eq!(held(&p), 1, "{}", p.said());
}

#[test]
fn a_recovery_of_a_restarted_run_performs_nothing_it_held() {
    let mut p = opened(STARTED);
    let two = titled(STARTED, "Panel");
    restart(&mut p, &two, 2000.0);
    p.lose(&two);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
    // lost again, with a text the next worker takes after its recovery
    p.trap();
    p.edit(&titled(STARTED, "Third"), 6000.0);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

#[test]
fn a_ticks_write_held_by_a_restart_is_held_by_its_recovery_too() {
    let first = unkept(POST);
    let mut p = opened(&first);
    p.frames(2.0);
    assert_eq!(p.tags(), ["pay"]);
    let two = titled(&first, "Panel");
    restart(&mut p, &two, 2000.0);
    assert_eq!(p.tags(), ["pay"], "{}", p.said());
    p.lose(&two);
    p.frames(3.0);
    assert_eq!(p.tags(), ["pay"], "the recovered run pushes it again: {}", p.said());
    assert_eq!(count(&p.said(), "|refused declined"), 1, "{}", p.said());
}

#[test]
fn a_restarted_run_whose_log_never_arrived_is_lost_and_nothing_repeats() {
    let mut p = opened(STARTED);
    p.log_arrives = false;
    let two = titled(STARTED, "Panel");
    restart(&mut p, &two, 2000.0);
    p.log_arrives = true;
    p.lose(&two);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

#[test]
fn a_later_write_of_a_restarted_run_goes_and_is_remembered() {
    // held: the first tick's; new: every one after it
    let first = unkept(EVERY);
    let mut p = opened(&first);
    p.frames(2.0);
    let before = p.performed.len();
    assert!(before >= 2, "{:?}", p.tags());
    let two = titled(&first, "Panel");
    restart(&mut p, &two, 2000.0);
    p.frames(before as f64);
    once_each(&p);
    assert!(p.performed.len() > before, "new ticks go: {:?}", p.tags());
    p.lose(&two);
    p.frames(3.0);
    once_each(&p);
}

#[test]
fn opening_the_file_again_forgets_and_the_write_goes() {
    let mut p = opened(STARTED);
    let units: Vec<u16> = STARTED.encode_utf16().collect();
    p.core.load("app.bench", &units, 3000.0);
    let j = settled(&mut p.core, None, 4000.0);
    assert_eq!(p.take(&j), Taken::Restarted);
    p.drain();
    p.frames(1.0);
    assert_eq!(p.tags(), ["start", "start"]);
    assert_eq!(held(&p), 0, "{}", p.said());
    // and the new run's write is held as any
    restart(&mut p, &titled(STARTED, "Panel"), 8000.0);
    assert_eq!(p.tags(), ["start", "start"]);
}

fn run_job_of(f: &wb_abi::Frame) -> RunJob {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job")
}

#[test]
fn choosing_a_program_is_a_persons_run() {
    let text = STARTED.replace("pub let app = App()", "pub let app = App()\npub let other = App()");
    let mut p = Page::new();
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    let a = p.run.take(&j, None);
    assert_eq!(a.report.programs, ["app", "other"]);
    p.core.apply_report(&a.report.encode()).expect("a report");
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.loaded(Some("{}"));
    assert_eq!(p.tags(), ["start"]);
    let f = p.core.open_program("other", 3000.0).expect("a Program");
    let j = run_job_of(&f);
    assert_eq!(p.take(&j), Taken::Restarted);
    p.drain();
    p.frames(1.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}

#[test]
fn the_card_after_a_loss_is_a_persons_run_and_forgets() {
    let mut p = opened(STARTED);
    p.core.run_gave_up();
    p.trap();
    p.edit(STARTED, 2000.0);
    assert_eq!(p.tags(), ["start"], "held on the card");
    p.approve();
    p.frames(1.0);
    assert_eq!(p.tags(), ["start", "start"]);
    // the memory is that run's write: the one before the card is forgotten
    let three = pushing(&[START_PUSH, START_PUSH]);
    restart(&mut p, &titled(&three, "Panel"), 6000.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
    assert_eq!(held(&p), 2, "{}", p.said());
}

#[test]
fn approving_an_edited_endpoint_does_not_forget() {
    let mut p = opened(STARTED);
    let more = titled(STARTED, "Panel")
        .replace(
            "record State",
            "let other: Endpoint = Endpoint(origin: \"https://b.example\")\n\nrecord State",
        )
        .replace(
            START_PUSH,
            &format!("{START_PUSH}\n      asks.push(Fetch(to: other, method: .post, path: \"/pay\", tag: \"b\"))"),
        );
    let taken = p.edit(&more, 2000.0);
    assert_eq!(taken, Taken::Kept, "held on the card");
    p.approve();
    p.frames(2.0);
    assert_eq!(p.tags(), ["start", "b"], "{}", p.said());
    assert_eq!(held(&p), 1, "{}", p.said());
}

#[test]
fn another_files_write_is_not_held_back() {
    let mut p = Page::new();
    p.take(&job(1, STARTED));
    p.loaded(Some("{}"));
    assert_eq!(p.tags(), ["start"]);
    let mut other = job(2, STARTED);
    other.name = "other.bench".into();
    p.take(&other);
    p.loaded(Some("{}"));
    p.drain();
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}

fn headless(n: u32, text: &str, run: &mut SessionRun) -> Vec<u32> {
    run.take(&job(n, text), None);
    run.show_frame(0);
    while run.has_more() {
        run.continue_frame();
    }
    run.take_fetches()
}

#[test]
fn headless_holds_it_too() {
    let mut run = SessionRun::new().with_host(Place::Headless, Vec::new());
    assert_eq!(headless(1, STARTED, &mut run).len(), 1);
    assert_eq!(headless(2, &titled(STARTED, "Panel"), &mut run).len(), 0);
    let said = run.live().expect("a run").state_json();
    let said = said.get("said").and_then(|v| v.as_str()).expect("said").to_owned();
    assert_eq!(count(&said, "|failed interrupted"), 1, "{said}");
}

/// With nobody to ask, a write is held once for each time it was handed over: a third one is new.
#[test]
fn headless_holds_a_write_once_for_each_time_it_was_handed_over() {
    let mut run = SessionRun::new().with_host(Place::Headless, Vec::new());
    let twice = pushing(&[START_PUSH, START_PUSH]);
    assert_eq!(headless(1, &twice, &mut run).len(), 2);
    let thrice = pushing(&[START_PUSH, START_PUSH, START_PUSH]);
    assert_eq!(headless(2, &titled(&thrice, "Panel"), &mut run).len(), 1);
}

const ENTRY: &str = "bench 1
use workbench { Workbench }
use app { App }
let part = App()
pub let w = Workbench()
  .part(part)
  .show(.row(items: [(1, part.view.board)]))
";

fn workbench_job(n: u32, origin: &str) -> RunJob {
    let module = unkept("asks.push(api.get(\"/a\", \"a\"))")
        .replace("pub builder App", "export builder App")
        .replace("pub let app = App()\n", "")
        .replace("a.example", origin);
    let mut j = job(n, ENTRY);
    j.files = vec![RunFile {
        pkg: 0,
        path: "app/app.bench".into(),
        bytes: module.into(),
    }];
    j
}

#[test]
fn a_fresh_worker_holds_a_workbench_to_the_endpoints_it_opened_with() {
    let mut p = Page::new();
    let first = workbench_job(1, "a.example");
    let a = p.run.take(&first, None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.frames(2.0);
    let origins = p.origins();
    assert!(
        !origins.is_empty() && origins.iter().all(|o| o == "https://a.example"),
        "a workbench's part fetches as a Program does: {origins:?}"
    );
    p.trap();
    let mut j = workbench_job(2, "b.example");
    j.log = settled(&mut p.core, Some(ENTRY), 4000.0).log;
    let a = p.run.take(&j, None);
    assert_eq!(a.taken, Taken::NoRun, "held: {:?}", a.report.diags);
    p.run.show_frame(0);
    assert!(
        p.run.pane_markup().contains("https://b.example"),
        "{}",
        p.run.pane_markup()
    );
}

#[test]
fn renaming_a_workbench_part_or_port_is_no_new_write() {
    let mut p = opened(STARTED);
    restart(&mut p, &titled(STARTED, "Panel").replace("asks", "calls"), 2000.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

#[test]
fn the_tally_goes_with_a_job_only_until_a_fresh_worker_has_it() {
    let mut p = opened(STARTED);
    let written = |j: &RunJob| j.log.entries.iter().any(|e| e.kind == log_kind::WRITES);
    let first = settled(&mut p.core, Some(&titled(STARTED, "Two")), 2000.0);
    assert!(written(&first), "no worker has answered a job yet");
    let a = p.run.take(&first, None);
    p.core.apply_report(&a.report.encode()).expect("a report");
    let second = settled(&mut p.core, Some(&titled(STARTED, "Three")), 4000.0);
    assert!(!written(&second), "the worker has it");
    p.trap();
    let third = settled(&mut p.core, Some(&titled(STARTED, "Four")), 6000.0);
    assert!(written(&third), "a fresh one does not");
    // and until it answers, every job carries it
    let fourth = settled(&mut p.core, Some(&titled(STARTED, "Five")), 8000.0);
    assert!(written(&fourth));
}

#[test]
fn a_job_dropped_past_the_loss_cap_is_made_again_and_held_on_the_card() {
    let mut p = opened(STARTED);
    let queued = settled(&mut p.core, Some(&titled(STARTED, "Panel")), 2000.0);
    p.core.run_gave_up();
    p.trap();
    assert_eq!(
        p.remake(&queued),
        Taken::NoRun,
        "the edit is not lost: it waits on the card"
    );
    p.approve();
    p.frames(1.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}

/// A recovery that was itself dropped never ran, so it did not fail.
#[test]
fn a_dropped_recovery_is_made_again_and_not_held() {
    let mut p = opened(STARTED);
    let f = p.core.run_lost(1000.0).expect("a recovery");
    let queued = run_job_of(&f);
    p.trap();
    assert_eq!(p.remake(&queued), Taken::Recovered);
    p.frames(1.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

#[test]
fn what_was_handed_over_before_a_persons_open_is_forgotten_though_the_open_started_no_run() {
    let mut p = opened(STARTED);
    let units: Vec<u16> = format!("{STARTED}\nlet broken = \n").encode_utf16().collect();
    p.core.load("app.bench", &units, 3000.0);
    let j = settled(&mut p.core, None, 4000.0);
    assert_eq!(p.take(&j), Taken::Kept);
    restart(&mut p, &titled(STARTED, "Panel"), 8000.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}

/// A log of two seconds of `text`, as `record` writes it.
fn story_of(text: &str) -> Vec<u8> {
    let mut page = wb_core::headless::Page::open(with_story(text, Vec::new()));
    let b = page.run_script("wait for=2\nrecord file=r.json\n");
    let record = b
        .blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .find_map(|r| match r {
            wb_core::headless::Row::File { bytes, .. } => wb_base::parse(&String::from_utf8_lossy(bytes)).ok(),
            _ => None,
        })
        .expect("a record");
    wb_base::canonical(record.get("log").expect("a log")).into_bytes()
}

const PLAY: &str = "wb:play?log=book/story.json";

fn with_story(text: &str, story: Vec<u8>) -> Open {
    let doc = |path: &str, bytes: Vec<u8>| Doc {
        path: path.into(),
        bytes,
    };
    Open {
        program: Some(("app.bench".into(), text.into())),
        packages: Vec::new(),
        book: vec![
            doc("book/quick-start.md", format!("# Q\n\n[replay]({PLAY})\n").into_bytes()),
            doc("book/story.json", story),
        ],
    }
}

/// A book's `play` link performs nothing and asks for nothing to be sent again: what was handed over is still held.
#[test]
fn a_books_play_link_does_not_forget() {
    let text = unkept(EVERY);
    let mut p = Page::new();
    p.core.load_texts(with_story(&text, story_of(&text)), 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    let a = p.run.take(&j, None);
    p.core.apply_report(&a.report.encode()).expect("a report");
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.frames(4.0);
    let before = p.performed.len();
    assert!(before >= 3, "{:?}", p.tags());
    let node = p.core.book_link_node(PLAY).expect("the link");
    let mut ev = super::session_run_host::click(node);
    ev.kind = wb_abi::schema::event::ACTIVATE;
    let f = p.core.chrome_event(&ev, 5000.0).expect("the link");
    let job = run_job_of(&f);
    assert_eq!(p.take(&job), Taken::Recovered);
    p.drain();
    p.frames(6.0);
    once_each(&p);
    assert!(p.performed.len() > before, "a new write goes: {:?}", p.tags());
    // and a restart after it holds what both runs wrote
    let n = p.performed.len();
    restart(&mut p, &titled(&text, "Panel"), 20000.0);
    p.frames(3.0);
    once_each(&p);
    assert!(p.performed.len() >= n);
}
