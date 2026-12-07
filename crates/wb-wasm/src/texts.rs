//! The exports for a workbench of several texts: open them through one buffer, choose the shown one.

use super::{BAD_RUN_MESSAGE, answer, bytes, code, with};

/// The buffer is not a workbench ([`wb_core::texts::Open::decode`] refused it). Distinct from
/// [`BAD_RUN_MESSAGE`] (-3).
pub const BAD_TEXTS: i32 = -5;

/// An edit the shown text refuses: it is read only (the manifest, a binary or missing file), or the edit
/// would put a NUL in a package file or leave it over 200,000 bytes. The text did not change.
pub const REFUSED_TEXT: i32 = -6;

const _: () = assert!(BAD_TEXTS != BAD_RUN_MESSAGE);

/// Opens a workbench: the Program and the files of the packages it uses, in one buffer
/// ([`wb_core::texts::Open::encode`]'s layout). Replaces the open one and clears its history; the
/// Program is shown. Answers a frame, or [`BAD_TEXTS`].
#[unsafe(no_mangle)]
pub extern "C" fn load_texts(buffer: *const u8, len: usize, now: f64) -> i32 {
    let Some(open) = wb_core::texts::Open::decode(bytes(buffer, len)) else {
        return BAD_TEXTS;
    };
    with(|s| {
        let f = s.session.load_texts(open, now);
        answer(s, f)
    })
}

/// Shows text `index` of the open workbench (0 is the Program when one is open; the others follow
/// in the picker's order). A frame, or `NOTHING` when there is no such text.
#[unsafe(no_mangle)]
pub extern "C" fn show_text(index: u32, now: f64) -> i32 {
    with(|s| {
        s.session
            .show_text(index as usize, now)
            .map_or(code::NOTHING, |f| answer(s, f))
    })
}

/// Opens a single-file page's documents (`wb bundle`'s `wb-docs` list, its JSON as UTF-16 units): the Program and the
/// packages it uses (`wb_core::texts::open_from_docs`). Answers a frame, or [`BAD_TEXTS`] when the list does not read.
#[unsafe(no_mangle)]
pub extern "C" fn load_docs(json: *const u16, len: usize, now: f64) -> i32 {
    let text = String::from_utf16_lossy(crate::units(json, len));
    let Some(open) = wb_core::texts::open_from_docs(&text) else {
        return BAD_TEXTS;
    };
    with(|s| {
        let f = s.session.load_texts(open, now);
        answer(s, f)
    })
}
