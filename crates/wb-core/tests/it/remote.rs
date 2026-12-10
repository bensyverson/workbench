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
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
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

#[test]
fn a_settled_text_arrives_as_a_job_tagged_with_the_history_step_it_puts_in_force() {
    let mut s = opened(DOC);
    let first = job_of(&s.tick(300.0).unwrap()).unwrap();
    let at = s.step().map_or(0, |i| i.id);
    assert_eq!(first.step, at);
    s.edit(0, 0, &units("\n"), 310.0).unwrap();
    let second = job_of(&s.tick(700.0).unwrap()).unwrap();
    assert_eq!(second.step, s.step().map_or(0, |i| i.id));
    assert_ne!(second.step, first.step, "an edit is a new step");
    assert_eq!(second.base_step, first.step, "made on the step sent before it");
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
fn an_edit_stops_no_run_and_nothing_replaced_is_heard_its_late_report_is_dropped() {
    // design61, question 2: no termination for an edit (the run worker keeps its session); the stale report is dropped
    let mut s = opened(DOC);
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    let f = s.edit(0, 0, &units("\n"), 310.0).unwrap();
    assert!(
        f.requests.iter().all(|r| !matches!(r, Request::Run { .. })),
        "an edit asks nothing of the run worker"
    );
    let late = run_job(&job, None);
    assert_eq!(
        s.apply_report(&late.encode()).unwrap(),
        None,
        "a stale result never paints"
    );
    s.edit(0, 0, &units("\n"), 320.0).unwrap();
    let job2 = job_of(&s.tick(600.0).unwrap()).unwrap();
    assert_ne!(job2.job, job.job);
    assert!(job2.text.starts_with("\n\n"));
}

#[test]
fn choosing_a_function_while_a_run_is_out_runs_the_choice_and_the_first_report_is_not_heard() {
    let mut s = opened(DOC);
    let first = job_of(&s.tick(300.0).unwrap()).unwrap();
    let f = s.event(s.pane_node("fn").unwrap(), event::CHANGE, 1, 400.0);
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

fn entry(name: &str) -> wb_abi::LogEntry {
    wb_abi::LogEntry {
        stamp: 1,
        kind: 1,
        name: name.into(),
        value: "{}".into(),
    }
}

#[test]
fn the_editor_core_keeps_the_runs_log_not_its_record_and_answers_a_lost_run_with_a_recovery_job() {
    let mut s = opened(DOC);
    let first = job_of(&s.tick(300.0).unwrap()).unwrap();
    s.log_tail(wb_abi::LogTail {
        cut_to: 0,
        entries: vec![entry("a"), entry("b")],
    });
    // a tail cuts the log first (a rewind that drops), then adds
    s.log_tail(wb_abi::LogTail {
        cut_to: 1,
        entries: vec![entry("c")],
    });
    let f = s.run_lost(500.0).expect("a recovery job");
    let job = job_of(&f).expect("asked of the fresh worker");
    assert_eq!(job.kind, wb_abi::schema::job_kind::RECOVER);
    assert_eq!(job.text, DOC);
    let names: Vec<&str> = job.log.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["a", "c"]);
    assert_ne!(job.job, first.job, "a new tag: the lost job's report is never heard");
    let report = run_job(&job, None);
    assert!(
        s.apply_report(&report.encode()).unwrap().is_some(),
        "the recovery's report is the current one"
    );
}

#[test]
fn a_tail_that_does_not_read_or_cuts_past_the_log_changes_nothing() {
    let mut s = opened(DOC);
    s.log_tail(wb_abi::LogTail {
        cut_to: 0,
        entries: vec![entry("a")],
    });
    s.log_tail(wb_abi::LogTail {
        cut_to: 5,
        entries: vec![entry("z")],
    });
    let job = job_of(&s.run_lost(500.0).unwrap()).unwrap();
    assert_eq!(job.log.entries.len(), 1, "a cut past the log's end is refused");
}

#[test]
fn a_text_settled_while_a_recovery_is_out_is_sent_as_a_recovery_with_the_kept_log_and_the_new_text() {
    let mut s = opened(DOC);
    job_of(&s.tick(300.0).unwrap()).unwrap();
    s.log_tail(wb_abi::LogTail {
        cut_to: 0,
        entries: vec![entry("a"), entry("b")],
    });
    let lost = job_of(&s.run_lost(500.0).unwrap()).unwrap();
    // the user edits before the recovery is answered: the runner may drop the recovery for this job
    s.edit(0, 0, &units("\n"), 510.0).unwrap();
    let next = job_of(&s.tick(900.0).unwrap()).expect("a job");
    assert_eq!(next.kind, wb_abi::schema::job_kind::RECOVER_THEN_TEXT);
    assert_eq!(next.log.entries.len(), 2, "the kept log goes again");
    assert_eq!(next.text, format!("\n{DOC}"));
    assert_eq!(next.base_step, lost.step, "made on the step the recovery was");
    // its report is heard, and from then on a text is a plain job
    let report = RunReport {
        job: next.job,
        ..run_job(&next, None)
    };
    assert!(s.apply_report(&report.encode()).unwrap().is_some());
    s.edit(0, 0, &units("\n"), 1000.0).unwrap();
    let after = job_of(&s.tick(1400.0).unwrap()).unwrap();
    assert_eq!(after.kind, wb_abi::schema::job_kind::TEXT);
    assert!(after.log.entries.is_empty());
}

#[test]
fn a_recovery_whose_report_was_dropped_stale_does_not_keep_later_texts_recoveries() {
    let mut s = opened(DOC);
    job_of(&s.tick(300.0).unwrap()).unwrap();
    s.log_tail(wb_abi::LogTail {
        cut_to: 0,
        entries: vec![entry("a")],
    });
    let lost = job_of(&s.run_lost(500.0).unwrap()).unwrap();
    // an edit drops the recovery's report as stale; the run did recover
    s.edit(0, 0, &units("\n"), 510.0).unwrap();
    let report = RunReport {
        job: lost.job,
        ..run_job(&lost, None)
    };
    assert!(s.apply_report(&report.encode()).unwrap().is_none());
    let next = job_of(&s.tick(900.0).unwrap()).expect("a job");
    assert_eq!(next.kind, wb_abi::schema::job_kind::TEXT);
    assert!(next.log.entries.is_empty());
}

#[test]
fn a_recovery_that_failed_does_not_keep_later_texts_recoveries() {
    let mut s = opened(DOC);
    job_of(&s.tick(300.0).unwrap()).unwrap();
    s.log_tail(wb_abi::LogTail {
        cut_to: 0,
        entries: vec![entry("a")],
    });
    let lost = job_of(&s.run_lost(500.0).unwrap()).unwrap();
    assert!(s.run_failed(lost.job, "the run stopped").is_some());
    s.edit(0, 0, &units("\n"), 510.0).unwrap();
    let next = job_of(&s.tick(900.0).unwrap()).expect("a job");
    assert_eq!(next.kind, wb_abi::schema::job_kind::TEXT);
    assert!(next.log.entries.is_empty());
}

#[test]
fn a_text_settled_with_no_recovery_out_is_a_plain_job() {
    let mut s = opened(DOC);
    job_of(&s.tick(300.0).unwrap()).unwrap();
    s.edit(0, 0, &units("\n"), 310.0).unwrap();
    let next = job_of(&s.tick(700.0).unwrap()).unwrap();
    assert_eq!(next.kind, wb_abi::schema::job_kind::TEXT);
}

#[test]
fn a_deferred_report_leaves_the_job_out_and_its_own_report_is_heard_later() {
    let mut s = opened(DOC);
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    let deferred = RunReport {
        job: job.job,
        refusal: wb_abi::schema::refusal::DEFERRED,
        ..RunReport::default()
    };
    // a frame, so the page asks the run for its views (and with them for the store); the job stays out
    assert!(s.apply_report(&deferred.encode()).unwrap().is_some());
    assert!(
        s.apply_report(&run_job(&job, None).encode()).unwrap().is_some(),
        "the job is still the one out"
    );
}

#[test]
fn a_run_started_after_its_report_was_taken_is_heard_until_the_text_moves_on() {
    let mut s = opened(DOC);
    let job = job_of(&s.tick(300.0).unwrap()).unwrap();
    let report = run_job(&job, None).encode();
    assert!(s.apply_report(&report).unwrap().is_some());
    // *Run anyway* starts the run after the held text's report was taken: the run's own report, with its views
    assert!(
        s.apply_report(&report).unwrap().is_some(),
        "the same job's later report"
    );
    s.edit(0, 0, &units("\n"), 310.0).unwrap();
    assert!(
        s.apply_report(&report).unwrap().is_none(),
        "an edit has moved the text on"
    );
    let next = job_of(&s.tick(700.0).unwrap()).unwrap();
    assert!(s.apply_report(&report).unwrap().is_none(), "a newer job is out");
    assert!(s.apply_report(&run_job(&next, None).encode()).unwrap().is_some());
    assert!(s.apply_report(&report).unwrap().is_none(), "the older job's report");
}
