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

fn width_note(width: u32) -> wb_abi::RunSlots {
    wb_abi::RunSlots {
        run: vec![wb_abi::RunDiag {
            start: 0,
            end: 0,
            severity: severity::NOTE,
            code: "WB007".into(),
            message: format!("The panel `p` has a overflow problem at {width} px"),
            tip: "Give it room.".into(),
        }],
        ..wb_abi::RunSlots::default()
    }
}

#[test]
fn a_finding_whose_message_only_changes_with_a_pane_width_is_not_told_again() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("fn one() -> int { return 1 }\n"), 0.0);
    let first = s.apply_run_slots(&width_note(500), 10.0);
    assert_eq!(lines(&first).len(), 1);
    for (i, w) in [480, 460, 430].into_iter().enumerate() {
        let f = s.apply_run_slots(&width_note(w), 20.0 + i as f64);
        assert!(lines(&f).is_empty(), "told again at {w}: {:?}", lines(&f));
    }
}

#[test]
fn typing_in_a_token_a_parse_error_names_prints_one_line_not_one_per_key() {
    let mut s = Session::new();
    s.init();
    let text = "bench 1\nfn f() -> int { return 1 }\nlet v = 1 ";
    let f = s.load("a.bench", &units(text), 0.0);
    let mut told = lines(&f).len();
    let end = text.encode_utf16().count();
    for (i, ch) in "abcdef".chars().enumerate() {
        let at = end + i;
        let f = s.edit(at, at, &units(&ch.to_string()), 1.0 + i as f64).unwrap();
        told += lines(&f).len();
    }
    assert!(told <= 1, "{told} lines for one finding");
}

#[test]
fn the_tab_count_is_errors_and_warnings_only_notes_are_listed_but_not_counted() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("bench 1\nfn one() -> int { return 1 }\n"), 0.0);
    s.apply_run_slots(&width_note(500), 10.0);
    assert!(s.diagnostics().iter().any(|e| e.code == "WB007"), "the note is listed");
    let title = &s
        .dock()
        .panes()
        .iter()
        .find(|p| p.title.starts_with("Diagnostics"))
        .unwrap()
        .title;
    assert_eq!(title, "Diagnostics", "a note is not counted");
}
