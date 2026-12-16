//! A workbench file's Grips and panels in its pane (leaf IZUU6t): a view's `grip(...)` gesture previews through the
//! composed run, a rebuild of the workbench text with the literal replaced (`WorkbenchRun::rebuild_now`), and its release
//! is one edit of that text, the [`Commit`] the page hands the editor core (`LiveBench::take_commits`). The drag is
//! wb-ui's own (`GripDesk`, one drag at a time) over the same Grip host the single Program's views use
//! (`live_host::RunHost`), made over the composed run by [`BenchRun`]. A literal the Program holds in a package file is
//! written in that file: the drag's basis is the text and the version of the package files, a preview puts a new version
//! in force, and the release is that file's edit, as a Control with `to:` writes one (`control_to.rs`, leaf N1gler,
//! project/2026-12-07-package-file-writes-design.md). A panel's box is measured by the page and solved again at each
//! answer, as the single Program's panel is.

use super::{Inner, Owned, Version};
use crate::live::viewport_of;
use crate::live_host::{Cache, HostRun, RunHost, with_control_step};
use bench_check::SourceProvider;
use bench_eval::CheckedRef;
use std::borrow::Cow;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_abi::{Event, MeasureDecodeError, Patch, RunDiag};
use wb_base::Literal;
use wb_run::{Composed, Taken, WorkbenchRun};
use wb_ui::control_input::{Routed, route};
use wb_ui::events::{Phase, PointerEvent};
use wb_ui::grip_desk::{Outcome, grip_at};
use wb_ui::grip_target::read_move;
use wb_ui::grips::{Basis, GripHost, Released};

/// The composed run as a Grip host's run: its text and package files in force, a build of a text it can share, the
/// versions of the package files `Owned` holds, and a rebuild on the composition in force that keeps `Inner`'s record of
/// the text and files in force with it. A Grip writes a literal of a part's chain, so its preview is not composed again;
/// the session composes the commit when it takes the editor's text (project/2026-12-07-incremental-preview-design.md).
pub(super) struct BenchRun<'r, 'a> {
    run: &'r mut WorkbenchRun<'a>,
    composed: &'r Composed,
    text: &'r mut String,
    /// The findings, whose ranges follow the text a preview puts in force.
    findings: &'r mut Vec<RunDiag>,
    owned: &'a Owned,
}

impl<'a> HostRun<'a> for BenchRun<'_, 'a> {
    fn edited(&self) -> Option<&str> {
        self.run.edited()
    }

    fn set_params(&self) -> Vec<(String, f64)> {
        // a wire's param input goes to every part that reads the slider, so the parts agree; first sight of a name wins
        let mut out: Vec<(String, f64)> = Vec::new();
        for name in self.run.part_names() {
            if let Some(part) = self.run.part(name) {
                for (n, x) in part.set_params() {
                    if !out.iter().any(|(seen, _)| seen == n) {
                        out.push((n.clone(), *x));
                    }
                }
            }
        }
        out
    }

    fn version(&self) -> String {
        self.owned.version()
    }

    fn checked_of(&self, provider: &dyn SourceProvider, text: &str) -> Option<CheckedRef<'a>> {
        // each part's run builds the whole file: any of them holds the text's check, of the files it was opened with
        if !self.owned.version().is_empty() || !std::ptr::addr_eq(provider, &self.owned.opened) {
            // a part that kept its build holds the files it was built on, not those in force
            return None;
        }
        // a part whose reads an edit left alone keeps its build of the older text: another part may hold this one's
        self.run
            .part_names()
            .iter()
            .find_map(|n| self.run.part(n)?.checked_of(text))
    }

    fn rebuild_now(&mut self, to: &Basis) -> Result<(), String> {
        let v: &'a Version = self
            .owned
            .find(&to.version)
            .ok_or_else(|| format!("H012 no version `{}` of the package files is held", to.version))?;
        if !std::ptr::eq(v, self.owned.now()) && !v.label.is_empty() {
            self.run.add_version(&v.label, v);
        }
        match self.run.rebuild_now_in(&v.label, &to.text, self.composed) {
            Ok(Taken::InPlace) => {}
            Ok(Taken::NewRun(why)) => return Err(why),
            Err(e) => return Err(format!("{} {}", e.code, e.message)),
        }
        // a preview only: a loop that does not settle is named by the input or the commit that follows
        super::run_crossings(self.run);
        super::move_findings(self.findings, self.text, &to.text);
        to.text.clone_into(self.text);
        self.owned.set_version(v);
        Ok(())
    }

    fn set_last_rebuild_phase(&mut self, phase: wb_run::Phase) {
        self.run.set_last_rebuild_phase(phase);
    }

    fn files_of(&self, version: &str) -> Option<&'a dyn SourceProvider> {
        self.owned.find(version).map(|v| v as &dyn SourceProvider)
    }

    fn file_text(&self, version: &str, path: &str) -> Option<String> {
        self.owned.find(version)?.file(path).map(Cow::into_owned)
    }

    fn with_files(&mut self, version: &str, files: &[(String, String)]) -> Option<String> {
        let now = self.owned.find(version)?.with_files(files);
        let cand = self.owned.candidate(now);
        Some(self.owned.hold(&cand).label.clone())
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
            &$s.composed,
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
        composed: &'r Composed,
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
                owned,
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
        self.cancel_record_drag();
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
            .or_else(|| self.desk.is_dragging().then_some(self.drag_layer).flatten())
            // a record drag's pointer stays with the layer that began it too, whose desk hears the events no layer knows
            .or_else(|| self.drags.is_held().then_some(self.drags_layer))?;
        if self.layers[at.0][at.1].is_panel() {
            return Some(self.panel_event(at, ev));
        }
        if ev.kind == event::ACTIVATE && self.drags.swallows() {
            return Some(Vec::new());
        }
        // a press that only took back a drag whose release was lost plays its cancel here and goes on below: the press
        // itself belongs to the layer's other gestures (a Grip, a hold, another handle)
        let mut carried = Vec::new();
        if let Some((patches, taken)) = self.record_drag_event(at, ev) {
            if taken {
                return Some(patches);
            }
            carried = patches;
        }
        // a hold's press, slide, release or lost pointer plays the part's Control; a pointer that holds one is this layer's
        // whatever node its release names
        if matches!(
            ev.kind,
            event::POINTER_DOWN | event::POINTER_MOVE | event::POINTER_UP | event::POINTER_CANCEL
        ) {
            let layer = &mut self.layers[at.0][at.1];
            let held = layer.holds_pointer(ev.pointer);
            let routed = layer.hold(ev);
            if !routed.is_empty() {
                let mut patches = self.play_layer(at, routed);
                patches.extend(carried);
                return Some(patches);
            }
            if held {
                return Some(carried);
            }
        }
        if matches!(ev.kind, event::INPUT | event::CHANGE_VALUE | event::ACTIVATE) {
            // a `send` or `play` is the part's Control; the rest of a gesture's events are a target's (`bind`, `set`)
            if let Some(mut patches) = self.view_play(at, ev) {
                patches.extend(carried);
                return Some(patches);
            }
            if let Some(mut patches) = self.bind_event(at, ev) {
                patches.extend(carried);
                return Some(patches);
            }
        }
        let pe = PointerEvent::from_abi(ev)?;
        let ck = self.cache.checked();
        let grip = (pe.phase == Phase::Down)
            .then(|| grip_at(self.layers[at.0][at.1].view(), pe.target, &|g| read_move(&ck, g).ok()))
            .flatten()
            // a Control's `step` snaps the drag as the Control's slider would, when the gesture declares none
            .map(|(_, m)| with_control_step(m, self.part_controls.as_ref().map_or(&[], |pc| pc.controls())));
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
            self.drag_base = Basis {
                text: self.text.clone(),
                version: self.owned.version(),
            };
            self.drag_layer = Some(at);
        }
        let done = match outcome {
            Outcome::Released(Released::Committed { .. }) => {
                let base = std::mem::take(&mut self.drag_base);
                self.record_since(&base);
                true
            }
            Outcome::Released(_) | Outcome::Cancelled => true,
            _ => false,
        };
        if !done {
            return Some(carried);
        }
        self.drag_layer = None;
        self.refresh_sliders_of_text();
        let mut patches = self.redraw();
        patches.extend(carried);
        Some(patches)
    }

    /// A native input of a view bound to a target (`on: bind(<target>)`, VIEWS.md `[gesture.bind]`) or a click on a `set`
    /// (`[gesture.set]`): the value it is left at is written as the target's literal, of the target's own type (a number,
    /// a bool, a text, a member), put in force and committed as one edit of the file that holds it (the workbench file or
    /// a package module), as a Grip's release is.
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
        let (base, written) = {
            let mut p = parts!(self);
            let mut host = p.host();
            let base = host.in_force();
            let edit = match host.literal_of_field(&base, &address, &value) {
                Some(Literal::F64(x)) => {
                    let whole = host.bounds(&base, &address).whole;
                    host.write(&base, &address, x, whole)
                }
                Some(Literal::Int(i)) => host.write(&base, &address, i as f64, true),
                Some(other) => host.write_in(&base, &address, other),
                None => return Some(self.redraw()),
            };
            let to = edit.and_then(|e| host.apply(&base, &[e])).ok();
            let written = to.filter(|to| *to != base && host.rebuild(to).is_ok());
            (base, written)
        };
        if written.is_some() {
            self.record_since(&base);
            self.refresh_sliders_of_text();
        }
        Some(self.redraw())
    }
}
