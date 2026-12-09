//! The exports called natively with real pointers: the same functions the wasm exports, driven
//! the way the page drives them (write into `alloc`ed memory, read the frame at `frame_ptr`).
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::{Frame, Patch, Request};
use wb_wasm::*;

fn put(s: &str) -> (*mut u8, usize) {
    let units: Vec<u16> = s.encode_utf16().collect();
    let p = alloc(units.len() * 2);
    // SAFETY: `alloc` returned room for `units.len()` u16 units, aligned for u16.
    unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), p.cast::<u16>(), units.len()) };
    (p, units.len())
}

fn frame(len: i32) -> Frame {
    assert!(len > 0, "a frame, got {len}");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let bytes = unsafe { std::slice::from_raw_parts(frame_ptr(), len as usize) };
    Frame::decode(bytes).expect("a well-formed frame")
}

fn open(doc: &str) -> Frame {
    frame(init());
    // opened through `load_texts`, as the page opens every file
    let bytes = wb_core::texts::Open {
        book: Vec::new(),
        program: Some(("a.bench".into(), doc.into())),
        packages: vec![],
    }
    .encode();
    let p = alloc(bytes.len());
    // SAFETY: `alloc` returned room for `bytes.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len()) };
    let f = frame(load_texts(p, bytes.len(), 0.0));
    // SAFETY: the pair came from `alloc` above.
    unsafe { dealloc(p, bytes.len()) };
    f
}

#[test]
fn init_load_edit_and_tick_walk_the_page_through_a_session() {
    let f = open("bench 1\nfn one() -> int { return 1 }\n");
    assert_eq!(f.window.text.len(), 37);
    assert!(f.requests.iter().any(|r| matches!(r, Request::Timer { ms: 250 })));
    let (p, n) = put("x");
    let e = frame(edit(8, 8, p.cast(), n, 1.0));
    assert_eq!(e.text_len, 38);
    let s = frame(tick(1000.0));
    assert!(
        s.patches
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } if text == "findings" || text.contains("finding")))
    );
    assert_eq!(tick(5000.0), 0, "nothing is due once settled");
}

#[test]
fn refusals_and_nothing_to_undo_are_codes_not_frames() {
    open("bench 1\n// \u{1F600}\n");
    let (p, n) = put("x");
    assert_eq!(edit(12, 12, p.cast(), n, 1.0), code::REFUSED_RANGE);
    assert_eq!(undo(2.0), code::NOTHING);
    assert_eq!(redo(2.0), code::NOTHING);
}

#[test]
fn the_text_check_reads_back_utf16_at_the_frame_pointer() {
    open("bench 1\n// h\u{e9} \u{1F600}\n");
    let units = text_units() as usize;
    // SAFETY: `text_units` wrote `units` u16 values (little-endian bytes) at `frame_ptr()`.
    let bytes = unsafe { std::slice::from_raw_parts(frame_ptr(), units * 2) };
    let got: Vec<u16> = bytes.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    assert_eq!(String::from_utf16(&got).unwrap(), "bench 1\n// h\u{e9} \u{1F600}\n");
}

#[test]
fn bundle_asks_the_page_for_a_download_of_the_single_file() {
    open("bench 1\nfn one() -> int { return 1 }\n");
    let wasm = [0u8, 97, 115, 109];
    let p = alloc(wasm.len());
    // SAFETY: `alloc` returned room for 4 bytes.
    unsafe { std::ptr::copy_nonoverlapping(wasm.as_ptr(), p, wasm.len()) };
    let f = frame(bundle(p, wasm.len()));
    assert!(
        f.requests
            .iter()
            .any(|r| matches!(r, Request::Download { name, .. } if name == "a.html"))
    );
}

#[test]
fn the_panic_notice_comes_back_in_the_frame() {
    open("bench 1\n");
    let m = b"it broke";
    let p = alloc(m.len());
    // SAFETY: `alloc` returned room for the message bytes.
    unsafe { std::ptr::copy_nonoverlapping(m.as_ptr(), p, m.len()) };
    assert_eq!(frame(panic_notice(p, m.len())).panic.as_deref(), Some("it broke"));
}

#[test]
fn the_stopped_notice_comes_back_in_the_frame() {
    open("bench 1\n");
    let m = b"it broke again";
    let p = alloc(m.len());
    // SAFETY: `alloc` returned room for the message bytes.
    unsafe { std::ptr::copy_nonoverlapping(m.as_ptr(), p, m.len()) };
    assert_eq!(
        frame(stopped_notice(p, m.len())).panic.as_deref(),
        Some("it broke again")
    );
}

fn put_bytes(b: &[u8]) -> (*mut u8, usize) {
    let p = alloc(b.len());
    // SAFETY: `alloc` returned room for `b.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    (p, b.len())
}

fn answer_bytes(len: i32) -> Vec<u8> {
    assert!(len > 0, "an answer, got {len}");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    unsafe { std::slice::from_raw_parts(frame_ptr(), len as usize) }.to_vec()
}

#[test]
fn run_job_answers_a_report_and_refuses_bytes_that_are_not_a_job() {
    let job = wb_abi::RunJob {
        job: 3,
        name: "a.bench".into(),
        function: Some("one".into()),
        text: "bench 1\nfn one() -> int { return 1 }\n".into(),
        ..wb_abi::RunJob::default()
    };
    let (p, n) = put_bytes(&job.encode());
    let report = wb_abi::RunReport::decode(&answer_bytes(run_job(p, n))).expect("a report");
    assert_eq!(report.job, 3);
    assert_eq!(report.outcome, wb_abi::RunOutcome::Value("1".into()));
    let (p, n) = put_bytes(&[1, 2, 3]);
    assert_eq!(run_job(p, n), BAD_RUN_MESSAGE);
}

#[test]
fn views_that_cannot_open_show_the_pages_own_code_in_the_report() {
    let strip = include_str!("../../../../web/test/fixtures/strip.bench");
    let bad = strip.replace("return .demand", "return .tick(seconds: 0.0)");
    assert_ne!(bad, strip);
    let codes = |text: &str| {
        let job = wb_abi::RunJob {
            job: 1,
            name: "a.bench".into(),
            function: None,
            text: text.into(),
            ..wb_abi::RunJob::default()
        };
        let (p, n) = put_bytes(&job.encode());
        let report = wb_abi::RunReport::decode(&answer_bytes(run_job(p, n))).expect("a report");
        report.diags.into_iter().map(|d| d.code).collect::<Vec<_>>()
    };
    assert!(
        codes(&bad).iter().any(|c| c == wb_core::live::OPEN_FAILED),
        "{:?}",
        codes(&bad)
    );
    assert!(codes(strip).is_empty(), "a file whose views open says nothing");
}

#[test]
fn the_report_names_the_views_the_file_declares_and_says_so_when_it_has_none_or_does_not_check() {
    let strip = include_str!("../../../../web/test/fixtures/strip.bench");
    let views = |text: &str| {
        let job = wb_abi::RunJob {
            job: 1,
            name: "a.bench".into(),
            function: None,
            text: text.into(),
            ..wb_abi::RunJob::default()
        };
        let (p, n) = put_bytes(&job.encode());
        wb_abi::RunReport::decode(&answer_bytes(run_job(p, n)))
            .expect("a report")
            .views
    };
    let named = views(strip).expect("the file was looked at");
    assert!(!named.is_empty(), "the strip declares views: {named:?}");
    assert_eq!(
        views("bench 1\nfn one() -> int { return 1 }\n"),
        Some(vec![]),
        "no view is an empty list"
    );
    assert_eq!(
        views("bench 1\nfn n( {"),
        None,
        "a text that does not check keeps the panes as they are"
    );
    let bad = strip.replace("return .demand", "return .tick(seconds: 0.0)");
    assert_eq!(
        views(&bad),
        None,
        "views that would not open keep the panes as they are"
    );
}

#[test]
fn a_report_nothing_waits_for_is_dropped_and_garbage_is_refused() {
    open("bench 1\nfn one() -> int { return 1 }\n");
    let report = wb_abi::RunReport {
        job: 99,
        diags: vec![],
        outcome: wb_abi::RunOutcome::Idle(String::new()),
        ..wb_abi::RunReport::default()
    };
    let (p, n) = put_bytes(&report.encode());
    assert_eq!(apply_report(p, n), 0, "no run was asked for, so nothing paints");
    let (p, n) = put_bytes(&[9, 9]);
    assert_eq!(apply_report(p, n), BAD_RUN_MESSAGE);
    let (p, n) = put_bytes(b"late");
    assert_eq!(run_failed(99, p, n), 0);
}
