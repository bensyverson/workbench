//! A wasm build of the seeded scenarios for `tests/wasm/replay.test.mjs`: `run()` runs one Program's
//! (`tests/seeded/mod.rs`), `run_camera()` and `run_survey()` the composed runs of the designed
//! camera and the survey (`tests/composed/mod.rs`), each with its replay, and answers the length of
//! its text at `out_ptr()`. The test compares each text with its golden in `tests/golden/`, which
//! the native tests pin, so equal text shows a seeded run and its replay give the same hashes
//! natively and in wasm.

// The exports are the module's whole interface, so they need `no_mangle`.
#![allow(unsafe_code, reason = "wasm exports for the replay check")]

use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "../tests/seeded/mod.rs"]
mod seeded;

#[path = "../tests/composed/mod.rs"]
mod composed;

static OUT: AtomicUsize = AtomicUsize::new(0);

fn answer(text: String) -> u32 {
    let text: &'static str = Box::leak(text.into_boxed_str());
    OUT.store(text.as_ptr() as usize, Ordering::Relaxed);
    text.len() as u32
}

/// Runs one Program's scenario; the text's length, its bytes at `out_ptr()`.
#[unsafe(no_mangle)]
pub extern "C" fn run() -> u32 {
    answer(seeded::run_text())
}

/// Runs the designed camera's composed scenario.
#[unsafe(no_mangle)]
pub extern "C" fn run_camera() -> u32 {
    answer(composed::camera_text())
}

/// Runs the survey's composed scenario.
#[unsafe(no_mangle)]
pub extern "C" fn run_survey() -> u32 {
    answer(composed::survey_text())
}

/// Where the last run put its text.
#[unsafe(no_mangle)]
pub extern "C" fn out_ptr() -> usize {
    OUT.load(Ordering::Relaxed)
}
