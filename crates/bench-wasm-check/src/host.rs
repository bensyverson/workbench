//! The check cdylib's exports (wasm only).
#![allow(unsafe_code, reason = "raw wasm exports: the test hands over text by pointer")]

use crate::case::{OneFile, case};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_base::parse;

pub use wb_wasm::compiled::{WasmBackend, rt_beat, rt_blob_copy, rt_blob_size, rt_chunk};

thread_local! {
    static CLI_COMPILER: &'static RefCell<Compiler> = Box::leak(Box::new(RefCell::new(WasmBackend::compiler())));
}

/// `wb <args>` on a request of NUL-ended arguments then the file's text: the answer is
/// `<exit code>\n<stderr>\n<stdout>`, its length returned.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_cli(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let mut parts: Vec<String> = String::from_utf8_lossy(bytes).split('\0').map(str::to_string).collect();
    let file = parts.pop().unwrap_or_default();
    let host = OneFile(file, CLI_COMPILER.with(|c| *c));
    let out = wb_commands::run_cli(&parts, &host);
    let code = match out.exit {
        wb_commands::Exit::Ok => 0,
        e => e as i32,
    };
    answer(format!("{code}\n{}\n{}", out.stderr.replace('\n', "\\n"), out.stdout))
}

thread_local! {
    static OUT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Memory for the test to write a request into.
#[unsafe(no_mangle)]
pub extern "C" fn check_alloc(bytes: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(bytes.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Where the last answer is.
#[unsafe(no_mangle)]
pub extern "C" fn check_out() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

fn answer(s: String) -> usize {
    OUT.with(|o| {
        *o.borrow_mut() = s;
        o.borrow().len()
    })
}

/// Runs one request; the answer's length (its text at `check_out`).
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_case(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) => case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// A resident session on a Program's hooks, held to bench-eval (`session.rs`): the answer is `ok
/// ...`, `trap ...` or `DIFF ...`.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_session(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) if req.get("twin").is_some() => crate::session::twin_case(&req),
        Some(req) if req.get("interleave").is_some() => crate::session::interleave_case(&req),
        Some(req) => crate::session::session_case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// wb-run's parity bar on a scripted run (`run_parity.rs`): the answer is `ok stopped=<n>`, the
/// seeded text or `DIFF ...`.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_parity(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) => crate::run_parity::parity_case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// The `memory` trap under a limit, held to the LIR interpreter (`memory.rs`): the answer is `ok
/// need=<n> traps=<n>` or `DIFF ...`.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_memory(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) => crate::memory::memory_case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// The cache's counters as text: hits, misses, evicted, cached.
#[unsafe(no_mangle)]
pub extern "C" fn check_stats() -> usize {
    answer(crate::case::stats_text())
}
