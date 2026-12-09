//! rev80 probes over commit f8f0cfae (the editor box healed when the core refuses a text edit).
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use super::texts::{apply, frame, manifest_shown, put, replace};
use wb_wasm::*;

/// The refusal must not undo what the core already accepted: an accepted edit, then a refused one (a NUL) in the same
/// file; the heal removes only the NUL and the box stays equal to the core, with the accepted edit in it.
#[test]
fn a_refusal_after_an_accepted_edit_undoes_only_the_refused_one() {
    manifest_shown();
    let core0 = frame(show_text(1, 1.0)).window.text;
    let (x, _) = put(&[b'x', 0]);
    let f = frame(edit(0, 0, x.cast(), 1, 2.0));
    assert!(f.edit.is_none());
    let mut boxed: Vec<u16> = vec![u16::from(b'x')];
    boxed.extend(&core0);
    // a refused NUL typed at 3, after the accepted `x`
    let (n, _) = put(&[0, 0]);
    boxed.insert(3, 0);
    let f = frame(edit(3, 3, n.cast(), 1, 3.0));
    let caret = apply(&mut boxed, &f);
    let mut want: Vec<u16> = vec![u16::from(b'x')];
    want.extend(&core0);
    assert_eq!(boxed, want, "the accepted `x` stays, the NUL goes");
    assert_eq!(caret, Some(3));
}

/// A refused edit whose text is an astral character plus the NUL: the surrogate pair is restored whole.
#[test]
fn a_refused_astral_edit_heals_whole() {
    manifest_shown();
    let core = frame(show_text(1, 1.0)).window.text;
    let with: Vec<u16> = vec![0xD83D, 0xDE00, 0];
    let bytes: Vec<u8> = with.iter().flat_map(|u| u.to_le_bytes()).collect();
    let (t, _) = put(&bytes);
    let mut boxed = core.clone();
    boxed.splice(2..2, with.iter().copied());
    let f = frame(edit(2, 2, t.cast(), with.len(), 2.0));
    apply(&mut boxed, &f);
    assert_eq!(boxed, core);
}

/// A refused paste (a NUL in it) at 10 hands the whole box over; after the heal the caret is where the paste began,
/// not 40 units past it.
#[test]
fn a_refused_paste_puts_the_caret_where_the_paste_began() {
    manifest_shown();
    let core = frame(show_text(1, 1.0)).window.text;
    let mut paste: Vec<u16> = "0123456789abcdefghij0123456789abcdefghij".encode_utf16().collect();
    paste.push(0);
    let mut boxed = core.clone();
    boxed.splice(10..10, paste.iter().copied());
    let caret_in_box = 10 + paste.len() as u32;
    let f = replace(&boxed, caret_in_box, 2.0);
    let caret = apply(&mut boxed, &f);
    assert_eq!(boxed, core);
    assert_eq!(caret, Some(10), "the caret should be where the removed paste began");
}

/// Two keystrokes typed before the first refusal's reply landed (the editor core runs in a worker, and nothing blocks
/// typing while an edit is in flight): the page applies each heal step to the box as it then is, but each step is
/// described against the box as it was when its edit was sent.
#[test]
#[ignore = "red probe: a heal step is positioned for the box at send time, so two refusals in flight corrupt the box (rQcIK5)"]
fn red_probe_two_refused_edits_in_flight_leave_the_box_equal_to_the_core() {
    manifest_shown();
    let core = frame(show_text(1, 1.0)).window.text;
    let (n, _) = put(&[0, 0]);
    // the person typed a NUL at 4, then another at 5, before any reply
    let mut boxed = core.clone();
    boxed.splice(4..4, [0, 0]);
    let f1 = frame(edit(4, 4, n.cast(), 1, 2.0));
    let f2 = frame(edit(5, 5, n.cast(), 1, 3.0));
    apply(&mut boxed, &f1);
    apply(&mut boxed, &f2);
    assert_eq!(boxed, core, "the box after both replies landed");
}
