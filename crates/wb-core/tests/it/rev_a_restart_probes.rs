//! Review probes for 7sW4n5 (reviewer s-rev-a). Each states what must hold.

use crate::fetch_page::*;
use wb_abi::{Request, RunJob};
use wb_core::session_run::Taken;

fn titled(text: &str) -> String {
    text.replace("/// Board", "/// Panel")
}

/// A job made while the old worker still ran, taken by the worker that replaces it (web/runner.js keeps `next` over a
/// `replace()`): its tally is older than the writes the old worker handed over meanwhile.
#[test]
fn a_job_made_before_a_loss_repeats_the_writes_handed_after_it() {
    let first = unkept(EVERY);
    let mut p = opened(&first);
    p.frames(1.0);
    let queued = settled(&mut p.core, Some(&titled(&first)), 2000.0);
    p.frames(2.0);
    let before = p.tags();
    p.trap();
    p.remake(&queued);
    p.loaded(Some("{}"));
    p.drain();
    p.frames(4.0);
    eprintln!("before {before:?} after {:?}", p.tags());
    once_each(&p);
}

/// A recovery with no usable log takes the OLDEST remembered run's number, so that run's writes are not "earlier".
#[test]
fn a_logless_recovery_takes_the_oldest_runs_number_and_repeats_its_write() {
    let pay = "asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))";
    let one = unkept(&format!("st.n = st.n + 1\n    if st.n == 1 {{ {pay} }}"));
    let two = titled(&unkept(&format!(
        "st.n = st.n + 1\n    if st.n == 1 {{ asks.push(Fetch(to: api, method: .post, path: \"/b\", tag: \"b\")) }}\n    if st.n == 4 {{ {pay} }}"
    )));
    let mut p = opened(&one);
    p.frames(1.5);
    assert_eq!(p.tags(), ["pay"]);
    p.log_arrives = false;
    assert_eq!(p.edit(&two, 2000.0), Taken::Restarted);
    p.frames(1.5);
    p.log_arrives = true;
    assert_eq!(p.tags(), ["pay", "b"], "{}", p.said());
    p.lose(&two);
    p.frames(6.0);
    once_each(&p);
}

/// The person opens the file again and the worker is lost before it takes the job: the recovery job carries the new
/// `opens`, so the old run is recovered as if it were the person's new one, and no new run ever starts.
#[test]
fn a_reopen_under_a_lost_worker_starts_no_run() {
    let mut p = opened(STARTED);
    let units: Vec<u16> = STARTED.encode_utf16().collect();
    p.core.load("app.bench", &units, 3000.0);
    let _lost = settled(&mut p.core, None, 4000.0);
    // the person's new run starts in place of the recovery of the old one
    let f = p.core.run_lost(4500.0).expect("a recovery");
    let recovery = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job");
    p.run = worker(&p.denied);
    assert_eq!(p.take(&recovery), Taken::Opened);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start", "start"], "{}", p.said());
}

/// The person opens a text that does not check: no run starts, the old one keeps writing, and the core (at a later
/// `opens`) does not tally those writes. The edit that mends the text then starts a run that repeats them.
#[test]
fn writes_after_a_reopen_that_started_no_run_are_repeated_by_an_edit() {
    let first = unkept(EVERY);
    let mut p = opened(&first);
    p.frames(1.0);
    let units: Vec<u16> = format!("{first}\nlet broken = \n").encode_utf16().collect();
    p.core.load("app.bench", &units, 3000.0);
    let j = settled(&mut p.core, None, 4000.0);
    assert_eq!(p.take(&j), Taken::Kept);
    let at_open = p.performed.len();
    p.frames(2.0);
    let since: Vec<String> = p.tags().split_off(at_open);
    assert!(!since.is_empty(), "the old run keeps writing");
    p.edit(&titled(&first), 8000.0);
    p.frames(4.0);
    for tag in &since {
        let n = p.tags().iter().filter(|t| *t == tag).count();
        assert_eq!(n, 1, "{tag} of {since:?}: {:?}", p.tags());
    }
}

/// Older than these commits: after a recovery that opens no run, *Run anyway* is turned back into the held job, so the
/// card never lets go.
#[test]
fn the_card_after_a_failed_recovery_never_lets_go() {
    let mut p = Page::new();
    let units: Vec<u16> = STARTED.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.log_arrives = false;
    p.take(&j);
    p.loaded(Some("{}"));
    p.log_arrives = true;
    assert_eq!(p.tags(), ["start"]);
    let _broken = settled(&mut p.core, Some("bench 1\nlet broken = \n"), 2000.0);
    let f = p.core.run_lost(3000.0).expect("a recovery");
    let recovery = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job");
    p.run = worker(&p.denied);
    // the page hands the core the report, so the next text is a plain one
    let answer = p.run.take(&recovery, None);
    assert_eq!(answer.taken, Taken::NoRun);
    p.core.apply_report(&answer.report.encode()).expect("a report");
    assert_eq!(p.edit(STARTED, 4000.0), Taken::NoRun, "held on the card");
    p.approve();
    p.frames(2.0);
    assert!(
        p.run.live().is_some(),
        "the press starts no run: {}",
        p.run.pane_markup()
    );
}
