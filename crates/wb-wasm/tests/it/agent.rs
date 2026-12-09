//! The agent's exports, called as the page calls them: the page runs `sample`; the core decides everything else.
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::{Frame, Request};
use wb_wasm::agent::*;
use wb_wasm::alloc;

fn put(b: &[u8]) -> (*const u8, usize) {
    let p = alloc(b.len().max(1));
    // SAFETY: `alloc` returned room for `b.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    (p, b.len())
}

fn frame_at(len: i32) -> Frame {
    assert!(len > 0, "a frame, got {len}");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let bytes = unsafe { std::slice::from_raw_parts(wb_wasm::frame_ptr(), len as usize) };
    Frame::decode(bytes).expect("a well-formed frame")
}

fn result() -> String {
    // SAFETY: the export keeps its answer alive until the next call.
    let bytes = unsafe { std::slice::from_raw_parts(agent_result_ptr(), agent_result_len()) };
    String::from_utf8(bytes.to_vec()).expect("utf-8")
}

const DOC: &str = "bench 1\nlet gain: int = 1\nfn one() -> int { return gain }\n";

#[test]
fn a_request_goes_through_the_exports_and_is_undone() {
    frame_at(wb_wasm::init());
    let open = wb_core::texts::Open {
        book: Vec::new(),
        program: Some(("a.bench".into(), DOC.into())),
        packages: vec![],
    }
    .encode();
    let (p, n) = put(&open);
    frame_at(wb_wasm::load_texts(p, n, 0.0));
    frame_at(agent_enable(1));
    let (w, wn) = put(b"make the gain two");
    let asked = frame_at(agent_ask(w, wn, 1.0));
    let (id, prompt, tool) = asked
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, prompt, tool } => Some((*id, prompt.clone(), tool.clone())),
            _ => None,
        })
        .expect("the page is told to call sample");
    assert!(prompt.contains("make the gain two") && tool.contains("\"name\":\"wb\""));
    let (c, cn) = put(b"return edit(\"gain: int = 1\", \"gain: int = 2\")");
    let f = frame_at(agent_tool(id, c, cn, 2.0));
    assert!(f.edit.is_some(), "the box applies the edit");
    assert!(result().starts_with("ok"), "{}", result());
    let (a, an) = put(b"Done.");
    frame_at(agent_done(id, a, an, 0, 3.0));
    let f = frame_at(agent_undo(4.0));
    assert!(f.edit.is_some(), "the box applies the undo");
    // a call after the request is over answers an error, writes nothing
    let f = frame_at(agent_tool(id, c, cn, 5.0));
    assert!(f.edit.is_none());
    assert!(result().contains("over"), "{}", result());
}

#[test]
fn an_error_of_sample_is_told_by_its_code() {
    frame_at(wb_wasm::init());
    let open = wb_core::texts::Open {
        book: Vec::new(),
        program: Some(("a.bench".into(), DOC.into())),
        packages: vec![],
    }
    .encode();
    let (p, n) = put(&open);
    frame_at(wb_wasm::load_texts(p, n, 0.0));
    frame_at(agent_enable(1));
    let (w, wn) = put(b"go");
    let id = frame_at(agent_ask(w, wn, 1.0))
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a sample request");
    let (code, cn) = put(b"rate_limited");
    let (reason, rn) = put(b"usage_limit");
    let (text, tn) = put(b"");
    frame_at(agent_failed(id, code, cn, reason, rn, text, tn, 2.0));
    // the control stays and a second request may be made
    let (w, wn) = put(b"again");
    let again = frame_at(agent_ask(w, wn, 3.0));
    assert!(again.requests.iter().any(|r| matches!(r, Request::Sample { .. })));
}
