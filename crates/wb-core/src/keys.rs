//! The editor core's keys: Undo and Redo outside the editor (`project/2026-12-07-page-core-design.md`, key routing).
//!
//! The page matches a key against the table the core publishes (`Request::Keys`) and sends the matched `KEY_DOWN`, which
//! names the entry that matched (`Event::pointer`, one more than its index, 0 for none; version 11). A typing element keeps
//! its own keys, so these are the ones pressed with the focus elsewhere (in a view, after a drag). The entries carry the
//! letter and the physical key, which the page matches by letter first, as `text-input.js` finds Cmd+Z; so the code the event
//! carries is the physical key the page saw, and only the entry says what the key means.

use wb_abi::schema::{event, mods};
use wb_abi::{Event, KeyEntry, KeyTable};

/// What a key asks of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryKey {
    Undo,
    Redo,
}

/// One entry of the table and what it asks.
struct Binding {
    code: &'static str,
    letter: &'static str,
    held: u32,
    asks: HistoryKey,
}

/// The table, in order: Cmd or Ctrl with Z is Undo, with Shift Redo; Cmd or Ctrl with Y is Redo (`text-input.js` has it).
const BINDINGS: [Binding; 6] = [
    bind("KeyZ", "z", mods::META, HistoryKey::Undo),
    bind("KeyZ", "z", mods::CTRL, HistoryKey::Undo),
    bind("KeyZ", "z", mods::META | mods::SHIFT, HistoryKey::Redo),
    bind("KeyZ", "z", mods::CTRL | mods::SHIFT, HistoryKey::Redo),
    bind("KeyY", "y", mods::META, HistoryKey::Redo),
    bind("KeyY", "y", mods::CTRL, HistoryKey::Redo),
];

const fn bind(code: &'static str, letter: &'static str, held: u32, asks: HistoryKey) -> Binding {
    Binding {
        code,
        letter,
        held,
        asks,
    }
}

/// The table the core publishes when it starts.
pub fn table() -> KeyTable {
    KeyTable {
        entries: BINDINGS
            .iter()
            .map(|b| KeyEntry {
                code: b.code.to_owned(),
                key: b.letter.to_owned(),
                mods: b.held,
            })
            .collect(),
    }
}

/// What a `KEY_DOWN` the page matched asks, from the entry it names; `None` for any other event or an entry the table lacks.
pub fn history_key(ev: &Event) -> Option<HistoryKey> {
    if ev.kind != event::KEY_DOWN {
        return None;
    }
    let at = usize::try_from(ev.pointer.checked_sub(1)?).ok()?;
    BINDINGS.get(at).map(|b| b.asks)
}
