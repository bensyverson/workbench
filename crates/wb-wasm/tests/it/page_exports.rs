//! The page core's exports (version 9) and the GPU answer, called as the page calls them. Until
//! their leaves fill them the page core's answer nothing (0), so the page can already forward to
//! them; the GPU answer is read by the same rule as `live_measured`: a stub that checks its bytes.
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::{GpuAnswer, GpuOutcome};
use wb_wasm::gpu::live_gpu_answered;
use wb_wasm::page::*;
use wb_wasm::{BAD_RUN_MESSAGE, alloc};

fn put_bytes(b: &[u8]) -> (*const u8, usize) {
    let p = alloc(b.len().max(1));
    // SAFETY: `alloc` returned room for `b.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    (p, b.len())
}

#[test]
fn the_editor_cores_page_exports_answer_nothing_yet() {
    let (p, n) = put_bytes(b"k");
    assert_eq!(stored(1, wb_abi::schema::store_status::FOUND, p, n), 0);
    assert_eq!(saved(1, wb_abi::schema::save_outcome::SAVED, p, n), 0);
    assert_eq!(mark(p, n, 3, 9, 0xabcd), 0);
    assert_ne!(
        at_step(5, 2),
        0,
        "a move is followed even to a step the history lacks: the count and base keep up with the run"
    );
    assert_eq!(log_tail(p, n), 0);
    assert_eq!(run_slots(p, n), BAD_RUN_MESSAGE, "bytes that are not slots are refused");
    assert_eq!(open_file(p, n, p, n, 1), 0);
    assert_eq!(chrome_event(p, n, 1.0), 0, "bytes that are not an event");
    // filled by the session leaf (uE2G9V): a lost run worker is answered with a recovery job
    assert!(run_lost() > 0, "a frame holding the recovery job");
}

#[test]
fn mark_paints_the_range_a_step_named_when_the_hash_is_the_texts_and_ignores_it_when_not() {
    use wb_abi::schema::span_kind;
    frame_at(wb_wasm::init());
    let text = "bench 1\nfn f() -> int { return 1 }\n";
    let units: Vec<u16> = text.encode_utf16().collect();
    frame_at(load_doc("a", text));
    let (file, n) = put_bytes(b"a");
    let hash = wb_abi::text_hash(units.iter().copied());
    let at = text.find("return 1").expect("in the text") as u32;
    assert_eq!(
        mark(file, n, at, at + 8, hash ^ 1),
        0,
        "a step of an older text is ignored"
    );
    let f = frame_at(mark(file, n, at, at + 8, hash));
    assert!(
        f.spans
            .iter()
            .any(|s| s.kind == span_kind::MARK && (s.start, s.end) == (at, at + 8)),
        "{:?}",
        f.spans
    );
    let (other, n) = put_bytes(b"zzz");
    assert_eq!(mark(other, n, at, at + 8, hash), 0, "a file the page does not hold");
}

/// A `KEY_DOWN` that matched the table's entry `entry` (1-based; 1 is Cmd+Z, 3 Cmd+Shift+Z).
fn key_down(code: &str, held: u32, entry: u32) -> Vec<u8> {
    let mut out = Vec::new();
    wb_abi::Event {
        node: 0,
        target: 0,
        kind: wb_abi::schema::event::KEY_DOWN,
        mods: held,
        pointer: entry,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: code.to_owned(),
        under: vec![],
    }
    .encode(&mut out);
    out
}

/// Opens `text` as the one document `name`, through `load_texts` as the page does.
fn load_doc(name: &str, text: &str) -> i32 {
    let bytes = wb_core::texts::Open {
        book: Vec::new(),
        program: Some((name.into(), text.into())),
        packages: vec![],
    }
    .encode();
    let (p, n) = put_bytes(&bytes);
    wb_wasm::load_texts(p, n, 0.0)
}

fn frame_at(len: i32) -> wb_abi::Frame {
    assert!(len > 0, "a frame, got {len}");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let bytes = unsafe { std::slice::from_raw_parts(wb_wasm::frame_ptr(), len as usize) };
    wb_abi::Frame::decode(bytes).expect("a well-formed frame")
}

#[test]
fn chrome_event_undoes_and_redoes_on_a_matched_key_and_answers_with_the_edit_step() {
    use wb_abi::schema::mods;
    let first = frame_at(wb_wasm::init());
    assert!(first.requests.iter().any(|r| matches!(r, wb_abi::Request::Keys { .. })));
    frame_at(load_doc("a", "bench 1\n"));
    let (x, xl) = (alloc(2), 1);
    // SAFETY: as above.
    unsafe { std::ptr::copy_nonoverlapping([u16::from(b'x')].as_ptr(), x.cast::<u16>(), 1) };
    frame_at(wb_wasm::edit(8, 8, x.cast(), xl, 1.0));
    let (p, n) = put_bytes(&key_down("KeyZ", mods::META, 1));
    let undone = frame_at(chrome_event(p, n, 2.0));
    assert_eq!(undone.edit.expect("the step").del, 1);
    let (p, n) = put_bytes(&key_down("KeyZ", mods::META | mods::SHIFT, 3));
    let redone = frame_at(chrome_event(p, n, 3.0));
    assert_eq!(redone.redo_depth, 0);
    let (p, n) = put_bytes(&key_down("KeyZ", mods::META | mods::SHIFT, 3));
    assert_eq!(chrome_event(p, n, 4.0), 0, "nothing left to redo");
}

#[test]
fn stored_applies_the_saved_arrangement_the_dock_asked_for_and_a_wrong_tag_or_garbage_changes_nothing() {
    use wb_abi::schema::store_status;
    let first = frame_at(wb_wasm::init());
    let tag = first
        .requests
        .iter()
        .find_map(|r| match r {
            wb_abi::Request::StorageGet { tag, .. } => Some(*tag),
            _ => None,
        })
        .expect("the dock reads its arrangement at init");
    let known = [1, 3, 4];
    let saved = wb_core::page::default_layout(&[])
        .close_view(wb_core::page::PANE_RUN, &known)
        .serialize();
    let (p, n) = put_bytes(saved.as_bytes());
    assert_eq!(
        stored(tag + 7, store_status::FOUND, p, n),
        0,
        "another question's answer"
    );
    let (g, gn) = put_bytes(b"{not json");
    assert_eq!(
        stored(tag, store_status::FOUND, g, gn),
        0,
        "garbage is the default, which is already shown"
    );
    assert_eq!(
        stored(tag, store_status::FOUND, p, n),
        0,
        "the question was answered once"
    );
    let again = frame_at(wb_wasm::init());
    let tag = again
        .requests
        .iter()
        .find_map(|r| match r {
            wb_abi::Request::StorageGet { tag, .. } => Some(*tag),
            _ => None,
        })
        .expect("a read");
    let f = frame_at(stored(tag, store_status::FOUND, p, n));
    assert!(
        f.patches
            .iter()
            .any(|p| matches!(p, wb_abi::Patch::Move { id, parent, .. } if *id == wb_core::page::RUN_HOST && *parent == wb_core::page::STASH)),
        "the closed pane's host waits in the stash"
    );
}

#[test]
fn chrome_event_takes_a_pointer_on_the_dock() {
    let first = frame_at(wb_wasm::init());
    assert!(!first.patches.is_empty());
    let mut out = Vec::new();
    wb_abi::Event {
        node: 999_999,
        target: 999_999,
        kind: wb_abi::schema::event::POINTER_MOVE,
        mods: 0,
        pointer: 1,
        x: 1.0,
        y: 1.0,
        box_w: 10.0,
        box_h: 10.0,
        value: String::new(),
        under: vec![],
    }
    .encode(&mut out);
    let (p, n) = put_bytes(&out);
    assert_eq!(chrome_event(p, n, 1.0), 0, "a pointer on nothing the dock made");
}

#[test]
fn the_run_workers_page_exports_answer_nothing_yet() {
    assert_eq!(live_frame(1234.5), 0);
    assert_eq!(live_continue(), 0);
}

#[test]
fn a_program_the_browser_could_not_build_reaches_the_findings_list_as_a_slots_request() {
    use wb_abi::{Patch, Request, RunJob, RunReport, RunSlots};
    let fields = include_str!("../../../../examples/fields-live/fields.bench");
    let job = RunJob {
        job: 1,
        name: "fields.bench".into(),
        text: fields.into(),
        ..RunJob::default()
    };
    let (p, n) = put_bytes(&job.encode());
    let len = wb_wasm::run_job(p, n);
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let report =
        RunReport::decode(unsafe { std::slice::from_raw_parts(wb_wasm::frame_ptr(), len as usize) }).expect("a report");
    assert!(report.views.is_some_and(|v| !v.is_empty()));
    let shown = frame_at(wb_wasm::live_show(0));
    let canvas = shown
        .patches
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "canvas" => Some(*id),
            _ => None,
        })
        .expect("a canvas");
    let mut ev = Vec::new();
    wb_abi::Event {
        node: canvas,
        target: canvas,
        kind: wb_abi::schema::event::RESIZE,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 400.0,
        box_h: 300.0,
        value: String::new(),
        under: vec![],
    }
    .encode(&mut ev);
    let (p, n) = put_bytes(&ev);
    let drawn = frame_at(wb_wasm::live_event(p, n));
    let program = drawn
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuProgram { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a program to build");
    let failed = GpuAnswer {
        tag: program,
        outcome: GpuOutcome::CompileFailed("0:1: bad".into()),
    };
    let (p, n) = put_bytes(&failed.encode());
    let said = frame_at(live_gpu_answered(p, n));
    let bytes = said
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Slots { bytes } => Some(bytes.clone()),
            _ => None,
        })
        .expect("a SLOTS request");
    let slots = RunSlots::decode(&bytes).expect("slots");
    assert_eq!(slots.run.len(), 1);
    assert_eq!(slots.run[0].code, "WB002");
    // told once
    let (p, n) = put_bytes(&failed.encode());
    assert_eq!(live_gpu_answered(p, n), 0);
}

#[test]
fn a_gpu_answer_is_taken_and_bytes_that_are_not_one_are_refused() {
    let a = GpuAnswer {
        tag: 4,
        outcome: GpuOutcome::Pixels {
            width: 1,
            height: 1,
            data: vec![0.5, 0.25, 0.0, 1.0],
        },
    };
    let (p, n) = put_bytes(&a.encode());
    assert_eq!(
        live_gpu_answered(p, n),
        0,
        "taken; nothing to paint until the gpu leaf decides"
    );
    let failed = GpuAnswer {
        tag: 2,
        outcome: GpuOutcome::CompileFailed("0:1: bad".into()),
    };
    let (p, n) = put_bytes(&failed.encode());
    assert_eq!(live_gpu_answered(p, n), 0);
    let (p, n) = put_bytes(&[1, 2, 3]);
    assert_eq!(live_gpu_answered(p, n), BAD_RUN_MESSAGE);
}

#[test]
fn a_fetch_handed_over_is_taken_once() {
    frame_at(wb_wasm::init());
    let value =
        r#"{"T":"0","answers":"got","endpoints":[],"file":"a","opens":1,"request":{"method":"post"},"run":1,"tag":1}"#;
    let tail = wb_abi::LogTail {
        cut_to: 0,
        entries: vec![wb_abi::LogEntry {
            stamp: 0,
            kind: wb_core::session_run::log_kind::HANDED,
            name: "asks".into(),
            value: value.into(),
        }],
    };
    let (p, n) = put_bytes(&tail.encode());
    assert_eq!(handed(p, n), 0, "the performer may perform it");
    assert_eq!(handed(p, n), wb_wasm::code::NOTHING, "and once");
    let (junk, m) = put_bytes(b"k");
    assert_eq!(handed(junk, m), wb_wasm::code::NOTHING);
}
