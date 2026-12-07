//! `wb bench run` inside wasm: the page-side twin of the native `wb` binary, for timing the two
//! interpreters as the browser would run them. The caller writes one buffer (the command line's
//! arguments and the one file's text, each ended by a NUL) and calls `run`; the answer is stdout
//! at `out_ptr()`, or stderr when the result is negative.

use std::cell::RefCell;
use bench_wasm::engine::Compiler;
use wb_commands::{Host, run_cli};
// The core's exports (`alloc`, `rt_chunk`, bench-math's functions) come from wb-wasm; this module
// supplies the page's `instantiate` and `release` imports (web/compiled.js) for `--engine wasm`.
use wb_wasm::compiled::WasmBackend;

struct OneFile(String, &'static RefCell<Compiler>);

impl wb_commands::Host for OneFile {
    fn read_entry(&self, _path: &str) -> Result<String, String> {
        Ok(self.0.clone())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        bench_check::SourceProvider::data_file(self, None, path)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| format!("{path}: no files here"))
    }
    fn write_file(&self, path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(format!("{path}: no files here"))
    }
    fn compiler(&self) -> Option<&RefCell<Compiler>> {
        Some(self.1)
    }
}

impl bench_check::SourceProvider for OneFile {
    fn file(&self, path: &str) -> Option<String> {
        SOURCES.with(|s| s.borrow().file(path))
    }
    fn package(&self, name: &str) -> Option<String> {
        SOURCES.with(|s| s.borrow().package(name))
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        SOURCES.with(|s| s.borrow().package_paths(name))
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        SOURCES.with(|s| s.borrow().package_file(name, path))
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        SOURCES.with(|s| s.borrow().data_file(package, path))
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        SOURCES.with(|s| s.borrow().data_glob(package, pattern))
    }
}

thread_local! {
    /// The files, packages and data a Program's `use` and `file` reach (`set_sources`); each set is
    /// leaked when it is replaced, so a borrowed data file outlives the call.
    static SOURCES: RefCell<&'static bench_check::MemorySources> = RefCell::new(Box::leak(Box::default()));
    /// One compiler for the module's life, so its cache serves repeated runs.
    static COMPILER: &'static RefCell<Compiler> = Box::leak(Box::new(RefCell::new(WasmBackend::compiler())));
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// What the last run said on stderr while it succeeded (`--engine wasm` says when it ran on the
    /// IR interpreter instead).
    static NOTE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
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
    let host = OneFile(file, COMPILER.with(|c| *c));
    let out = run_cli(&parts, &host as &dyn Host);
    let ok = out.exit == wb_commands::Exit::Ok;
    NOTE.with(|n| *n.borrow_mut() = if ok { out.stderr.clone().into_bytes() } else { Vec::new() });
    let answer = if ok { out.stdout } else { out.stderr };
    let n = answer.len() as i64;
    OUT.with(|o| *o.borrow_mut() = answer.into_bytes());
    if ok { n } else { -n }
}

/// Leaves checked arithmetic (bit 0) and/or the budget's charges (bit 1) out of the modules `--engine wasm`
/// makes from now on: the measurement of what they cost (`bench_wasm::Strip`). A stripped module
/// does not trap, so only a program that does not trap may run under it.
#[unsafe(no_mangle)]
pub extern "C" fn set_strip(bits: u32) {
    let strip = bench_wasm::Strip {
        checks: bits & 1 != 0,
        charges: bits & 2 != 0,
    };
    COMPILER.with(|c| c.borrow_mut().set_strip(strip));
}

/// The last successful run's stderr (a note that it ran on the IR interpreter, if it did).
#[unsafe(no_mangle)]
pub extern "C" fn note_ptr() -> *const u8 {
    NOTE.with(|o| o.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn note_len() -> usize {
    NOTE.with(|o| o.borrow().len())
}

/// Replaces the sources `run` serves beyond its one file: records of `kind NUL name NUL text`, each
/// ended by a SOH byte. `kind` is `file`, `data`, or `package:<name>` (one module of that package).
#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn set_sources(ptr: *const u8, len: usize) {
    // SAFETY: the caller wrote `len` bytes at `ptr` from `alloc`.
    let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }).into_owned();
    let mut m = bench_check::MemorySources::new();
    let mut packages: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for rec in text.split('\u{1}').filter(|r| !r.is_empty()) {
        let mut f = rec.splitn(3, '\0');
        let (kind, name, body) = (f.next().unwrap_or(""), f.next().unwrap_or(""), f.next().unwrap_or(""));
        if kind == "file" {
            m = m.with_file(name, body);
        } else if kind == "data" {
            m = m.with_data_file(name, body.as_bytes());
        } else if let Some(pkg) = kind.strip_prefix("package:") {
            match packages.iter_mut().find(|(n, _)| n == pkg) {
                Some((_, files)) => files.push((name.to_string(), body.to_string())),
                None => packages.push((pkg.to_string(), vec![(name.to_string(), body.to_string())])),
            }
        }
    }
    for (pname, files) in &packages {
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        m = m.with_package_files(pname, &refs);
    }
    SOURCES.with(|s| *s.borrow_mut() = Box::leak(Box::new(m)));
}
