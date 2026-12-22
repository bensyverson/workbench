//! The run job and report: what crosses between the editor core and the run worker. The page
//! forwards both as opaque bytes, so only Rust reads them.

use wb_abi::{LogEntry, LogTail, Request, RunDecodeError, RunDiag, RunFile, RunJob, RunOutcome, RunReport, schema};

fn job() -> RunJob {
    RunJob {
        job: 7,
        name: "a.bench".into(),
        function: Some("one".into()),
        text: "bench 1\nfn one() -> int { return 1 }\n\u{1F600}".into(),
        ..RunJob::default()
    }
}

fn busy_job() -> RunJob {
    RunJob {
        step: 12,
        base_step: 10,
        moves: 3,
        kind: schema::job_kind::RECOVER,
        files: vec![
            RunFile {
                pkg: 0,
                path: "dir/a.bench".into(),
                bytes: "bench 1\n".into(),
            },
            RunFile {
                pkg: 0,
                path: "b.bench".into(),
                bytes: Vec::new(),
            },
        ],
        log: LogTail {
            cut_to: 2,
            entries: vec![LogEntry {
                stamp: 5,
                kind: 1,
                name: "k".into(),
                value: "1".into(),
            }],
        },
        ..job()
    }
}

#[test]
fn a_job_carries_its_step_its_files_its_kind_and_the_log() {
    let j = busy_job();
    assert_eq!(RunJob::decode(&j.encode()), Ok(j));
    assert_eq!(job().kind, schema::job_kind::TEXT);
    let bytes = busy_job().encode();
    assert!(RunJob::decode(&bytes[..bytes.len() - 5]).is_err());
}

#[test]
fn a_recovery_that_takes_the_text_after_its_replay_round_trips() {
    let j = RunJob {
        kind: schema::job_kind::RECOVER_THEN_TEXT,
        ..job()
    };
    assert_eq!(RunJob::decode(&j.encode()), Ok(j));
}

#[test]
fn a_job_of_an_unknown_kind_is_refused() {
    let j = RunJob { kind: 9, ..job() };
    assert_eq!(RunJob::decode(&j.encode()), Err(RunDecodeError::Corrupt("job kind")));
}

#[test]
fn a_report_carries_its_step_and_a_refusal() {
    let r = RunReport {
        job: 4,
        diags: vec![],
        outcome: RunOutcome::Idle(String::new()),
        step: 8,
        refusal: schema::refusal::STALE_TIMELINE,
        views: None,
        view_titles: vec![],
        page: None,
        programs: Vec::new(),
    };
    assert_eq!(RunReport::decode(&r.encode()), Ok(r));
    let deferred = RunReport {
        job: 5,
        refusal: schema::refusal::DEFERRED,
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&deferred.encode()), Ok(deferred));
    let bad = RunReport {
        refusal: 9,
        ..RunReport::default()
    };
    assert_eq!(
        RunReport::decode(&bad.encode()),
        Err(RunDecodeError::Corrupt("refusal"))
    );
}

#[test]
fn a_job_names_the_program_chosen_and_a_report_lists_the_programs_it_can_open() {
    let j = RunJob {
        program: Some("epiano".into()),
        ..job()
    };
    assert_eq!(RunJob::decode(&j.encode()), Ok(j));
    let r = RunReport {
        job: 2,
        programs: vec!["epiano".into(), "bell".into()],
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&r.encode()), Ok(r));
}

#[test]
fn a_job_round_trips() {
    let j = job();
    assert_eq!(RunJob::decode(&j.encode()), Ok(j));
    let none = RunJob {
        function: None,
        ..job()
    };
    assert_eq!(RunJob::decode(&none.encode()), Ok(none));
}

#[test]
fn a_report_round_trips_every_outcome() {
    let diags = vec![RunDiag {
        start: 3,
        end: 9,
        severity: schema::severity::WARNING,
        code: "W001".into(),
        message: "unused".into(),
        tip: "remove it".into(),
    }];
    for outcome in [
        RunOutcome::Idle("nothing yet".into()),
        RunOutcome::Value("[[0,1],[2,3]]".into()),
        RunOutcome::Failed("\"nope\"".into()),
        RunOutcome::Stopped("trap budget".into()),
    ] {
        let r = RunReport {
            job: 9,
            diags: diags.clone(),
            outcome,
            ..RunReport::default()
        };
        assert_eq!(RunReport::decode(&r.encode()), Ok(r));
    }
}

#[test]
fn a_cut_or_foreign_message_is_refused_not_misread() {
    let bytes = job().encode();
    assert_eq!(RunJob::decode(&bytes[..bytes.len() - 3]), Err(RunDecodeError::Short));
    let mut other = bytes.clone();
    other[0] ^= 0xff;
    assert!(matches!(RunJob::decode(&other), Err(RunDecodeError::Version(_))));
    // A report is not a job: the kind word differs.
    let report = RunReport {
        job: 1,
        diags: vec![],
        outcome: RunOutcome::Idle(String::new()),
        ..RunReport::default()
    }
    .encode();
    assert!(RunJob::decode(&report).is_err());
    assert!(RunReport::decode(&bytes).is_err());
}

#[test]
fn bytes_after_the_message_and_words_out_of_range_are_refused() {
    // rev56a: a decoder that stops reading at the last field accepts a message that has more in it.
    let mut longer = job().encode();
    longer.push(0xAA);
    assert!(RunJob::decode(&longer).is_err(), "trailing bytes after a job");
    let report = RunReport {
        job: 1,
        diags: vec![],
        outcome: RunOutcome::Idle(String::new()),
        ..RunReport::default()
    };
    let mut longer = report.encode();
    longer.extend_from_slice(&[0, 0, 0, 0]);
    assert!(RunReport::decode(&longer).is_err(), "trailing bytes after a report");
    let bad_severity = RunReport {
        diags: vec![RunDiag {
            start: 0,
            end: 1,
            severity: 7,
            code: "E".into(),
            message: String::new(),
            tip: String::new(),
        }],
        ..report
    };
    assert!(
        RunReport::decode(&bad_severity.encode()).is_err(),
        "a severity that is not one"
    );
    // The has-function word is a flag: 0 or 1 (after version, kind, job, name length and the name).
    let mut flag = job().encode();
    let at = 16 + "a.bench".len();
    flag[at..at + 4].copy_from_slice(&2u32.to_le_bytes());
    assert!(RunJob::decode(&flag).is_err(), "a flag of 2");
    // And what must still work: the exact encodings.
    assert!(RunJob::decode(&job().encode()).is_ok());
}

#[test]
fn a_report_carries_the_views_the_run_worker_opened_and_tells_none_from_an_empty_list() {
    // `None`: the run worker did not look (the text does not check), so the editor core keeps the panes it has;
    // `Some(empty)`: it looked and the file declares no view.
    for views in [
        None,
        Some(vec![]),
        Some(vec!["cross-section".to_owned(), "controls".to_owned()]),
    ] {
        let r = RunReport {
            job: 3,
            views,
            ..RunReport::default()
        };
        assert_eq!(RunReport::decode(&r.encode()), Ok(r));
    }
}

#[test]
fn a_report_carries_each_views_tab_title_beside_its_name() {
    let r = RunReport {
        job: 3,
        views: Some(vec!["stage.view.floor".to_owned(), ".controls".to_owned()]),
        view_titles: vec!["Floor \u{b7} stage".to_owned(), "Controls".to_owned()],
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&r.encode()), Ok(r));
    // a report that names no titles decodes to none
    let none = RunReport {
        views: Some(vec!["a".to_owned()]),
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&none.encode()).map(|r| r.view_titles), Ok(vec![]));
}

#[test]
fn more_titles_than_views_are_refused() {
    let r = RunReport {
        views: Some(vec!["a".to_owned()]),
        view_titles: vec!["A".to_owned(), "B".to_owned()],
        ..RunReport::default()
    };
    assert!(RunReport::decode(&r.encode()).is_err());
}

#[test]
fn a_views_flag_that_is_neither_none_nor_some_is_refused() {
    let mut bytes = RunReport::default().encode();
    // the flag is followed by the count, the title count and the page's flag
    let n = bytes.len();
    bytes[n - 16..n - 12].copy_from_slice(&7u32.to_le_bytes());
    assert!(RunReport::decode(&bytes).is_err());
}

#[test]
fn the_frame_carries_a_run_request() {
    let f = wb_abi::Frame {
        requests: vec![Request::Run {
            job: 7,
            worker: 1,
            bytes: job().encode(),
        }],
        ..Default::default()
    };
    let mut out = Vec::new();
    f.encode(&mut out);
    assert_eq!(wb_abi::Frame::decode(&out), Ok(f));
}

#[test]
fn the_frame_carries_the_devices_the_page_should_listen_to() {
    let f = wb_abi::Frame {
        requests: vec![Request::Devices {
            gamepad: true,
            midi: false,
        }],
        ..Default::default()
    };
    let mut out = Vec::new();
    f.encode(&mut out);
    assert_eq!(wb_abi::Frame::decode(&out), Ok(f));
}

#[test]
fn a_report_or_frame_of_version_16_is_refused_not_misparsed() {
    // Version 17 added the frame's commits to its header (`COMMITS_OFF`, `COMMITS_LEN`), so a version-16 frame would read
    // its tables shifted.
    assert_eq!(schema::VERSION, 18);
    let report = RunReport {
        job: 1,
        outcome: RunOutcome::Idle(String::new()),
        ..RunReport::default()
    };
    let mut old = report.encode();
    old[..4].copy_from_slice(&16u32.to_le_bytes());
    assert_eq!(RunReport::decode(&old), Err(RunDecodeError::Version(16)));
    assert_eq!(RunReport::decode(&report.encode()), Ok(report));
    let mut frame = Vec::new();
    wb_abi::Frame::default().encode(&mut frame);
    frame[..4].copy_from_slice(&16u32.to_le_bytes());
    assert_eq!(wb_abi::Frame::decode(&frame), Err(wb_abi::DecodeError::Version(16)));
}

#[test]
fn a_note_diag_survives_a_slots_and_a_report_round_trip() {
    let note = RunDiag {
        start: 0,
        end: 0,
        severity: schema::severity::NOTE,
        code: "WB007".into(),
        message: "m".into(),
        tip: String::new(),
    };
    let slots = wb_abi::RunSlots {
        run: vec![note.clone()],
        ..Default::default()
    };
    assert_eq!(wb_abi::RunSlots::decode(&slots.encode()), Ok(slots));
    let report = RunReport {
        job: 1,
        diags: vec![note],
        outcome: RunOutcome::Idle(String::new()),
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&report.encode()), Ok(report));
}

#[test]
fn a_job_carries_a_package_file_that_is_not_text_byte_for_byte() {
    // a PNG signature and a byte (0xFF) no UTF-8 text holds
    let png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0xFF, 0x00, 0xC3];
    assert!(std::str::from_utf8(&png).is_err());
    let j = RunJob {
        files: vec![
            RunFile {
                pkg: 1,
                path: "pic/cat.png".into(),
                bytes: png.clone(),
            },
            RunFile {
                pkg: 1,
                path: "pic/a.bench".into(),
                bytes: "bench 1\n".into(),
            },
        ],
        ..job()
    };
    let back = RunJob::decode(&j.encode()).expect("a job");
    assert_eq!(back.files[0].bytes, png);
    assert_eq!(back.files[0].text(), None, "bytes that are not UTF-8 are no text");
    assert_eq!(back.files[1].text(), Some("bench 1\n"));
    assert_eq!(back, j);
}
