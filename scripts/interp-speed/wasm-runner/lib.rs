//! `wb bench run` inside wasm: the page-side twin of the native `wb` binary, for timing the two
//! interpreters as the browser would run them. The caller writes one buffer (the command line's
//! arguments and the one file's text, each ended by a NUL) and calls `run`; the answer is stdout
//! at `out_ptr()`, or stderr when the result is negative.

use std::cell::RefCell;
use wb_commands::{Host, run_cli};

struct OneFile(String);

impl wb_commands::Host for OneFile {
    fn read_entry(&self, _path: &str) -> Result<String, String> {
        Ok(self.0.clone())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        Err(format!("{path}: no files here"))
    }
    fn write_file(&self, path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(format!("{path}: no files here"))
    }
}

impl bench_check::SourceProvider for OneFile {
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
}

thread_local! {
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Memory for the caller to write the request into (never freed: one per call is fine here).
#[unsafe(no_mangle)]
pub extern "C" fn alloc(bytes: usize) -> *mut u8 {
    let mut v = vec![0u8; bytes];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[unsafe(no_mangle)]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

/// Runs `wb <args>` on the request at `ptr`: NUL-ended arguments, then the file's text last. The
/// answer's length, negated when the command failed (its stderr is the answer then).
#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn run(ptr: *const u8, len: usize) -> i64 {
    // SAFETY: the caller wrote `len` bytes at `ptr` from `alloc`.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let text = String::from_utf8_lossy(bytes).into_owned();
    let mut parts: Vec<String> = text.split('\0').map(str::to_string).collect();
    let file = parts.pop().unwrap_or_default();
    let host = OneFile(file);
    let out = run_cli(&parts, &host as &dyn Host);
    let ok = out.exit == wb_commands::Exit::Ok;
    let answer = if ok { out.stdout } else { out.stderr };
    let n = answer.len() as i64;
    OUT.with(|o| *o.borrow_mut() = answer.into_bytes());
    if ok { n } else { -n }
}
