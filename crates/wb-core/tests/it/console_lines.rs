//! Each Diagnostics row is also told to the page as one text line for its console (leaf OTFyKs), once when it appears,
//! so a harness that reads a console sees the findings without reading the DOM.

use wb_abi::schema::severity;
use wb_abi::{Frame, Request};
use wb_core::Session;

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The console requests of a frame, as (severity word, line).
fn lines(f: &Frame) -> Vec<(u32, String)> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::Console { severity, line } => Some((*severity, line.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_row_is_one_line_of_file_place_code_severity_and_message() {
    let mut s = Session::new();
    s.init();
    let f = s.load("a.bench", &units("fn one() -> int { return 1 }\n"), 0.0);
    assert_eq!(
        lines(&f),
        vec![(
            severity::ERROR,
            "a.bench 1:1 E005 error: The first line of every file is `bench 1`. Add `bench 1` as the first line."
                .to_owned()
        )]
    );
}

#[test]
fn a_row_is_told_once_not_on_every_frame() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("fn one() -> int { return 1 }\n"), 0.0);
    for now in [50.0, 400.0, 900.0, 5000.0] {
        if let Some(f) = s.tick(now) {
            assert!(lines(&f).is_empty(), "told again at {now}: {:?}", lines(&f));
        }
    }
}

#[test]
fn nothing_is_told_before_a_document_or_for_a_clean_one() {
    let mut s = Session::new();
    assert!(lines(&s.init()).is_empty());
    let f = s.load("a.bench", &units("bench 1\nfn one() -> int { return 1 }\n"), 0.0);
    assert!(lines(&f).is_empty(), "{:?}", lines(&f));
}

#[test]
fn a_late_note_is_told_as_a_note_and_the_rows_already_told_are_not() {
    let mut s = Session::new();
    s.init();
    let first = s.load("a.bench", &units("fn one() -> int { return 1 }\n"), 0.0);
    assert_eq!(lines(&first).len(), 1);
    let slots = wb_abi::RunSlots {
        run: vec![wb_abi::RunDiag {
            start: 0,
            end: 0,
            severity: severity::NOTE,
            code: "WB007".into(),
            message: "The panel `p` has a overflow problem".into(),
            tip: "Give it room.".into(),
        }],
        ..wb_abi::RunSlots::default()
    };
    let f = s.apply_run_slots(&slots, 10.0);
    assert_eq!(
        lines(&f),
        vec![(
            severity::NOTE,
            "a.bench 1:1 WB007 note: The panel `p` has a overflow problem Give it room.".to_owned()
        )]
    );
}
