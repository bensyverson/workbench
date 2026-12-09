//! The exports that open a workbench of several texts and choose the shown one (leaf `V8AM34`).
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::{Frame, Patch};
use wb_core::texts::{Doc, Open, PackageDoc};
use wb_wasm::*;

pub(super) fn put(b: &[u8]) -> (*mut u8, usize) {
    let p = alloc(b.len());
    // SAFETY: `alloc` returned room for `b.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    (p, b.len())
}

pub(super) fn frame(len: i32) -> Frame {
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

/// The box after a frame's edit step lands in it, as the page applies it (`setRangeText`).
pub(super) fn apply(boxed: &mut Vec<u16>, f: &Frame) -> Option<usize> {
    let e = f.edit.as_ref()?;
    let (s, d) = (e.start as usize, e.del as usize);
    boxed.splice(s..s + d, e.text.iter().copied());
    Some(e.caret as usize)
}

pub(super) fn replace(units: &[u16], caret: u32, now: f64) -> Frame {
    let bytes: Vec<u8> = units.iter().flat_map(|u| u.to_le_bytes()).collect();
    let (b, _) = put(&bytes);
    frame(replace_text(b.cast(), units.len(), caret, now))
}

pub(super) fn manifest_shown() -> Vec<u16> {
    frame(init());
    let (p, n) = put(&workbench().encode());
    frame(load_texts(p, n, 0.0));
    frame(show_text(2, 1.0)).window.text
}

/// rev79c F3 (leaf e1kwcX): the browser has already typed the character into the box when the core
/// refuses it (a read-only file). The refusal's frame carries the one edit step that undoes the
/// box's change (`Session::healing_frame`: the step the frame already says for undo), so the box
/// equals the core's text and its hash with no logic in the page, and the caret is where the
/// refused edit began.
#[test]
fn a_refused_edit_answers_the_step_that_puts_the_box_back() {
    let core = manifest_shown();
    let mut boxed: Vec<u16> = vec![u16::from(b'x')];
    boxed.extend(&core);
    let (t, _) = put(&[b'x', 0]);
    let f = frame(edit(0, 0, t.cast(), 1, 2.0));
    let caret = apply(&mut boxed, &f);
    assert_eq!(boxed, core, "the box is the core's text again");
    assert_eq!(boxed.len() as u32, f.text_len);
    assert_eq!(wb_abi::text_hash(boxed.iter().copied()), f.text_hash);
    assert_eq!(caret, Some(0), "the caret is where the refused edit began");
}

/// A refused edit that replaced a selection puts the selection's text back, and the caret ends at
/// the selection's end (where a restored selection leaves it).
#[test]
fn a_refused_replacement_of_a_selection_puts_the_selection_back() {
    let core = manifest_shown();
    let mut boxed = core.clone();
    boxed.splice(2..5, [u16::from(b'x')]);
    let (t, _) = put(&[b'x', 0]);
    let f = frame(edit(2, 5, t.cast(), 1, 2.0));
    assert_eq!(apply(&mut boxed, &f), Some(5));
    assert_eq!(boxed, core);
}

/// The fallback path: a range off the character boundaries is the page's `-1`, then it sends the
/// whole box by `replace_text`, which when refused heals too (the caret carried along the step, within the text).
#[test]
fn a_refused_replace_text_answers_the_step_that_puts_the_box_back() {
    let core = manifest_shown();
    let (t, _) = put(&[b'x', 0]);
    assert_eq!(edit(9999, 9999, t.cast(), 1, 2.0), code::REFUSED_RANGE);
    let mut boxed: Vec<u16> = vec![u16::from(b'x')];
    boxed.extend(&core);
    let f = replace(&boxed, 1, 3.0);
    let caret = apply(&mut boxed, &f);
    assert_eq!(boxed, core);
    assert_eq!(wb_abi::text_hash(boxed.iter().copied()), f.text_hash);
    // the caret sat after the typed `x`: the heal removes it, so the caret goes back to where it began
    assert_eq!(caret, Some(0));
    // a caret past the text is held inside it
    let mut boxed: Vec<u16> = vec![u16::from(b'x')];
    boxed.extend(&core);
    let f = replace(&boxed, 99_999, 4.0);
    assert_eq!(apply(&mut boxed, &f), Some(core.len()));
}

/// A refusal (a NUL) leaves the file editable: the next good edit lands and the box needs no step.
#[test]
fn a_good_edit_after_a_refusal_lands_normally() {
    frame(init());
    let (p, n) = put(&workbench().encode());
    frame(load_texts(p, n, 0.0));
    let core = frame(show_text(1, 1.0)).window.text;
    let mut boxed: Vec<u16> = vec![0];
    boxed.extend(&core);
    let (t, _) = put(&[0, 0]);
    let f = frame(edit(0, 0, t.cast(), 1, 2.0));
    apply(&mut boxed, &f);
    assert_eq!(boxed, core);
    let (t, _) = put(&[b'x', 0]);
    let f = frame(edit(0, 0, t.cast(), 1, 3.0));
    assert!(f.edit.is_none(), "an accepted edit is already in the box");
    assert_eq!(f.text_len, core.len() as u32 + 1);
    assert_eq!(
        f.text_hash,
        wb_abi::text_hash(std::iter::once(u16::from(b'x')).chain(core.iter().copied()))
    );
}
