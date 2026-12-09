//! An input's phase (leaf 6cpPeW): a gesture's preview is a fact on its log entry, written into the record and read
//! back, and the count of what a person did filters the log by it and by T.

use crate::composed::*;
use crate::composed_rebuild::*;
use crate::rebuild::{TICK, source, start, text};
use wb_run::{Input, Later, Phase, RunLog, RunOptions, RunRecord, Seconds, committed_through};

fn ms(n: i64) -> Seconds {
    s(n, 1000)
}

fn tap(t: i64) -> Input {
    Input::event(ms(t), "stage.tap", json(r#"{"x": 0.2}"#))
}

#[test]
fn an_input_is_a_commit_unless_marked_a_preview() {
    assert_eq!(Input::param(ms(1), "a", json("1")).phase, Phase::Commit);
    assert_eq!(Input::rebuild(ms(1), "x").phase, Phase::Commit);
    assert_eq!(Input::frame(ms(1), None).phase, Phase::Commit);
    let p = Input::rebuild(ms(1), "x").with_phase(Phase::Preview);
    assert_eq!(p.phase, Phase::Preview);
    assert_eq!(Phase::parse("preview"), Some(Phase::Preview));
    assert_eq!(Phase::parse("commit"), Some(Phase::Commit));
    assert_eq!(Phase::parse("draft"), None);
}

#[test]
fn a_log_written_before_phases_loads_with_every_entry_a_commit_and_writes_back_unchanged() {
    let old = r#"{"format":"wb-run-log","inputs":[{"T":"1/1000","kind":"param","name":"a","value":1},{"T":"1/500","kind":"rebuild","name":"","value":"x"}],"program":"b","seed":7}"#;
    let log = RunLog::from_json(&json(old)).expect("an old log reads");
    assert!(log.inputs.iter().all(|i| i.phase == Phase::Commit));
    assert_eq!(
        wb_base::canonical(&log.to_json()),
        old,
        "a commit writes no phase: old bytes stay"
    );
}

#[test]
fn a_log_with_previews_round_trips() {
    let log = RunLog {
        program: "b".into(),
        seed: 3,
        inputs: vec![
            Input::param(ms(1), "a", json("1")).with_phase(Phase::Preview),
            Input::param(ms(2), "a", json("2")),
        ],
    };
    let text = wb_base::canonical(&log.to_json());
    assert!(text.contains(r#""phase":"preview""#), "{text}");
    let back = RunLog::from_json(&json(&text)).expect("reads");
    assert_eq!(back, log);
    assert_eq!(back.inputs[0].phase, Phase::Preview);
    assert_eq!(back.inputs[1].phase, Phase::Commit);
}

#[test]
fn a_phase_that_is_not_one_is_refused() {
    let bad = r#"{"T":"1/1000","kind":"param","name":"a","value":1,"phase":"draft"}"#;
    let err = Input::from_json(&json(bad), "$.i").expect_err("refused");
    assert!(err.contains("$.i.phase"), "{err}");
}

#[test]
fn a_record_with_previews_round_trips_and_an_old_record_loads_all_commits() {
    let mut run = camera_run(RunOptions::default());
    run.input(tap(1)).expect("logged");
    run.input(tap(2)).expect("logged");
    assert!(run.set_phase(1, Phase::Preview));
    assert!(!run.set_phase(9, Phase::Preview), "no such entry");
    let phases: Vec<Phase> = run.log().iter().map(|i| i.phase).collect();
    assert_eq!(phases, [Phase::Commit, Phase::Preview]);
    let text = run.record().to_text();
    let back = wb_run::WorkbenchRecord::from_json(&json(&text)).expect("reads");
    assert_eq!(back.inputs, run.log());
    assert_eq!(back.inputs[1].phase, Phase::Preview);
    let old = text.replace(r#","phase":"preview""#, "");
    assert!(!old.contains("phase"));
    let back = wb_run::WorkbenchRecord::from_json(&json(&old)).expect("reads");
    assert!(back.inputs.iter().all(|i| i.phase == Phase::Commit));
}

#[test]
fn a_single_programs_run_marks_and_reports_a_phase_too() {
    let mut run = start(&source(&text(TICK, 1, "0...100")), ms(250));
    run.input(Input::event(ms(1), "add", json(r#"{"n": 1}"#)))
        .expect("logged");
    run.input(Input::event(ms(2), "add", json(r#"{"n": 2}"#)))
        .expect("logged");
    assert!(run.set_phase(0, Phase::Preview));
    assert!(!run.set_phase(5, Phase::Preview));
    let log = run.log();
    assert_eq!(log.inputs[0].phase, Phase::Preview);
    assert_eq!(run.log_from(1)[0].phase, Phase::Commit);
    let back = RunRecord::from_json(&json(&run.record().to_text())).expect("reads");
    assert_eq!(back.log, log);
    assert_eq!(committed_through(&log.inputs, ms(2)), 1);
}

#[test]
fn the_count_filters_by_phase_and_by_t() {
    let log = vec![
        tap(1),
        tap(2).with_phase(Phase::Preview),
        tap(3).with_phase(Phase::Preview),
        tap(4),
        tap(5),
    ];
    assert_eq!(committed_through(&[], Seconds::ZERO), 0, "the open counts none");
    assert_eq!(committed_through(&log, ms(1)), 1);
    assert_eq!(
        committed_through(&log, ms(3)),
        1,
        "previews at or before T are not counted"
    );
    assert_eq!(committed_through(&log, ms(5)), 3);
    assert_eq!(committed_through(&log, ms(4)), 2);
}

#[test]
fn a_drag_of_many_previews_counts_one() {
    let mut run = camera_run(RunOptions::default());
    for t in 1..=40 {
        run.input(tap(t)).expect("logged");
        run.set_phase(run.log().len() - 1, Phase::Preview);
    }
    run.input(tap(41)).expect("logged");
    assert_eq!(committed_through(run.log(), ms(41)), 1);
}

#[test]
fn the_count_after_a_rewind_and_a_new_branch_follows_the_log_that_is_left() {
    let mut run = camera_run(RunOptions::default());
    run.input(tap(1)).expect("logged");
    run.input(tap(2)).expect("logged");
    run.set_phase(1, Phase::Preview);
    run.input(tap(3)).expect("logged");
    run.run_until(ms(10));
    assert_eq!(committed_through(run.log(), ms(10)), 2);
    // back before the preview and the commit after it: those leave the log, and so does their phase
    run.rewind(ms(1), Later::Drop);
    assert_eq!(committed_through(run.log(), run.t()), 1);
    // a new branch: a preview then a commit, the old entry's phase is not carried to the new one
    run.input(tap(5)).expect("logged");
    run.set_phase(run.log().len() - 1, Phase::Preview);
    run.input(tap(6)).expect("logged");
    let phases: Vec<Phase> = run.log().iter().map(|i| i.phase).collect();
    assert_eq!(phases, [Phase::Commit, Phase::Preview, Phase::Commit]);
    assert_eq!(committed_through(run.log(), ms(6)), 2);
    // a kept later history holds its entries' phases
    run.rewind(ms(1), Later::Keep);
    run.run_until(ms(6));
    let phases: Vec<Phase> = run.log().iter().map(|i| i.phase).collect();
    assert_eq!(phases, [Phase::Commit, Phase::Preview, Phase::Commit]);
}

#[test]
fn the_last_rebuild_takes_a_phase_whatever_was_logged_after_it() {
    let mut run = start(&source(&text(TICK, 1, "0...100")), ms(250));
    assert!(!run.set_last_rebuild_phase(Phase::Preview), "no rebuild logged yet");
    run.rebuild_now(&text(TICK, 2, "0...100")).expect("rebuilt");
    run.input(Input::event(ms(900), "add", json(r#"{"n": 1}"#)))
        .expect("logged");
    let at = run.log_len() - 2;
    assert_eq!(run.log_from(at)[0].kind, wb_run::InputKind::Rebuild);
    assert!(run.set_last_rebuild_phase(Phase::Preview));
    assert_eq!(run.log_from(at)[0].phase, Phase::Preview);
    assert_eq!(run.log_from(at + 1)[0].phase, Phase::Commit);
}

#[test]
fn a_late_phase_change_names_the_lowest_entry_it_touched_until_taken() {
    let mut run = start(&source(&text(TICK, 1, "0...100")), ms(250));
    for n in 1..=3 {
        run.input(Input::event(ms(n), "add", json(r#"{"n": 1}"#)))
            .expect("logged");
    }
    assert_eq!(run.take_phase_floor(), None, "nothing changed yet");
    assert!(run.set_phase(2, Phase::Preview));
    assert!(run.set_phase(1, Phase::Preview));
    assert!(!run.set_phase(9, Phase::Preview), "no such entry");
    assert_eq!(run.take_phase_floor(), Some(1));
    assert_eq!(run.take_phase_floor(), None, "taken once");
}

/// rev78: setting an entry to the phase it already has changes nothing a host's copy of the log would need to hear.
#[test]
fn setting_the_phase_an_entry_already_has_names_no_floor() {
    let mut run = start(&source(&text(TICK, 1, "0...100")), ms(250));
    for n in 1..=3 {
        run.input(Input::event(ms(n), "add", json(r#"{"n": 1}"#)))
            .expect("logged");
    }
    assert!(run.set_phase(0, Phase::Commit), "the entry is there");
    assert_eq!(
        run.take_phase_floor(),
        None,
        "a Commit entry put in Commit is no change"
    );
}
