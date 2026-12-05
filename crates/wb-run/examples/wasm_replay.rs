//! A wasm build of the seeded scenario (`tests/seeded/mod.rs`) for `tests/wasm/replay.test.mjs`:
//! `run()` runs it, replay included, and answers the length of its text at `out_ptr()`. The test
//! compares the text with `tests/golden/seeded.txt`, which the native test pins, so equal text
//! shows a seeded run and its replay give the same hashes natively and in wasm.

// The exports are the module's whole interface, so they need `no_mangle`.
#![allow(unsafe_code, reason = "wasm exports for the replay check")]

use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "../tests/seeded/mod.rs"]
mod seeded;

static OUT: AtomicUsize = AtomicUsize::new(0);

/// Runs the scenario; the text's length, its bytes at `out_ptr()`.
#[unsafe(no_mangle)]
pub extern "C" fn run() -> u32 {
    let text: &'static str = Box::leak(seeded::run_text().into_boxed_str());
    OUT.store(text.as_ptr() as usize, Ordering::Relaxed);
    text.len() as u32
}

/// Where the last `run()` put its text.
#[unsafe(no_mangle)]
pub extern "C" fn out_ptr() -> usize {
    OUT.load(Ordering::Relaxed)
}
