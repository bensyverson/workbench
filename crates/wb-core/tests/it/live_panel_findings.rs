//! A panel that overflows only at its pane's real width is a finding of the live views (leaf KPULUy): the solver's problems at
//! the size the page reports, deduplicated, and gone when the pane is wide enough or the text changes.

use wb_abi::{MeasureAnswer, MeasureJob, Request, RunDiag};
use wb_core::live::{Live, PANEL_PROBLEM};

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

/// The prescription as a row of two long labels: a row never squeezes, so it overflows a narrow pane and fits a wide one.
fn row_text() -> String {
    let bad = LENS
        .replace(
            "col(.(gap: 2.0), [\n        field(",
            "row(.(gap: 16.0), [\n        field(",
        )
        .replace(
            "field(\"focal length\", label(if st.efl == 0 { \"none\" } else { \"{st.efl:.2}\" }, .())),",
            "label(\"focal length of the whole system\", .()),",
        )
        .replace(
            "field(\"back focus\", label(\"{st.bfl:.2}\", .())),",
            "label(\"back focus behind the last glass\", .()),",
        );
    assert_ne!(bad, LENS);
    bad
}

fn open(text: &str) -> Live {
    Live::open("lens.bench", text).expect("opens").expect("has views")
}

/// What the page says to an ask: 5.5 px a character.
fn answer_of(request: &Request) -> Vec<u8> {
    let Request::Measure { bytes, .. } = request else {
        panic!("not a measure request");
    };
    let job = MeasureJob::decode(bytes).expect("a job");
    MeasureAnswer {
        job: job.job,
        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
    }
    .encode()
}

/// Gives the pane `width` and answers every ask until the panel is drawn.
fn size(live: &mut Live, width: f64) {
    live.resize(width, 220.0);
    let mut asks = 0;
    while let Some(request) = live.take_request() {
        asks += 1;
        assert!(asks < 20, "the panel keeps waiting");
        live.measured(&answer_of(&request)).expect("a readable answer");
    }
}

fn shown(text: &str) -> Live {
    let mut live = open(text);
    let panel = live
        .views()
        .iter()
        .position(|v| v.name == "prescription")
        .expect("a panel");
    live.show(panel);
    live
}

fn problems(live: &Live) -> Vec<&RunDiag> {
    live.findings().iter().filter(|d| d.code == PANEL_PROBLEM).collect()
}

#[test]
fn a_row_wider_than_its_pane_is_a_finding_that_names_the_overflow_and_the_box() {
    let mut live = shown(&row_text());
    assert!(
        problems(&live).is_empty(),
        "nothing is solved before the pane has a size"
    );
    size(&mut live, 260.0);
    let found = problems(&live);
    assert_eq!(found.len(), 1, "{found:?}");
    let f = found[0];
    assert!(f.message.contains("prescription"), "names the panel: {}", f.message);
    assert!(f.message.contains("overflow"), "names the problem: {}", f.message);
    assert!(f.message.contains("row"), "names the box: {}", f.message);
    assert!(f.message.contains("260"), "names the pane width: {}", f.message);
    assert!(!f.tip.is_empty(), "carries the solver's fix");
    // it reaches the page as a late finding, once
    let told = live.take_late_findings().expect("the page is told");
    assert!(told.iter().any(|d| d.code == PANEL_PROBLEM));
    assert!(live.take_late_findings().is_none());
}

#[test]
fn an_overflow_is_a_note_never_a_warning_or_an_error() {
    // Ben, 2026-12-08: a crowded interface may expect overflow, so a layout finding is information unless the
    // author declared the box must fit (the next test)
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    let found = problems(&live);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, wb_abi::schema::severity::NOTE);
    assert!(
        wb_core::live::CODES
            .iter()
            .any(|c| c.code == PANEL_PROBLEM && c.severity == wb_base::Severity::Note)
    );
}

#[test]
fn an_overflow_of_a_box_the_author_sized_fit_is_a_warning_and_squeezing_a_px_box_too() {
    // Ben, 2026-12-08 (ruling 4): `.fit` and `.px(n)` say "must fit"; only those findings are warnings
    let fit = row_text().replace(
        "row(.(gap: 16.0), [\n        label(\"focal",
        "row(.(gap: 16.0, width: .fit), [\n        label(\"focal",
    );
    assert_ne!(fit, row_text(), "the fixture row is sized fit");
    let mut live = shown(&fit);
    size(&mut live, 260.0);
    let found: Vec<_> = problems(&live)
        .into_iter()
        .filter(|d| d.severity == wb_abi::schema::severity::WARNING)
        .collect();
    assert_eq!(found.len(), 1, "{:?}", problems(&live));
    assert!(found[0].message.contains("width .fit"), "{}", found[0].message);

    // a meter the author sized .px(20) is squeezed below what reads as a number
    let meter = row_text()
        .replace(
            "row(.(gap: 16.0), [\n        label(\"focal",
            "row(.(gap: 16.0), [\n        meter(0.5, 0.0, 1.0, .(width: .px(n: 20.0))),\n        label(\"focal",
        )
        .replace("label, col,", "label, meter, col,");
    assert_ne!(meter, row_text());
    let mut live = shown(&meter);
    size(&mut live, 600.0);
    let squeezed: Vec<_> = problems(&live)
        .into_iter()
        .filter(|d| d.message.contains("squeezed"))
        .collect();
    assert_eq!(squeezed.len(), 1, "{:?}", problems(&live));
    assert_eq!(squeezed[0].severity, wb_abi::schema::severity::WARNING);
}

#[test]
fn widening_the_pane_clears_it_and_the_page_is_told() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    live.take_late_findings();
    size(&mut live, 480.0);
    assert!(problems(&live).is_empty(), "{:?}", problems(&live));
    let told = live.take_late_findings().expect("the page is told it went");
    assert!(told.iter().all(|d| d.code != PANEL_PROBLEM));
}

#[test]
fn the_same_problem_at_another_narrow_width_is_one_finding_not_two() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    size(&mut live, 250.0);
    size(&mut live, 260.0);
    assert_eq!(problems(&live).len(), 1, "{:?}", problems(&live));
}

#[test]
fn a_drag_through_narrow_widths_tells_the_page_once() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    live.take_late_findings();
    let mut told = 0;
    let start = std::time::Instant::now();
    for w in (200..260).rev() {
        size(&mut live, f64::from(w));
        if live.take_late_findings().is_some() {
            told += 1;
        }
    }
    eprintln!("60 resizes took {:?}", start.elapsed());
    assert_eq!(told, 1, "the same overflow, told {told} times over a 60 px drag");
}

#[test]
fn a_pane_hidden_to_no_size_keeps_its_finding() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    assert_eq!(problems(&live).len(), 1);
    live.resize(0.0, 0.0);
    assert!(problems(&live).is_empty(), "{:?}", problems(&live));
}

#[test]
fn another_view_being_shown_keeps_the_panels_finding_while_its_pane_stands() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    let other = live
        .views()
        .iter()
        .position(|v| v.name != "prescription")
        .expect("another view");
    live.show(other);
    live.resize(300.0, 300.0);
    assert_eq!(problems(&live).len(), 1, "{:?}", problems(&live));
}

#[test]
fn an_edit_that_still_overflows_keeps_reporting_it_without_a_new_resize() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    assert_eq!(problems(&live).len(), 1);
    let edited = row_text().replace("gap: 16.0", "gap: 15.0");
    assert_ne!(edited, row_text());
    live.retext(&edited).expect("an edit the run takes");
    while let Some(request) = live.take_request() {
        live.measured(&answer_of(&request)).expect("a readable answer");
    }
    assert_eq!(problems(&live).len(), 1, "{:?}", problems(&live));
}

#[test]
fn a_text_that_no_longer_overflows_clears_it() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    assert_eq!(problems(&live).len(), 1);
    live.retext(LENS).expect("an edit the run takes");
    let panel = live
        .views()
        .iter()
        .position(|v| v.name == "prescription")
        .expect("a panel");
    live.show(panel);
    size(&mut live, 261.0);
    assert!(problems(&live).is_empty(), "{:?}", problems(&live));
}

#[test]
fn a_note_that_becomes_a_warning_under_the_same_key_tells_the_page() {
    let mut live = shown(&row_text());
    size(&mut live, 260.0);
    assert!(
        problems(&live)
            .iter()
            .all(|d| d.severity == wb_abi::schema::severity::NOTE)
    );
    live.take_late_findings();
    // the author now writes `.fit` on the row that overflows: the same kind and place, but a warning
    let fit = row_text().replace(
        "row(.(gap: 16.0), [\n        label(\"focal",
        "row(.(gap: 16.0, width: .fit), [\n        label(\"focal",
    );
    live.retext(&fit).expect("an edit the run takes");
    while let Some(request) = live.take_request() {
        live.measured(&answer_of(&request)).expect("a readable answer");
    }
    assert!(
        problems(&live)
            .iter()
            .any(|d| d.severity == wb_abi::schema::severity::WARNING),
        "{:?}",
        problems(&live)
    );
    let told = live
        .take_late_findings()
        .expect("the page is told the severity changed");
    assert!(told.iter().any(|d| d.severity == wb_abi::schema::severity::WARNING));
}
