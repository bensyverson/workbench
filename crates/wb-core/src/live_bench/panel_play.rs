//! A part's panel on the workbench page (leaf TzgWv5, `[panel.sends]`): a click on a box with `send(<input>, <record>)`
//! and a slider or field with `play(<input>, <value>)` play the part's Control, as the generated form's controls do. The
//! panel's own tabs stay the page's. The panel shows what the run holds, so a value the run set (a button that moved the
//! state) is on the slider; the form shows the last value played.

use super::Inner;
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_ui::control_input::Routed;
use wb_ui::panel::Click;

impl Inner<'_> {
    /// An event on the panel `at` names: a press is noted, a click is a tab's choice or a send, an input or change plays.
    pub(super) fn panel_event(&mut self, at: (usize, usize), ev: &Event) -> Vec<Patch> {
        let mut patches = self.panel_event_played(at, ev);
        // a drag a redraw lost takes its preview back, with no commit
        if self.layers[at.0][at.1].take_lost_drag() {
            self.abandon_drag();
            patches.extend(self.redraw());
        }
        patches
    }

    fn panel_event_played(&mut self, at: (usize, usize), ev: &Event) -> Vec<Patch> {
        match ev.kind {
            event::POINTER_DOWN => {
                self.layers[at.0][at.1].down(ev.target);
                Vec::new()
            }
            event::ACTIVATE => match self.layers[at.0][at.1].click(ev.target) {
                Click::Tab(patches) => patches,
                Click::Press(_) => self.panel_play(at, ev),
                Click::Nothing => Vec::new(),
            },
            // a slider's drag plays on the element it began on, and nothing once a redraw lost it (`Panel::slide`)
            event::INPUT | event::CHANGE_VALUE
                if self.layers[at.0][at.1].slide(ev.target, ev.kind == event::CHANGE_VALUE) =>
            {
                self.panel_play(at, ev)
            }
            _ => Vec::new(),
        }
    }

    /// A click or an edit on a plain view's node that sends or plays a Control goes into the run as a panel's does; `None`
    /// when it plays nothing (a Grip's press, a `bind` or `set` target).
    pub(super) fn view_play(&mut self, at: (usize, usize), ev: &Event) -> Option<Vec<Patch>> {
        let routed = {
            let ck = self.cache.checked();
            self.layers[at.0][at.1].route(&ck, ev)
        };
        matches!(routed, Some(Routed::Control { .. })).then(|| self.panel_play(at, ev))
    }

    /// What the event sends goes into the panel's part as its Control's record, as the form's controls do (a Control with
    /// `to:` writes its target's literal). A `bind` or `set` target is not played here.
    fn panel_play(&mut self, at: (usize, usize), ev: &Event) -> Vec<Patch> {
        let routed = {
            let ck = self.cache.checked();
            self.layers[at.0][at.1].route(&ck, ev)
        };
        let Some(routed @ Routed::Control { .. }) = routed else {
            return Vec::new();
        };
        self.play_layer(at, vec![routed])
    }

    /// Plays records a view made (a click's, a hold's) into the layer's part, as the form's controls do.
    pub(super) fn play_layer(&mut self, at: (usize, usize), routed: Vec<Routed>) -> Vec<Patch> {
        let part = self.layers[at.0][at.1].part.clone();
        // the layer's pointer tracker is the holder its records name (a click's is the layer's pointer too)
        let source = self.layers[at.0][at.1].source();
        let Some(pc) = self.part_controls.as_mut() else {
            return Vec::new();
        };
        let mut patches = pc.play_in(&part, &mut self.run, routed, source);
        let refused = pc.refused.take();
        let crossings = pc.crossings.take();
        let writes = pc.take_writes();
        self.apply_writes(writes);
        self.settle(refused);
        if let Some(settled) = crossings {
            self.note_crossings(settled);
        }
        patches.extend(self.redraw());
        patches
    }
}
