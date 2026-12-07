//! The in-page agent's exports (leaf `KaGZWY`). The page runs `claude.use("sample")`; every decision is `wb-core`'s session:
//! the core says when to call `sample` (a `Sample` request in a frame) and what the tool's calls and the answer came to.
//! The editor core takes these; the run worker never does.

use crate::{answer, bytes, with};
use std::cell::RefCell;
use wb_agent::Done;

thread_local! {
    /// What the last `agent_tool` hands back to the model, UTF-8, read at `agent_result_ptr()`.
    static RESULT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(bytes(ptr, len)).into_owned()
}

/// `claude.use("sample")` resolved and takes tools (1), or it is not there (0): the Ask view appears or goes.
#[unsafe(no_mangle)]
pub extern "C" fn agent_enable(on: u32) -> i32 {
    with(|s| {
        let f = s.session.agent_enable(on != 0, 0.0);
        answer(s, f)
    })
}

/// The person asked (`words`, UTF-8) from a page that has no Ask view of its own: the frame says to call `sample`.
#[unsafe(no_mangle)]
pub extern "C" fn agent_ask(words: *const u8, len: usize, now: f64) -> i32 {
    let words = text(words, len);
    with(|s| {
        let f = s.session.agent_ask(&words, now);
        answer(s, f)
    })
}

/// The answer so far of request `id`.
#[unsafe(no_mangle)]
pub extern "C" fn agent_text(id: u32, text_ptr: *const u8, len: usize) -> i32 {
    let t = text(text_ptr, len);
    with(|s| {
        let f = s.session.agent_text(id, &t, 0.0);
        answer(s, f)
    })
}

/// The model called the tool of request `id`: `code` is its input. The answer is the frame; the tool's result is at
/// `agent_result_ptr()` for `agent_result_len()` bytes.
#[unsafe(no_mangle)]
pub extern "C" fn agent_tool(id: u32, code: *const u8, len: usize, now: f64) -> i32 {
    let code = text(code, len);
    with(|s| {
        let (f, result) = s.session.agent_tool(id, &code, now);
        RESULT.with(|r| *r.borrow_mut() = result);
        answer(s, f)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn agent_result_ptr() -> *const u8 {
    RESULT.with(|r| r.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn agent_result_len() -> usize {
    RESULT.with(|r| r.borrow().len())
}

/// `sample` of request `id` ended with `text`; `truncated` is 1 when the answer was cut short.
#[unsafe(no_mangle)]
pub extern "C" fn agent_done(id: u32, text_ptr: *const u8, len: usize, truncated: u32, now: f64) -> i32 {
    let t = text(text_ptr, len);
    with(|s| {
        let f = s.session.agent_done(
            id,
            Done::Answered {
                text: t,
                truncated: truncated != 0,
            },
            now,
        );
        answer(s, f)
    })
}

/// `sample` of request `id` was rejected: its error's `code`, `reason` and the answer text it had (each UTF-8, empty when
/// the error had none).
#[unsafe(no_mangle)]
#[allow(
    clippy::too_many_arguments,
    reason = "three strings as pointer and length pairs, the export's shape"
)]
pub extern "C" fn agent_failed(
    id: u32,
    code: *const u8,
    code_len: usize,
    reason: *const u8,
    reason_len: usize,
    text_ptr: *const u8,
    text_len: usize,
    now: f64,
) -> i32 {
    let some = |p: *const u8, n: usize| (n > 0).then(|| text(p, n));
    let (code, reason, t) = (some(code, code_len), some(reason, reason_len), some(text_ptr, text_len));
    with(|s| {
        let f = s
            .session
            .agent_failed(id, code.as_deref(), reason.as_deref(), t.as_deref(), now);
        answer(s, f)
    })
}

/// The person stopped the running request (a frame that aborts its `sample` call).
#[unsafe(no_mangle)]
pub extern "C" fn agent_stop(now: f64) -> i32 {
    with(|s| {
        let f = s.session.agent_stop(now);
        answer(s, f)
    })
}

/// The person undid the request.
#[unsafe(no_mangle)]
pub extern "C" fn agent_undo(now: f64) -> i32 {
    with(|s| {
        let f = s.session.agent_undo(now);
        answer(s, f)
    })
}
