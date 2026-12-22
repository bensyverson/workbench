//! Review probes for the restart write tally.

use crate::fetch_page::*;
use wb_abi::{Frame, Request, RunJob};
use wb_core::session_run::Taken;

fn run_job_of(f: &Frame) -> RunJob {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a job")
}

fn titled(text: &str, title: &str) -> String {
    text.replace("/// Board", &format!("/// {title}"))
}

/// web/runner.js keeps the newest job in `next` while one is out, and posts it to the fresh worker after a trap. Its
/// tally was taken when it was made.
#[test]
fn a_job_made_before_a_write_was_handed_over_repeats_it_in_a_fresh_worker() {
    let first = unkept(EVERY);
    let mut p = opened(&first);
    p.frames(2.0);
    let queued = settled(&mut p.core, Some(&titled(&first, "Panel")), 2000.0);
    // the old worker serves frames queued ahead of the job it then traps on
    p.frames(2.0);
    let before = p.tags();
    p.trap();
    p.remake(&queued);
    p.frames(before.len() as f64 + 1.0);
    once_each(&p);
}

#[test]
fn renaming_the_request_port_repeats_a_write() {
    let mut p = opened(STARTED);
    let renamed = titled(STARTED, "Panel").replace("asks", "calls");
    let taken = p.edit(&renamed, 2000.0);
    p.frames(2.0);
    assert_eq!(taken, Taken::Restarted);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}

/// The person opens the file again; the worker is lost before it takes that job. The fresh worker starts the person's
/// run in place of recovering the old one, and a later edit's restart holds what that run wrote.
#[test]
fn a_reopen_swallowed_by_a_recovery_lets_a_later_edit_repeat() {
    let mut p = opened(STARTED);
    let units: Vec<u16> = STARTED.encode_utf16().collect();
    p.core.load("app.bench", &units, 2000.0);
    let _never_taken = settled(&mut p.core, None, 3000.0);
    let frame = p.core.run_lost(3500.0).expect("a recovery");
    let recovery = run_job_of(&frame);
    p.run = worker(&p.denied);
    assert_eq!(p.take(&recovery), Taken::Opened);
    p.drain();
    p.frames(2.0);
    assert_eq!(p.tags(), ["start", "start"], "the person's run: {}", p.said());
    let taken = p.edit(&titled(STARTED, "Panel"), 6000.0);
    p.frames(2.0);
    eprintln!("edit after the swallowed reopen: {taken:?} {}", p.said());
    assert_eq!(p.tags(), ["start", "start"], "{taken:?}: {}", p.said());
}

/// Sound: a write with headers and a body keys the same in the editor core as in the worker.
#[test]
fn a_write_with_a_body_and_headers_is_held_by_a_fresh_worker() {
    let text = STARTED.replace(
        "tag: \"start\"))",
        "tag: \"start\", headers: [Header(name: \"x-a\", value: \"é\\\"\\\\\")], body: Bytes(count: 5)))",
    );
    let text = text.replace("Fetched, Started }", "Fetched, Header, Started }");
    let mut p = Page::new();
    let a = p.run.take(&job(9, &text), None);
    assert!(a.report.diags.iter().all(|d| d.severity != 0), "{:?}", a.report.diags);
    let mut p = opened(&text);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
    assert_eq!(p.edit("bench 1\n", 2000.0), Taken::NoRun);
    p.trap();
    p.edit(&text, 4000.0);
    p.frames(1.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
}
