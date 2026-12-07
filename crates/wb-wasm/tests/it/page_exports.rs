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
    assert_eq!(at_step(5, 2), 0);
    assert_eq!(log_tail(p, n), 0);
    assert_eq!(run_slots(p, n), 0);
    assert_eq!(open_file(p, n, p, n), 0);
    assert_eq!(chrome_event(p, n), 0);
    assert_eq!(run_lost(), 0);
}

#[test]
fn the_run_workers_page_exports_answer_nothing_yet() {
    assert_eq!(live_frame(1234.5), 0);
    assert_eq!(live_continue(), 0);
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
