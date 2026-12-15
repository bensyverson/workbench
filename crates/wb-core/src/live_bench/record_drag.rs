//! A part's record drag in its pane (`drag: drag(<input>, <record>)`, `[drag.record]`): wb-ui's `DragDesk` hears the
//! layer's pointer events and frames, and what it says to send is played into the part as a view's click is
//! (`panel_play.rs`). The single Program's page does the same in `live.rs`.

use super::Inner;
use crate::live::viewport_of;
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_ui::control_input::Routed;

impl Inner<'_> {
    /// Cancels the record drag held, its `cancel` played into the run: the view it was made in, or the run, is moving.
    pub(super) fn cancel_record_drag(&mut self) {
        let routed = self.drags.cancel();
        if routed.is_empty() {
            return;
        }
        let (s, l) = self.drags_layer;
        let layer = &self.layers[s][l];
        if let Some(pc) = &mut self.part_controls {
            pc.play_in(&layer.part, &mut self.run, routed, layer.source());
            if let Some(settled) = pc.crossings.take() {
                self.note_crossings(settled);
            }
        }
    }

    /// A pointer event of a record drag in the layer `at` (`[drag.record]`); `None` for any other. The `bool` says whether
    /// the event is the drag desk's alone: `false` is a press that only took back a drag whose release was lost, which the
    /// caller plays here and then handles as the press of the layer's other gestures too.
    pub(super) fn record_drag_event(&mut self, at: (usize, usize), ev: &Event) -> Option<(Vec<Patch>, bool)> {
        let extent = self.layers[at.0][at.1].extent();
        let viewport = self.seen.as_ref().map(viewport_of);
        let ck = self.cache.checked();
        let view = self.layers[at.0][at.1].view();
        let (routed, taken) = self.drags.pointer(&ck, view, ev, extent, viewport.as_ref())?;
        if ev.kind == event::POINTER_DOWN {
            // all a press sends is the cancel of a drag whose release was lost, which goes to the layer that made it
            let held_in = std::mem::replace(&mut self.drags_layer, at);
            return Some((self.play_drag(held_in, routed), taken));
        }
        Some((self.play_drag(at, routed), taken))
    }

    fn play_drag(&mut self, at: (usize, usize), routed: Vec<Routed>) -> Vec<Patch> {
        if routed.is_empty() {
            return Vec::new();
        }
        self.play_layer(at, routed)
    }

    /// A frame passed: the preview the held record drag owes.
    pub(super) fn flush_record_drag(&mut self) -> Vec<Patch> {
        if !self.drags.is_held() {
            return Vec::new();
        }
        let (s, l) = self.drags_layer;
        let ck = self.cache.checked();
        let routed = self.drags.flush(&ck, self.layers[s][l].view());
        self.play_drag((s, l), routed)
    }
}
