//! The split: the editor core asks for a run and never runs a program; a run worker answers
//! with a report tagged with the job, and the editor drops a report that is not current.

use wb_abi::schema::event;
use wb_abi::{Frame, Patch, Request, RunJob, RunOutcome, RunReport};
use wb_core::Session;
use wb_core::run::run_job;

const DOC: &str = "bench 1\n\
fn one() -> int { return 1 }\n\
fn pts() -> [vec2] { return [vec2(0.0, 0.0), vec2(1.0, 2.0)] }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn texts(f: &Frame) -> Vec<&str> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn timer_ms(f: &Frame) -> Option<u32> {
    f.requests.iter().find_map(|r| match r {
        Request::Timer { ms } => Some(*ms),
        _ => None,
    })
}

fn opened(doc: &str) -> Session {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load("a.bench", &units(doc), 0.0);
    s
}

fn job_of(f: &Frame) -> Option<RunJob> {
    f.requests.iter().find_map(|r| match r {
        Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
        _ => None,
    })
}

fn cancels(f: &Frame) -> usize {
    f.requests.iter().filter(|r| matches!(r, Request::CancelRun)).count()
}

#[test]
fn a_settle_asks_for_a_run_and_does_not_run_it() {
    let mut s = opened(DOC);
    let f = s.tick(300.0).expect("due");
    let job = job_of(&f).expect("a run request");
    assert_eq!(
        (job.name.as_str(), job.function.as_deref(), job.text.as_str()),
        ("a.bench", Some("one"), DOC)
    );
    assert!(!texts(&f).contains(&"1"), "the core did not run it: {:?}", texts(&f));
    assert_eq!(timer_ms(&f), None, "no timer while the run is out");
    assert!(s.tick(400.0).is_none(), "one request per settle");
}

#[test]
fn the_report_paints_the_result_and_the_findings() {
    let mut s = opened(DOC);
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    let f = s.apply_report(&run_job(&job, None).encode()).unwrap().expect("current");
    assert!(texts(&f).contains(&"1") && texts(&f).contains(&"ok"), "{:?}", texts(&f));
    let mut s = opened("bench 1\nfn one() -> int { return \"text\" }\n");
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    let f = s.apply_report(&run_job(&job, None).encode()).unwrap().unwrap();
    assert_eq!(f.diags.len(), 1, "the checker's finding, mapped onto the editor's text");
}

#[test]
fn an_edit_cancels_the_run_and_its_late_report_is_dropped() {
    let mut s = opened(DOC);
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    let f = s.edit(0, 0, &units("\n"), 310.0).unwrap();
    assert_eq!(cancels(&f), 1, "the page must stop the run worker");
    let late = run_job(&job, None);
    assert_eq!(
        s.apply_report(&late.encode()).unwrap(),
        None,
        "a stale result never paints"
    );
    let f = s.edit(0, 0, &units("\n"), 320.0).unwrap();
    assert_eq!(cancels(&f), 0, "nothing in flight now");
    let job2 = job_of(&s.tick(600.0).unwrap()).unwrap();
    assert_ne!(job2.job, job.job);
    assert!(job2.text.starts_with("\n\n"));
}

#[test]
fn choosing_a_function_while_a_run_is_out_cancels_it_and_runs_the_choice() {
    let mut s = opened(DOC);
    let first = job_of(&s.tick(300.0).unwrap()).unwrap();
    let f = s.event(wb_core::page::PICKER, event::CHANGE, 1, 400.0);
    assert_eq!(cancels(&f), 1);
    let job = job_of(&f).unwrap();
    assert_eq!(job.function.as_deref(), Some("pts"));
    assert_eq!(s.apply_report(&run_job(&first, None).encode()).unwrap(), None);
    assert!(s.apply_report(&run_job(&job, None).encode()).unwrap().is_some());
}

#[test]
fn a_failed_run_worker_is_a_stop_for_the_current_job_only() {
    let mut s = opened(DOC);
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    assert!(s.run_failed(job.job + 1, "x").is_none());
    let f = s.run_failed(job.job, "the run worker stopped").expect("current");
    assert!(texts(&f).contains(&"the run worker stopped"), "{:?}", texts(&f));
}

#[test]
fn a_report_that_is_not_a_report_is_an_error_and_changes_nothing() {
    let mut s = opened(DOC);
    s.tick(300.0);
    assert!(s.apply_report(&[1, 2, 3]).is_err());
}

#[test]
fn run_job_reports_each_outcome() {
    let job = |f: Option<&str>, t: &str| RunJob {
        job: 1,
        name: "a.bench".into(),
        function: f.map(Into::into),
        text: t.into(),
        ..RunJob::default()
    };
    assert_eq!(
        run_job(&job(Some("one"), DOC), None).outcome,
        RunOutcome::Value("1".into())
    );
    assert!(matches!(run_job(&job(None, DOC), None).outcome, RunOutcome::Idle(_)));
    let bad: RunReport = run_job(&job(Some("one"), "bench 1\nfn one() -> int { return \"t\" }\n"), None);
    assert!(matches!(bad.outcome, RunOutcome::Idle(_)) && bad.diags.len() == 1);
    assert_eq!(bad.job, 1);
}

#[test]
fn an_unreadable_report_for_the_run_out_is_a_stop_not_a_status_that_never_clears() {
    // rev56a: apply_report answered an error and left the run "out", so the status read
    // "checking..." for good and no result ever came.
    let mut s = opened(DOC);
    s.tick(300.0);
    assert!(s.apply_report(&[1, 2, 3]).is_err());
    let f = s.run_unreadable().expect("a run was out");
    assert!(texts(&f).iter().any(|t| t.contains("unreadable")), "{:?}", texts(&f));
    assert!(!texts(&f).contains(&"checking..."), "{:?}", texts(&f));
    assert!(s.run_unreadable().is_none(), "nothing is out now");
}
