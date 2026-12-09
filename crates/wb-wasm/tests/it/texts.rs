//! The exports that open a workbench of several texts and choose the shown one (leaf `V8AM34`).
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::{Frame, Patch};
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

const A: &[u8] = b"bench 1\nlet pi = 3\n";

/// The workbench. The manifest's hash is the file's own: the page refuses a delivered package whose files differ from their hashes.
fn workbench() -> Open {
    let manifest = format!(
        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"a.bench\"], \"files\": {{\"a.bench\": \"{}\"}}}}",
        wb_package::hash_bytes(A)
    );
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), "bench 1\n".into())),
        packages: vec![PackageDoc {
            label: "lang".into(),
            files: vec![
                Doc {
                    path: "wb-package.json".into(),
                    bytes: manifest.into_bytes(),
                },
                Doc {
                    path: "a.bench".into(),
                    bytes: A.to_vec(),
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

/// The ruling (leaf BnMqi4): an edit the text refuses is answered with a frame that carries the
/// refusal's H012 row, so the Diagnostics pane shows it at once (it was the bare `REFUSED_TEXT`
/// code, and the row waited for a later frame). A range off a character boundary is still the
/// page's own code, whose replace path already answers with a frame.
#[test]
fn a_refused_edit_answers_a_frame_carrying_its_row_at_once() {
    frame(init());
    let (p, n) = put(&workbench().encode());
    frame(load_texts(p, n, 0.0));
    // The manifest is the last text, and it is read only.
    frame(show_text(2, 1.0));
    let (t, _) = put(&[b'x', 0]);
    let f = frame(edit(0, 0, t.cast(), 1, 2.0));
    assert!(
        f.patches
            .iter()
            .any(|p| matches!(p, Patch::TextNode { text, .. } if text.contains("the edit was refused"))),
        "the row rides in the refusal's own frame: {:?}",
        f.patches
    );
    // A range off a character boundary is still the page's own code.
    frame(show_text(1, 3.0));
    assert_eq!(edit(99, 99, t.cast(), 1, 4.0), code::REFUSED_RANGE);
}

/// rev79c F3 (older than 7f6db708, which kept it): the page has already typed the character into
/// the box when the core refuses it (a read-only file), and nothing brings the box back. The
/// refusal's frame carries no step; the box's quiet check (`web/text-input.js` `verify`) sees the
/// length differ and sends the box's text by `replace_text`, which is refused the same way and
/// also answers no step, so the box keeps text the core does not hold.
#[test]
#[ignore = "red probe for e1kwcX: a refused edit leaves the box diverged (rev79c F3)"]
fn red_probe_a_refused_edit_leaves_the_box_holding_text_the_core_refused() {
    frame(init());
    let (p, n) = put(&workbench().encode());
    frame(load_texts(p, n, 0.0));
    let shown = frame(show_text(2, 1.0));
    let core: Vec<u16> = shown.window.text.clone();
    // the box, after the browser put the typed `x` at 0
    let mut boxed: Vec<u16> = vec![u16::from(b'x')];
    boxed.extend(&core);
    let (t, _) = put(&[b'x', 0]);
    let f = frame(edit(0, 0, t.cast(), 1, 2.0));
    assert!(f.edit.is_none(), "the refusal's frame says nothing of the box");
    // verify: the box's length is not the core's, so the page sends the box's whole text
    assert_ne!(boxed.len() as u32, f.text_len);
    let bytes: Vec<u8> = boxed.iter().flat_map(|u| u.to_le_bytes()).collect();
    let (b, _) = put(&bytes);
    let f = frame(replace_text(b.cast(), boxed.len(), 1, 3.0));
    assert!(
        f.edit.is_some() || f.text_hash == wb_abi::text_hash(boxed.iter().copied()),
        "the box keeps `x` the core refused: no step brings it back"
    );
}
