#![doc = include_str!("../README.md")]
#![allow(unsafe_code, reason = "raw wasm exports: the page hands over memory by pointer")]

#[cfg(target_arch = "wasm32")]
pub mod compiled;
pub mod gpu;
mod live;
pub mod page;
mod texts;
pub use texts::{BAD_TEXTS, REFUSED_TEXT, load_texts, show_text};

use std::cell::RefCell;
use wb_core::Session;

/// Return codes other than a frame length.
pub mod code {
    /// A range that is not on character boundaries.
    pub const REFUSED_RANGE: i32 = -1;
    /// Nothing to undo or redo.
    pub const NOTHING: i32 = -2;
}

struct State {
    session: Session,
    /// The last frame, encoded; the page reads it at `frame_ptr()`.
    out: Vec<u8>,
}

/// The page's session. In the page's wasm it never runs a program: a settle is a request for the
/// run worker (a second instance of this wasm, which answers `run_job`). Natively there is no
/// worker, so the session runs the settled function itself, on the tree walker.
fn new_session() -> Session {
    #[cfg(target_arch = "wasm32")]
    return Session::new().with_remote_runs();
    #[cfg(not(target_arch = "wasm32"))]
    Session::new()
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// The compiled-code engine over the thin layer's `instantiate`, `release` and `call`
    /// imports, for `run_job` (natively there is no table to call through).
    static RUNNER: RefCell<bench_wasm::engine::Compiler> = RefCell::new(compiled::WasmBackend::compiler());
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State { session: new_session(), out: Vec::new() });
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

/// Encodes `frame` as the answer; returns its length.
fn answer(s: &mut State, frame: wb_abi::Frame) -> i32 {
    frame.encode(&mut s.out);
    s.out.len() as i32
}

/// The page's buffer of `len` units of UTF-16 text (or `len` bytes: the same call).
fn units<'a>(ptr: *const u16, len: usize) -> &'a [u16] {
    if len == 0 {
        return &[];
    }
    // SAFETY: the page wrote `len` aligned u16 units at `ptr` (from `alloc`) before this call.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        return &[];
    }
    // SAFETY: the page wrote `len` bytes at `ptr` (from `alloc`) before this call.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

/// Memory for the page to write into: `bytes` bytes, aligned for UTF-16 units.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(bytes: usize) -> *mut u8 {
    let mut v = Vec::<u16>::with_capacity(bytes.div_ceil(2).max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p.cast()
}

/// # Safety
/// `ptr` and `bytes` must be a pair `alloc` returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, bytes: usize) {
    // SAFETY: rebuilds the Vec<u16> `alloc` forgot, with the same capacity.
    drop(unsafe { Vec::<u16>::from_raw_parts(ptr.cast(), 0, bytes.div_ceil(2).max(1)) });
}

/// Where the last answer is.
#[unsafe(no_mangle)]
pub extern "C" fn frame_ptr() -> *const u8 {
    with(|s| s.out.as_ptr())
}

/// The frame layout version this core writes, so a loader can refuse a build older than `abi.js`.
#[unsafe(no_mangle)]
pub extern "C" fn frame_version() -> u32 {
    wb_abi::schema::VERSION
}

/// The first frame: the page's chrome. Also installs the panic hook.
#[unsafe(no_mangle)]
pub extern "C" fn init() -> i32 {
    std::panic::set_hook(Box::new(|info| {
        let message = info.to_string();
        // A panic while the state is borrowed cannot reach it; the page asks for the message through `panic_ptr`.
        PANIC.with(|p| *p.borrow_mut() = message);
    }));
    with(|s| {
        let f = s.session.init();
        answer(s, f)
    })
}

thread_local! {
    static PANIC: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The message of the panic that stopped this instance (read after a trap).
#[unsafe(no_mangle)]
pub extern "C" fn panic_ptr() -> *const u8 {
    PANIC.with(|p| p.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn panic_len() -> usize {
    PANIC.with(|p| p.borrow().len())
}

/// Opens a document: its name and its text, each as UTF-16 units.
#[unsafe(no_mangle)]
pub extern "C" fn load(name: *const u16, name_len: usize, text: *const u16, text_len: usize, now: f64) -> i32 {
    let name = String::from_utf16_lossy(units(name, name_len));
    with(|s| {
        let f = s.session.load(&name, units(text, text_len), now);
        answer(s, f)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn edit(start: u32, end: u32, text: *const u16, len: usize, now: f64) -> i32 {
    with(
        |s| match s.session.edit(start as usize, end as usize, units(text, len), now) {
            Ok(f) => answer(s, f),
            Err(wb_core::Refused::Range) => code::REFUSED_RANGE,
            Err(_) => REFUSED_TEXT,
        },
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn replace_text(text: *const u16, len: usize, caret: u32, now: f64) -> i32 {
    with(|s| {
        let f = s.session.replace_text(units(text, len), caret as usize, now);
        answer(s, f)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn undo(now: f64) -> i32 {
    with(|s| s.session.undo(now).map_or(code::NOTHING, |f| answer(s, f)))
}

#[unsafe(no_mangle)]
pub extern "C" fn redo(now: f64) -> i32 {
    with(|s| s.session.redo(now).map_or(code::NOTHING, |f| answer(s, f)))
}

/// 1 starts an IME composition, 0 ends it.
#[unsafe(no_mangle)]
pub extern "C" fn compose(on: u32, now: f64) -> i32 {
    with(|s| {
        let f = s.session.compose(on != 0, now);
        answer(s, f)
    })
}

/// Time passed. Returns a frame, or 0 when nothing was due.
#[unsafe(no_mangle)]
pub extern "C" fn tick(now: f64) -> i32 {
    with(|s| s.session.tick(now).map_or(0, |f| answer(s, f)))
}

#[unsafe(no_mangle)]
pub extern "C" fn set_window(lo: u32, hi: u32) -> i32 {
    with(|s| {
        let f = s.session.set_window(lo as usize, hi as usize);
        answer(s, f)
    })
}

/// An event on a node the page was told to listen on.
#[unsafe(no_mangle)]
pub extern "C" fn event(node: u32, kind: u32, value: u32, now: f64) -> i32 {
    with(|s| {
        let f = s.session.event(node, kind, value, now);
        answer(s, f)
    })
}

/// The page hands over the wasm bytes it holds; the answer asks it to download the single-file page.
#[unsafe(no_mangle)]
pub extern "C" fn bundle(wasm: *const u8, len: usize) -> i32 {
    with(|s| {
        let f = s.session.bundle(bytes(wasm, len));
        answer(s, f)
    })
}

/// The previous core's panic message (UTF-8), for the restarted core to show.
#[unsafe(no_mangle)]
pub extern "C" fn panic_notice(message: *const u8, len: usize) -> i32 {
    let m = String::from_utf8_lossy(bytes(message, len)).into_owned();
    with(|s| {
        let f = s.session.panic_notice(&m);
        answer(s, f)
    })
}

/// The core failed again and the page gave up restarting it; the notice says so.
#[unsafe(no_mangle)]
pub extern "C" fn stopped_notice(message: *const u8, len: usize) -> i32 {
    let m = String::from_utf8_lossy(bytes(message, len)).into_owned();
    with(|s| {
        let f = s.session.stopped_notice(&m);
        answer(s, f)
    })
}

/// The document's text as UTF-16 units at `frame_ptr()`; returns the unit count.
#[unsafe(no_mangle)]
pub extern "C" fn text_units() -> i32 {
    with(|s| {
        s.out.clear();
        for u in s.session.text_units() {
            s.out.extend_from_slice(&u.to_le_bytes());
        }
        (s.out.len() / 2) as i32
    })
}

/// Why a run message was refused.
pub const BAD_RUN_MESSAGE: i32 = -3;

/// The run worker's call: checks and runs the job (an encoded `wb_abi::RunJob`) and answers with
/// the report (an encoded `wb_abi::RunReport` at `frame_ptr()`, which the page forwards unread).
/// The editor core never calls it.
#[unsafe(no_mangle)]
pub extern "C" fn run_job(job: *const u8, len: usize) -> i32 {
    let Ok(job) = wb_abi::RunJob::decode(bytes(job, len)) else {
        return BAD_RUN_MESSAGE;
    };
    #[cfg(target_arch = "wasm32")]
    let mut report = RUNNER.with(|c| wb_core::run::run_job(&job, Some(c)));
    #[cfg(not(target_arch = "wasm32"))]
    let mut report = wb_core::run::run_job(&job, None);
    // A file that checks and holds a Program whose language declares views also opens them (the page shows them
    // next); the render check's findings join the checker's.
    let clean = report
        .diags
        .iter()
        .all(|d| d.severity != wb_abi::schema::severity::ERROR);
    let mut open_failed = false;
    let opened = if clean {
        match wb_core::live::Live::open(&job.name, &job.text) {
            Ok(live) => live,
            Err(message) => {
                open_failed = true;
                report.diags.push(wb_abi::RunDiag {
                    start: 0,
                    end: 0,
                    severity: wb_abi::schema::severity::WARNING,
                    code: wb_core::live::OPEN_FAILED.into(),
                    message: format!("the live views did not open: {message}"),
                    tip: String::new(),
                });
                None
            }
        }
    } else {
        None
    };
    if let Some(l) = &opened {
        report.diags.extend(l.findings().iter().cloned());
    }
    // The views are the page's panes: a file that checked and declares none says so; one that did not check, or whose views
    // did not open, says nothing, so the panes it had stay.
    report.views = match (&opened, clean && !open_failed) {
        (Some(l), _) => Some(l.views().iter().map(|v| v.name.clone()).collect()),
        (None, true) => Some(Vec::new()),
        (None, false) => None,
    };
    live::keep(opened);
    with(|s| {
        s.out = report.encode();
        s.out.len() as i32
    })
}

/// The run worker's report, handed to the editor core: a frame when it answers the current text,
/// 0 when it is stale (an edit came first) and is dropped.
#[unsafe(no_mangle)]
pub extern "C" fn apply_report(report: *const u8, len: usize) -> i32 {
    with(|s| match s.session.apply_report(bytes(report, len)) {
        Ok(Some(f)) => answer(s, f),
        Ok(None) => 0,
        Err(_) => s.session.run_unreadable().map_or(BAD_RUN_MESSAGE, |f| answer(s, f)),
    })
}

/// The run worker died before answering job `job`: a frame showing the stop (0 when the job is not current).
#[unsafe(no_mangle)]
pub extern "C" fn run_failed(job: u32, message: *const u8, len: usize) -> i32 {
    let m = String::from_utf8_lossy(bytes(message, len)).into_owned();
    with(|s| s.session.run_failed(job, &m).map_or(0, |f| answer(s, f)))
}

/// Panics on purpose, so the boundary test can check that a panic is caught and the core restarts.
#[unsafe(no_mangle)]
pub extern "C" fn crash_for_test() -> i32 {
    panic!("crash_for_test: the page asked for a panic")
}
