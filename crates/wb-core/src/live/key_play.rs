//! Keys played in the live views (leaf CjLTpG): the codes the Controls take are published as a table for the page to
//! match against, a key the page matched plays its Control through wb-ui's [`KeyState`], and a window blur lets go of
//! every Control a key held. A page whose Controls take keys waits for its first gesture, like one that takes a device.

use super::{Inner, Reply};
use wb_abi::schema::{event, key_mods, mods};
use wb_abi::{KeyEntry, KeyTable};
use wb_ui::hold_marks::Source;
use wb_ui::keys::{Hit, Pressed};
use wb_ui::play::Phase;

/// The modifier sets a run's key is taken with: bare, or with Shift (a held Shift is a note's accent, not a shortcut). Ctrl,
/// Cmd and Alt chords stay the browser's and the editor core's.
const TAKEN_WITH: [u32; 2] = [0, mods::SHIFT];

/// The table of the codes `map` binds: the physical keys, each with the modifier sets a run takes it with.
pub(crate) fn table_of(map: &std::collections::BTreeMap<String, Hit>) -> KeyTable {
    debug_assert!(TAKEN_WITH.iter().all(|&m| m != key_mods::ANY));
    KeyTable {
        // the map's keys are already sorted and unique
        entries: map
            .keys()
            .flat_map(|code| {
                TAKEN_WITH.iter().map(move |&m| KeyEntry {
                    code: code.clone(),
                    key: String::new(),
                    mods: m,
                })
            })
            .collect(),
    }
}

impl Inner<'_> {
    /// A key the page sent: a code going down or up, or the window losing focus. Nothing plays before the page's first
    /// gesture.
    pub(super) fn key_event(&mut self, ev: &wb_abi::Event) -> Reply {
        if !self.unlocked {
            return Reply::default();
        }
        let mut made = Vec::new();
        match ev.kind {
            event::KEY_DOWN | event::KEY_UP => {
                if let Pressed::Record { control, record } = self.keys.press(&ev.value, ev.kind == event::KEY_DOWN) {
                    made.push((control, record));
                }
            }
            _ => made = self.keys.release(),
        }
        let routed = made
            .into_iter()
            .map(|(control, record)| wb_ui::control_input::Routed::Control {
                control: self.controls[control].name.clone(),
                record,
                phase: Phase::Commit,
            })
            .collect::<Vec<_>>();
        if routed.is_empty() {
            return Reply::default();
        }
        self.play_routed(routed, Source::Key)
    }
}
