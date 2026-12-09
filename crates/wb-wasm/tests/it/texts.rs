//! The exports that open a workbench of several texts and choose the shown one (leaf `V8AM34`).
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::Frame;
use wb_core::texts::{Doc, Open, PackageDoc};
use wb_wasm::*;

fn put(b: &[u8]) -> (*mut u8, usize) {
    let p = alloc(b.len());
    // SAFETY: `alloc` returned room for `b.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    (p, b.len())
}

fn frame(len: i32) -> Frame {
    assert!(len > 0, "a frame, got {len}");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let bytes = unsafe { std::slice::from_raw_parts(frame_ptr(), len as usize) };
    Frame::decode(bytes).expect("a well-formed frame")
}

const MANIFEST: &str = "{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"a.bench\"], \"files\": {\"a.bench\": \"sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=\"}}";

fn workbench() -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), "bench 1\n".into())),
        packages: vec![PackageDoc {
            label: "lang".into(),
            files: vec![
                Doc {
                    path: "wb-package.json".into(),
                    bytes: MANIFEST.as_bytes().to_vec(),
                },
                Doc {
                    path: "a.bench".into(),
                    bytes: b"bench 1\nlet pi = 3\n".to_vec(),
                },
            ],
        }],
    }
}

#[test]
fn several_texts_load_through_one_export_and_one_is_chosen_to_show() {
    frame(init());
    let (p, n) = put(&workbench().encode());
    let f = frame(load_texts(p, n, 0.0));
    assert_eq!(String::from_utf16_lossy(&f.window.text), "bench 1\n");
    let f = frame(show_text(1, 1.0));
    assert_eq!(String::from_utf16_lossy(&f.window.text), "bench 1\nlet pi = 3\n");
    assert_eq!(f.text_hash, wb_abi::text_hash("bench 1\nlet pi = 3\n".encode_utf16()));
    // The one history serves both: an edit here, an undo takes it back here.
    let (t, tl) = put(&[b'x', 0]);
    let f = frame(edit(0, 0, t.cast(), tl / 2, 2.0));
    assert_eq!(f.text_len, 20);
    assert_eq!(frame(undo(3.0)).text_len, 19);
}

#[test]
fn a_buffer_that_is_not_a_workbench_and_a_text_that_is_not_there_are_codes() {
    frame(init());
    let (p, n) = put(&[1, 2, 3]);
    assert_eq!(load_texts(p, n, 0.0), BAD_TEXTS);
    let (p, n) = put(&workbench().encode());
    frame(load_texts(p, n, 0.0));
    assert_eq!(show_text(9, 1.0), code::NOTHING);
}

#[test]
fn an_edit_a_text_refuses_is_a_code_of_its_own_not_a_bad_range() {
    frame(init());
    let (p, n) = put(&workbench().encode());
    frame(load_texts(p, n, 0.0));
    // The manifest is the last text, and it is read only.
    frame(show_text(2, 1.0));
    let (t, _) = put(&[b'x', 0]);
    assert_eq!(edit(0, 0, t.cast(), 1, 2.0), REFUSED_TEXT);
    // A range off a character boundary is still the page's own code.
    frame(show_text(1, 3.0));
    assert_eq!(edit(99, 99, t.cast(), 1, 4.0), code::REFUSED_RANGE);
}
