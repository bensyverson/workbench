//! The check of a view's drags (the retired JS view module's check-drag.js; `[render.check]`): every record each handle
//! can send, at each target, in each phase and at a frame's corners and center, judged by type and
//! range with no build; a drag that can never send (W012); a sample above 2,000 records (W013).

use super::fixture::{FRAME, big_source, checked, checked_from, controls, shown};
use std::collections::BTreeSet;
use wb_ui::check_drag::{DRAG_RECORD_CAP, check_drags};
use wb_ui::node::Extent;

fn run(view: &str, extent: Option<&Extent>) -> wb_ui::check_drag::DragCheck {
    let c = checked();
    let v = shown(&c, view, extent);
    check_drags(&c, &v, &controls(&c), extent)
}

fn codes(r: &wb_ui::check_drag::DragCheck) -> Vec<&'static str> {
    r.findings.iter().map(|f| f.code).collect()
}

fn lines(r: &wb_ui::check_drag::DragCheck) -> Vec<String> {
    r.judged
        .iter()
        .map(|s| format!("{} {:?} {}", s.control, s.phase, s.record.json()))
        .collect()
}

#[test]
fn every_record_a_drag_can_send_is_judged_each_handle_each_target_each_phase() {
    let r = run("pair", None);
    assert!(codes(&r).is_empty(), "{:?}", r.findings);
    assert_eq!(r.total, 2 * 2 * 4, "2 handles, 2 targets, 4 phases");
    assert_eq!(r.judged.len(), 16);
    let l = lines(&r);
    assert!(
        l.contains(&r#"shift Preview {"card":2,"column":"doing","stage":"outside"}"#.to_owned()),
        "{l:#?}"
    );
    assert!(l.contains(&r#"shift Commit {"card":1,"column":"todo","stage":"cancel"}"#.to_owned()));
    assert!(l.contains(&r#"shift Preview {"card":1,"column":"todo","stage":"preview"}"#.to_owned()));
    assert!(l.contains(&r#"shift Commit {"card":2,"column":"doing","stage":"commit"}"#.to_owned()));
}

#[test]
fn a_point_drag_is_judged_at_the_frames_corners_and_center_in_the_phases_it_can_send() {
    let frame = Extent {
        min: [0.0, 0.0],
        max: [100.0, 50.0],
        y_up: false,
        fit: Default::default(),
    };
    let r = run("roll", Some(&frame));
    let slide: Vec<&_> = r.judged.iter().filter(|s| s.control == "slide").collect();
    let points: BTreeSet<String> = slide
        .iter()
        .map(|s| match s.record.get("to") {
            Some(wb_ui::controls::Field::Vec(v)) => format!("{v:?}"),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        points.into_iter().collect::<Vec<_>>(),
        [
            "[0.0, 0.0]",
            "[0.0, 50.0]",
            "[100.0, 0.0]",
            "[100.0, 50.0]",
            "[50.0, 25.0]"
        ]
    );
    let phases: BTreeSet<String> = slide
        .iter()
        .map(|s| format!("{:?}", s.record.get("phase").unwrap()))
        .collect();
    assert_eq!(
        phases.into_iter().collect::<Vec<_>>(),
        [r#"Member("cancel")"#, r#"Member("commit")"#, r#"Member("preview")"#],
        "it needs no target, so there is no outside"
    );
    assert!(codes(&r).is_empty(), "{:?}", r.findings);
}

#[test]
fn without_a_phase_field_one_commit_per_record() {
    let r = run("unphased", None);
    assert!(codes(&r).is_empty());
    assert_eq!(lines(&r), [r#"plain Commit {"card":1,"column":"todo"}"#]);
}

#[test]
fn a_drag_that_needs_a_target_where_no_over_gives_its_slot_a_value_can_never_send_w012() {
    let r = run("lonely", None);
    assert_eq!(
        codes(&r),
        ["W012"],
        "its own over is no target of it: it is skipped with the drag"
    );
    assert!(
        r.findings[0].message.contains("column") && r.findings[0].message.contains("before"),
        "{}",
        r.findings[0].message
    );
    assert!(r.findings[0].fix.contains("over"), "{}", r.findings[0].fix);
    assert!(r.judged.is_empty());
    // a drag with no slot is never W012, with or without targets
    assert!(codes(&run("pinned", None)).is_empty());
}

#[test]
fn a_point_in_a_view_with_no_frame_has_nowhere_to_point_w007() {
    let r = run("noframe", None);
    assert_eq!(codes(&r), ["W007"]);
    assert!(r.findings[0].message.contains("no frame"), "{}", r.findings[0].message);
    assert!(r.judged.is_empty());
}

#[test]
fn above_2000_records_the_check_judges_a_sample_and_says_how_many_it_did_not_w013_a_warning() {
    assert_eq!(DRAG_RECORD_CAP, 2000);
    let c = checked_from(&big_source());
    let v = shown(&c, "big", None);
    let r = check_drags(&c, &v, &controls(&c), None);
    assert_eq!(codes(&r), ["W013"]);
    assert!(r.findings[0].is_warning());
    assert_eq!(r.judged.len(), 2000);
    assert_eq!(r.total, 3200);
    let m = &r.findings[0].message;
    assert!(m.contains("3200 records") && m.contains("1200"), "{m}");
    let field =
        |name: &str| -> BTreeSet<String> { r.judged.iter().map(|s| format!("{:?}", s.record.get(name))).collect() };
    assert_eq!(field("card").len(), 40, "the sample is spread over the handles");
    assert_eq!(field("before").len(), 20, "and over the targets");
    assert_eq!(field("stage").len(), 4, "and over the phases");
}

#[test]
fn what_the_host_refuses_is_w009_one_diagnostic_for_each_control_and_reason_with_how_many_records() {
    let r = run("limits", None);
    assert_eq!(codes(&r), ["W009"]);
    let f = &r.findings[0];
    assert!(
        f.message.contains(r#""before":7"#) && f.message.contains("N012"),
        "{}",
        f.message
    );
    assert!(f.message.contains("7 more of the 16"), "{}", f.message);
    assert_eq!(r.judged.len(), 16);
}

#[test]
fn the_frame_a_point_drag_is_judged_in_is_the_one_the_view_is_shown_in() {
    let c = checked();
    let v = shown(&c, "roll", Some(&FRAME));
    let r = check_drags(&c, &v, &controls(&c), Some(&FRAME));
    let corners: BTreeSet<String> = r
        .judged
        .iter()
        .filter(|s| s.control == "stamp")
        .map(|s| format!("{:?}", s.record.get("to")))
        .collect();
    assert!(corners.contains("Some(Vec([200.0, 100.0]))"), "{corners:?}");
}
