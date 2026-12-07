//! A workbench file's Grips and panels in its pane (leaf IZUU6t): a view's `grip(...)` gesture previews through the
//! composed run, a rebuild of the workbench text with the literal replaced (`WorkbenchRun::rebuild_now`), and its release
//! is one edit of that text, the [`Commit`] the page hands the editor core (`LiveBench::take_commit`). The drag is
//! wb-ui's own (`GripDesk`, one drag at a time) over the same Grip host the single Program's views use
//! (`live_host::RunHost`), made over the composed run by [`BenchRun`]. A literal the Program holds in a package file is
//! not written: that file is not the run's text, so the handle is drawn disabled (`[grip.disabled]`). A panel's box is
//! measured by the page and solved again at each answer, as the single Program's panel is.

use super::{Inner, Owned, compose_text};
use crate::live::{commit_of, viewport_of};
use crate::live_host::{Cache, HostRun, RunHost};
use bench_check::MemorySources;
use bench_eval::CheckedRef;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_abi::{Event, MeasureDecodeError, Patch, RunDiag};
use wb_base::Literal;
use wb_run::{Composed, Taken, WorkbenchRun};
use wb_ui::control_input::{Routed, route};
use wb_ui::events::{Phase, PointerEvent};
use wb_ui::grip_desk::{Outcome, grip_at};
use wb_ui::grip_target::read_move;
use wb_ui::grips::{GripHost, Released, apply_edits};

/// The composed run as a Grip host's run: its text in force, a build of a text it can share, and a rebuild that composes
/// the new text first and keeps `Inner`'s own record of what is in force (`text`, `composed`, `findings`) with it.
pub(super) struct BenchRun<'r, 'a> {
    run: &'r mut WorkbenchRun<'a>,
    composed: &'r mut Composed,
    text: &'r mut String,
    findings: &'r mut Vec<RunDiag>,
    provider: &'a MemorySources,
    /// The version of the package files in force: a preview rebuilds on them, not the files the run opened with.
    version: String,
    name: &'a str,
}

impl<'a> HostRun<'a> for BenchRun<'_, 'a> {
    fn edited(&self) -> Option<&str> {
        self.run.edited()
    }

    fn checked_of(&self, text: &str) -> Option<CheckedRef<'a>> {
        // each part's run builds the whole file: any of them holds the text's check
        if !self.version.is_empty() {
            // a part that kept its build holds the files it was built on, not those in force
            return None;
        }
        let first = self.run.part_names().first()?;
        self.run.part(first)?.checked_of(text)
    }

    fn rebuild_now(&mut self, text: &str) -> Result<(), String> {
        let c = compose_text(self.provider, self.name, text)?.ok_or("the text holds no workbench")?;
        match self.run.rebuild_now_in(&self.version, text, &c.composed) {
            Ok(Taken::InPlace) => {}
            Ok(Taken::NewRun(why)) => return Err(why),
            Err(e) => return Err(format!("{} {}", e.code, e.message)),
        }
        *self.composed = c.composed;
        *self.findings = c.findings;
        *self.text = text.to_owned();
        Ok(())
    }
}

/// What a Grip host stands on, borrowed apart from the rest of `Inner` (which the pane's nodes and layers are).
pub(super) struct HostParts<'r, 'a> {
    run: BenchRun<'r, 'a>,
    cache: &'r mut Cache<'a>,
    owned: &'a Owned,
    rebuilds: &'r mut usize,
}

impl<'a> HostParts<'_, 'a> {
    pub fn host(&mut self) -> RunHost<'_, 'a> {
        RunHost {
            run: &mut self.run,
            cache: &mut *self.cache,
            provider: self.owned.provider(),
            name: &self.owned.name,
            original: &self.owned.text,
            rebuilds: &mut *self.rebuilds,
        }
    }
}

/// The Grip host's parts of `Inner`, as fields (so the layers and nodes stay free to use beside them).
macro_rules! parts {
    ($s:expr) => {
        $crate::live_bench::grips::HostParts::new(
            &mut $s.run,
            &mut $s.composed,
            &mut $s.text,
            &mut $s.findings,
            &mut $s.cache,
            $s.owned,
            &mut $s.rebuilds,
        )
    };
}
pub(super) use parts;

impl<'r, 'a> HostParts<'r, 'a> {
    pub fn new(
        run: &'r mut WorkbenchRun<'a>,
        composed: &'r mut Composed,
        text: &'r mut String,
        findings: &'r mut Vec<RunDiag>,
        cache: &'r mut Cache<'a>,
        owned: &'a Owned,
        rebuilds: &'r mut usize,
    ) -> Self {
        HostParts {
            run: BenchRun {
                run,
                composed,
                text,
                findings,
                provider: owned.provider(),
                version: owned.version(),
                name: &owned.name,
            },
            cache,
            owned,
            rebuilds,
        }
    }

    /// The Programs of the text in force (after `sync`).
    pub fn cache(&mut self) -> &mut Cache<'a> {
        self.cache
    }

    /// The cache moved to the text in force, which the views are drawn on.
    pub fn sync(&mut self) -> bool {
        let text = self.run.text.clone();
        self.cache
            .on(&self.run, self.owned.provider(), &self.owned.name, &text)
            .is_ok()
    }
}

impl<'a> Inner<'a> {
    /// The layer (pane, then place in it) whose box is `node` or made it.
    fn layer_at(&self, node: u32) -> Option<(usize, usize)> {
        self.layers
            .iter()
            .enumerate()
            .find_map(|(s, ls)| ls.iter().position(|l| l.owns(node)).map(|l| (s, l)))
    }

    /// Takes back the preview of a drag in flight, through the log, before the text it is described against goes.
    pub(super) fn cancel_drag(&mut self) {
        let mut p = parts!(self);
        let mut host = p.host();
        self.desk.cancel(&mut host);
        self.drag_layer = None;
    }

    /// Previews what the hand left waiting: one rebuild, once a frame.
    pub(super) fn flush_drag(&mut self) {
        if !self.desk.is_dragging() {
            return;
        }
        let mut p = parts!(self);
        let mut host = p.host();
        self.desk.flush(&mut host);
        self.refresh_sliders_of_text();
    }

    /// The text in force may have changed a slider's range: they are read again (the composition keeps their number).
    fn refresh_sliders_of_text(&mut self) {
        let sliders = super::sliders_of(&self.run, &self.composed);
        if sliders.len() == self.sliders.len() {
            self.sliders = sliders;
        }
    }

    /// The page's answer to a measure request: every panel that waited for widths is solved again.
    pub(super) fn measured(&mut self, bytes: &[u8]) -> Result<Vec<Patch>, MeasureDecodeError> {
        if !self.measurer.answer(bytes)? {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for layers in &mut self.layers {
            for l in layers {
                out.extend(l.settle(&mut self.measurer, &mut self.nodes));
            }
        }
        Ok(out)
    }

    /// An event on a node a view or panel of a pane made: a panel's size, press or click, a Grip's pointer. `None` when
    /// it is no layer's.
    pub(super) fn layer_event(&mut self, ev: &Event) -> Option<Vec<Patch>> {
        if ev.kind == event::RESIZE {
            let (s, l) = self.layers.iter().enumerate().find_map(|(s, ls)| {
                ls.iter()
                    .position(|l| l.is_panel() && l.host() == ev.node)
                    .map(|l| (s, l))
            })?;
            let cell = (f64::from(ev.box_w), f64::from(ev.box_h));
            return Some(self.layers[s][l].resize(cell, &mut self.measurer, &mut self.nodes));
        }
        // the view the node belongs to is the one the event is for; a pointer that holds a drag, whose events name a
        // node no layer knows, stays with the layer that began it
        let named = if ev.target >= VIEW_NODE_BASE {
            ev.target
        } else {
            ev.node
        };
        let at = self
            .layer_at(named)
            .or_else(|| self.layer_at(ev.node))
            .or_else(|| self.desk.is_dragging().then_some(self.drag_layer).flatten())?;
        if self.layers[at.0][at.1].is_panel() {
            return Some(self.panel_event(at, ev));
        }
        if matches!(ev.kind, event::INPUT | event::CHANGE_VALUE | event::ACTIVATE) {
            // a `send` or `play` is the part's Control; the rest of a gesture's events are a target's (`bind`, `set`)
            if let Some(patches) = self.view_play(at, ev) {
                return Some(patches);
            }
            if let Some(patches) = self.bind_event(at, ev) {
                return Some(patches);
            }
        }
        let pe = PointerEvent::from_abi(ev)?;
        let ck = self.cache.checked();
        let grip = (pe.phase == Phase::Down)
            .then(|| grip_at(self.layers[at.0][at.1].view(), pe.target, &|g| read_move(&ck, g).ok()))
            .flatten()
            .map(|(_, m)| m);
        let extent = self.layers[at.0][at.1].extent();
        let viewport = self.seen.take().map(|s| viewport_of(&s));
        if pe.phase == Phase::Down {
            // a slider's drag in flight ends first: the Grip's edit is described against the text that commit leaves
            self.finish_drag();
        }
        let outcome = {
            let mut p = parts!(self);
            let mut host = p.host();
            self.desk
                .pointer(&mut host, &pe, grip.as_ref(), extent, viewport.as_ref())
        };
        // only a press that took hold sets the base: another pointer's press, which the desk ignores, must not replace
        // the base of the drag in flight (its preview is in force by then)
        if outcome == Outcome::Pressed {
            self.drag_base = self.text.clone();
            self.drag_layer = Some(at);
        }
        let done = match outcome {
            Outcome::Released(Released::Committed { text, .. }) => {
                self.commit = Some(commit_of(&self.drag_base, &text));
                true
            }
            Outcome::Released(_) | Outcome::Cancelled => true,
            _ => false,
        };
        if !done {
            return Some(Vec::new());
        }
        self.drag_layer = None;
        self.refresh_sliders_of_text();
        Some(self.redraw())
    }

    /// A native input of a view bound to a target (`on: bind(<target>)`, VIEWS.md `[gesture.bind]`) or a click on a `set`
    /// (`[gesture.set]`): the value it is left at is written as the target's literal, of the target's own type (a number,
    /// a bool, a text, a member), put in force and committed as one edit of the workbench file, as a Grip's release is.
    /// Typing (an `INPUT` before the change) writes nothing, since each keystroke would rebuild the parts; a value the
    /// text cannot take (out of range, a computed argument) is dropped and the view drawn again. `None` for an event that
    /// is no target's (a click on anything but a `set`).
    fn bind_event(&mut self, at: (usize, usize), ev: &Event) -> Option<Vec<Patch>> {
        if ev.kind == event::INPUT {
            return Some(Vec::new());
        }
        let routed = {
            let ck = self.cache.checked();
            route(&ck, self.layers[at.0][at.1].view(), &[], ev)
        };
        let Ok(Some(Routed::Target { address, value, .. })) = routed else {
            return (ev.kind != event::ACTIVATE).then(Vec::new);
        };
        // a Grip's or a slider's drag in flight ends first: the edit is described against the text the editor holds
        if self.desk.is_dragging() {
            self.cancel_drag();
        }
        self.finish_drag();
        let base = self.text.clone();
        let written = {
            let mut p = parts!(self);
            let mut host = p.host();
            let edit = match host.literal_of_field(&base, &address, &value) {
                Some(Literal::F64(x)) => {
                    let whole = host.bounds(&base, &address).whole;
                    host.write(&base, &address, x, whole)
                }
                Some(Literal::Int(i)) => host.write(&base, &address, i as f64, true),
                Some(other) => host.write_literal(&base, &address, other),
                None => return Some(self.redraw()),
            };
            match edit {
                Ok(edit) => {
                    let text = apply_edits(&base, &[edit]);
                    host.rebuild(&text).ok().map(|()| text)
                }
                Err(_) => None,
            }
        };
        if let Some(text) = written
            && text != base
        {
            self.commit = Some(commit_of(&base, &text));
            self.refresh_sliders_of_text();
        }
        Some(self.redraw())
    }
}
