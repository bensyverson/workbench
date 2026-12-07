//! The editor core's keys: Undo and Redo outside the editor (`project/2026-12-07-page-core-design.md`, key routing).
//!
//! The page matches a key against the table the core publishes (`Request::Keys`) and sends the matched `KEY_DOWN`; a
//! typing element keeps its own keys, so these are the ones pressed with the focus elsewhere (in a view, after a drag).
//! The entries carry the letter and the physical key, which the page matches by letter first, as `text-input.js` finds
//! Cmd+Z. The event carries only the code the page saw, so the core reads the modifiers alone: Shift is Redo.

use wb_abi::schema::{event, mods};
use wb_abi::{Event, KeyEntry, KeyTable};

/// What a key asks of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryKey {
    Undo,
    Redo,
}

/// The modifier sets of Undo, then Redo: Cmd or Ctrl, with Shift for Redo.
const UNDO: [u32; 2] = [mods::META, mods::CTRL];
const REDO: [u32; 2] = [mods::META | mods::SHIFT, mods::CTRL | mods::SHIFT];

/// The table the core publishes when it starts.
pub fn table() -> KeyTable {
    let entry = |held: u32| KeyEntry {
        code: "KeyZ".to_owned(),
        key: "z".to_owned(),
        mods: held,
    };
    KeyTable {
        entries: UNDO.iter().chain(&REDO).map(|&m| entry(m)).collect(),
    }
}

/// What a `KEY_DOWN` the page matched asks, or `None` for any other event or modifiers.
pub fn history_key(ev: &Event) -> Option<HistoryKey> {
    if ev.kind != event::KEY_DOWN {
        return None;
    }
    if UNDO.contains(&ev.mods) {
        Some(HistoryKey::Undo)
    } else if REDO.contains(&ev.mods) {
        Some(HistoryKey::Redo)
    } else {
        None
    }
}
