//! The live views of a settled file (leaf p8UBsO). When the file holds a Program whose language declares views, the run
//! worker opens a [`Live`]: a run of that Program, the views it offers, and the Grips of the one shown. It makes its own
//! DOM patches, with node ids from a range of its own (`wb_abi::schema::VIEW_NODE_BASE` up), and answers the page's events
//! on them: a Grip previews through a rebuild of the run and commits as one text edit that goes back to the editor core.
//!
//! The run borrows the checked texts it was built from, so a `Live` owns them in one leaked allocation it frees when it
//! drops (below, the one `unsafe`).

mod controls;
#[cfg(test)]
mod device_gesture;
mod gpu_findings;

use crate::live_host::{Cache, RunHost};
use crate::live_render::{draw, draw_panel, show};
use crate::model::diff;
use crate::nodes::Nodes;
use bench_check::{FileId, MemorySources, UiEntryKind};
use bench_eval::{Budget, Program, find_programs};
use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event};
use wb_abi::{Event, MeasureDecodeError, Patch, Request, RunDiag, Seen};
use wb_base::Severity;
use wb_commands::{RenderCheck, part_findings, text_hash};
use wb_panel::DEFAULT_CELL;
use wb_run::{Run, RunOptions, Source, language_of};
use wb_ui::controls::{Control, Field, Kind};
use wb_ui::controls_hold::Held;
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::events::{Phase, PointerEvent};
use wb_ui::grip_desk::{GripDesk, Outcome, grip_at};
use wb_ui::grip_target::read_move;
use wb_ui::grips::{Flushed, Released};
use wb_ui::lower::Options;
use wb_ui::measure::Measurer;
use wb_ui::panel::{Click, Outcome as PanelOutcome, Panel};
use wb_ui::play::Player;
use wb_ui::release::Rect;
use wb_ui::render_check::program_controls;
use wb_ui::surface::Surfaces;
use wb_ui::view::View;

/// The page's own code for a file whose views could not open (the page's host faults are `WB` codes; the run's are
/// wb-run's `N`, the checker's `A` and `W`).
pub const OPEN_FAILED: &str = "WB001";

/// Every code the page itself gives, for the registry (the README's Codes line is this list).
pub const CODES: &[wb_base::Code] = &[
    wb_base::Code {
        code: OPEN_FAILED,
        severity: Severity::Warning,
        title: "The file holds a Program with views but they could not open (its run did not start); the text and the other findings are unaffected",
    },
    wb_base::Code {
        code: WB_SURFACE,
        severity: Severity::Error,
        title: "A surface's shader is not drawn: it could not be made into a draw, or the browser could not build the program",
    },
];

/// The page's code for a surface that is not drawn for a reason the `gpu` slot check (R codes) does not give.
pub const WB_SURFACE: &str = "WB002";

/// The page's own node the views section is made in (`page::VIEWS`).
pub const SECTION: u32 = crate::page::VIEWS;
/// The first id of the section's own nodes (the chooser, the host): above every view's range.
pub const CHROME_BASE: u32 = VIEW_NODE_BASE + VIEW_NODE_SPAN;
/// The name of the generated controls view in the chooser (no `ui` block declares one by it).
pub const GENERATED_NAME: &str = "controls";
/// Milliseconds between two flushes of a drag: one preview a frame.
pub const FRAME_MS: u32 = 16;

/// One view of the Program's language: its name and the label a person reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewInfo {
    pub name: String,
    pub label: String,
    /// `View`, or `Panel` (a `Box` solved with the page's own text widths).
    pub kind: UiEntryKind,
    /// The kit's own entry (the generated controls view), which no `ui` block declares.
    pub generated: bool,
}

/// A Grip's release, as the one text edit the editor core applies: `del` units at `start` become `text` (UTF-16, as the
/// editor counts), if its text is still the one with `base_hash` (`wb_abi::text_hash`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub start: u32,
    pub del: u32,
    pub text: Vec<u16>,
    pub base_hash: u32,
}

/// What an event did.
#[derive(Debug, Default)]
pub struct Reply {
    pub patches: Vec<Patch>,
    pub commit: Option<Commit>,
    /// A drag is in flight: the host asks for a tick after `FRAME_MS`.
    pub wake: bool,
}

struct Owned {
    provider: MemorySources,
    name: String,
    text: String,
}

struct Inner<'a> {
    owned: &'a Owned,
    run: Run<'a>,
    cache: Cache<'a>,
    part: String,
    views: Vec<ViewInfo>,
    chosen: usize,
    view: View,
    /// The chosen entry when it is a panel (otherwise it holds nothing), the widths the page measured, the size of its
    /// host, and the Controls its sliders read their ranges from.
    panel: Panel,
    measurer: Measurer,
    cell: (f64, f64),
    controls: Vec<Control>,
    /// The Controls' player, whose decisions `controls.rs` applies to the run.
    player: Player<controls::Recorder>,
    /// What the generated controls view shows of each Control (and instance): the last value played.
    shown: BTreeMap<(String, Option<String>), Field>,
    /// The buttons and triggers of the generated controls view that a pointer holds.
    held: Held,
    /// The text a Control's preview began on: its commit is described against it.
    control_base: Option<String>,
    /// A Control's preview waits for the next frame.
    previewing: bool,
    /// Whether the page has had its first gesture (a Control that takes a device waits for it).
    unlocked: bool,
    /// The last gamepad reading, which the next is compared with.
    pad: Option<wb_ui::devices::Pad>,
    /// Device time in ms: a device's own stamp, advanced by a frame at each tick.
    clock_ms: f64,
    nodes: Nodes,
    /// The GPU surfaces of the shown view, the size the page reported for each canvas, and the requests not yet taken.
    surfaces: Surfaces,
    canvas_sizes: BTreeMap<u32, (u32, u32)>,
    gpu: Vec<Request>,
    section: Option<Section>,
    desk: GripDesk,
    /// The page's viewport at the pointer-up being handled (`Live::event_seen`), used once.
    seen: Option<Seen>,
    /// The text in force when the drag in flight began: what its edit is described against.
    drag_base: String,
    rebuilds: usize,
    findings: Vec<RunDiag>,
    /// The `gpu` slot check refused a surface at open, which its findings already say.
    slot_refused: bool,
    /// The canvases each program was drawn to, to find the lambda of a program the page could not build.
    program_nodes: BTreeMap<u32, std::collections::BTreeSet<u32>>,
}

/// The nodes of the views section the live made: the chooser and the host of the chosen entry.
struct Section {
    picker: u32,
    host: u32,
}

/// The live views of one settled file.
pub struct Live {
    inner: ManuallyDrop<Inner<'static>>,
    owned: NonNull<Owned>,
}

impl Drop for Live {
    #[allow(
        unsafe_code,
        reason = "frees the allocation `open` leaked, after what borrows it is gone"
    )]
    fn drop(&mut self) {
        // SAFETY: `inner` is dropped once, first, so nothing borrows `owned` when it is freed; `owned` came from
        // `Box::into_raw` in `open` and is freed nowhere else.
        unsafe {
            ManuallyDrop::drop(&mut self.inner);
            drop(Box::from_raw(self.owned.as_ptr()));
        }
    }
}

impl Live {
    /// Opens the file `text` (named `name`) if it checks and holds a Program whose language declares views. `Ok(None)`
    /// when it holds none; the message when it holds one that will not run.
    #[allow(
        unsafe_code,
        reason = "the run borrows the allocation this leaks; `Drop` frees it after the run"
    )]
    pub fn open(name: &str, text: &str) -> Result<Option<Live>, String> {
        let owned = Box::into_raw(Box::new(Owned {
            provider: MemorySources::new(),
            name: name.to_owned(),
            text: text.to_owned(),
        }));
        // SAFETY: `owned` is a live allocation from `Box::into_raw`; the reference lasts until `Drop` (or, on every
        // early return below, until the end of this function, which frees it after the borrower is gone).
        let r: &'static Owned = unsafe { &*owned };
        match Inner::new(r) {
            Ok(Some(inner)) => Ok(Some(Live {
                inner: ManuallyDrop::new(inner),
                owned: NonNull::new(owned).expect("a box is not null"),
            })),
            other => {
                // SAFETY: nothing of `inner` survived the match, so nothing borrows the allocation.
                drop(unsafe { Box::from_raw(owned) });
                other.map(|_| None)
            }
        }
    }

    /// The views the language offers.
    pub fn views(&self) -> &[ViewInfo] {
        &self.inner.views
    }

    /// The findings for the findings list, each in the file the page holds: the render check's, the `gpu` slot check's
    /// (a surface the GPU refuses, an R code at its lambda), then those the page learned of since (a surface that could
    /// not be made into a draw, a program the browser could not build): the report takes the list as it stands.
    pub fn findings(&self) -> &[RunDiag] {
        &self.inner.findings
    }

    /// The page's answer to a GPU request: a program it could not build becomes a finding at the surface it draws.
    pub fn gpu_answered(&mut self, answer: &wb_abi::GpuAnswer) {
        self.inner.gpu_answered(answer);
    }

    /// Makes the views section (the chooser and the view's host) and shows view `index`.
    pub fn show(&mut self, index: usize) -> Vec<Patch> {
        self.inner.show_section(index)
    }

    /// The chooser changed: shows view `index`, taking the one before off.
    pub fn choose(&mut self, node: u32, kind: u32, value: u32) -> Vec<Patch> {
        self.inner.choose(node, kind, value)
    }

    /// An event of the page on a node a view made.
    pub fn event(&mut self, ev: &Event) -> Reply {
        self.inner.event(ev)
    }

    /// A pointer-up with the page's viewport: a release off the page cancels (`[gesture.release]`); one anywhere in it
    /// commits, outside the view or not.
    pub fn event_seen(&mut self, ev: &Event, seen: &Seen) -> Reply {
        self.inner.seen = Some(*seen);
        let reply = self.inner.event(ev);
        self.inner.seen = None;
        reply
    }

    /// The widths the page measured, in answer to the request `take_request` gave: the patches that draw the panel
    /// once every string it waits for is in (none for an answer that is stale or leaves it waiting).
    pub fn measured(&mut self, bytes: &[u8]) -> Result<Vec<Patch>, MeasureDecodeError> {
        self.inner.measured(bytes)
    }

    /// The panel's host has a size (CSS pixels): the panel is solved for it.
    pub fn resize(&mut self, width: f64, height: f64) -> Vec<Patch> {
        self.inner.resize(width, height)
    }

    /// The devices some Control takes, for the page to listen to (and ask for MIDI only then).
    pub fn devices(&self) -> Option<Request> {
        let takes = |f: &dyn Fn(&Control) -> bool| self.inner.controls.iter().any(f);
        let gamepad = takes(&|c| match &c.kind {
            wb_ui::controls::Kind::Buttons { gamepad, .. } => !gamepad.is_empty(),
            wb_ui::controls::Kind::Number { axis, .. } => axis.is_some(),
            _ => false,
        });
        let midi = takes(&|c| match &c.kind {
            wb_ui::controls::Kind::Number { midi, .. } => midi.is_some(),
            wb_ui::controls::Kind::Triggers { midi, .. } => midi.is_some(),
            _ => false,
        });
        (gamepad || midi).then_some(Request::Devices { gamepad, midi })
    }

    /// The requests that draw the shown view's GPU surfaces (`GpuProgram`, then `GpuDraw`), once each: the page carries
    /// them out after the frame's patches, which made the canvases.
    pub fn take_gpu(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.inner.gpu)
    }

    /// The one request to measure strings for this frame, if the shown panel wants widths the page has not given.
    pub fn take_request(&mut self) -> Option<Request> {
        self.inner.measurer.request()
    }

    /// A frame passed: a drag's preview is flushed.
    pub fn tick(&mut self) -> Reply {
        self.inner.tick()
    }

    /// The Program's text in force now (a preview changes it).
    pub fn in_force(&self) -> String {
        self.inner.in_force()
    }
}

impl<'a> Inner<'a> {
    fn new(owned: &'a Owned) -> Result<Option<Inner<'a>>, String> {
        let cache = Cache::new(&owned.provider, &owned.name, &owned.text)?;
        let ck = &*cache.checked();
        let Ok(mut built) = Program::build(ck, Budget::default()) else {
            return Ok(None);
        };
        // the first Program whose language has views
        let found = find_programs(ck).into_iter().find_map(|(name, _)| {
            let lang = language_of(ck, &built.program, &name)?;
            ck.uis
                .iter()
                .any(|u| u.root == lang.info.root)
                .then_some((name, lang.info.root))
        });
        let Some((part, root)) = found else {
            return Ok(None);
        };
        let views: Vec<ViewInfo> = built
            .program
            .ui_items()
            .into_iter()
            .filter(|i| {
                matches!(i.entry.kind, UiEntryKind::View | UiEntryKind::Panel)
                    && ck.uis.iter().any(|u| u.decl == i.block && u.root == root)
            })
            .map(|i| ViewInfo {
                name: i.entry.name,
                label: i.label,
                kind: i.entry.kind,
                generated: false,
            })
            .collect();
        if views.is_empty() {
            return Ok(None);
        }
        let mut findings = findings_of(ck, &mut built.program, &part);
        let slot = gpu_findings::slot_findings(ck);
        let slot_refused = !slot.is_empty();
        findings.extend(slot);
        let controls = program_controls(ck, &mut built.program).unwrap_or_default();
        let mut views = views;
        // the kit's own form of the Controls, when one has a form to draw (a record Control has none)
        if controls.iter().any(|c| !matches!(c.kind, Kind::Record)) {
            views.push(ViewInfo {
                name: GENERATED_NAME.to_owned(),
                label: "Controls".to_owned(),
                kind: UiEntryKind::View,
                generated: true,
            });
        }
        let source = Source::new(&owned.provider, &owned.name, &owned.text);
        let run = Run::start_source(&source, &part, RunOptions::default())
            .map_err(|e| format!("{} {}", e.code, e.message))?;
        Ok(Some(Inner {
            owned,
            run,
            cache,
            part,
            views,
            chosen: 0,
            view: View::new(0, VIEW_NODE_BASE, VIEW_NODE_SPAN),
            panel: Panel::new(0, VIEW_NODE_BASE, VIEW_NODE_SPAN),
            measurer: Measurer::new(),
            cell: DEFAULT_CELL,
            player: Player::new(controls.clone(), controls::Recorder::default()),
            shown: BTreeMap::new(),
            held: Held::new(),
            control_base: None,
            previewing: false,
            unlocked: !controls.iter().any(controls::declares_device),
            pad: None,
            clock_ms: 0.0,
            controls,
            nodes: Nodes::new(CHROME_BASE),
            surfaces: Surfaces::new(),
            canvas_sizes: BTreeMap::new(),
            gpu: Vec::new(),
            section: None,
            desk: GripDesk::new(),
            seen: None,
            drag_base: String::new(),
            rebuilds: 0,
            findings,
            slot_refused,
            program_nodes: BTreeMap::new(),
        }))
    }

    fn in_force(&self) -> String {
        self.run.edited().unwrap_or(&self.owned.text).to_owned()
    }

    fn host(&mut self) -> RunHost<'_, 'a> {
        RunHost {
            run: &mut self.run,
            cache: &mut self.cache,
            provider: &self.owned.provider,
            name: &self.owned.name,
            original: &self.owned.text,
            rebuilds: &mut self.rebuilds,
        }
    }

    /// The section's nodes, then the chosen view.
    fn show_section(&mut self, index: usize) -> Vec<Patch> {
        self.chosen = index.min(self.views.len() - 1);
        self.cancel_drag();
        self.drop_previews();
        let mut out = vec![Patch::Clear { id: SECTION }];
        self.nodes.take();
        let bar = self.nodes.el(SECTION, "div", &[("class", "wb-views-bar")]);
        self.nodes.el_text(bar, "label", &[("for", "wb-view-picker")], "View");
        let picker = self.nodes.el(
            bar,
            "select",
            &[("id", "wb-view-picker"), ("aria-label", "View to show")],
        );
        for (i, v) in self.views.iter().enumerate() {
            let value = i.to_string();
            let mut attrs = vec![("value", value.as_str())];
            if i == self.chosen {
                attrs.push(("selected", ""));
            }
            self.nodes.el_text(picker, "option", &attrs, &v.label);
        }
        self.nodes.listen(picker, event::CHANGE);
        let host = self.make_host();
        self.section = Some(Section { picker, host });
        self.enter(host);
        out.extend(self.nodes.take());
        out.extend(self.render());
        out
    }

    fn is_controls(&self) -> bool {
        self.views[self.chosen].generated
    }

    fn is_panel(&self) -> bool {
        self.views[self.chosen].kind == UiEntryKind::Panel
    }

    /// The host element of the chosen entry: a view's is a box its frame is stretched to fill, a panel's a box the page
    /// reports the size of (the panel is solved for it).
    fn make_host(&mut self) -> u32 {
        if self.is_panel() {
            let host = self.nodes.el(SECTION, "div", &[("class", "wb-panel")]);
            self.nodes.mark_box(host);
            host
        } else if self.is_controls() {
            self.nodes.el(SECTION, "div", &[("class", "wb-controls")])
        } else {
            self.nodes.el(SECTION, "div", &[("class", "wb-view")])
        }
    }

    /// Starts the chosen entry afresh in `host`: nothing of the last is held, and a panel waits for its size.
    fn enter(&mut self, host: u32) {
        self.view = View::new(host, VIEW_NODE_BASE, VIEW_NODE_SPAN);
        self.panel = Panel::new(host, VIEW_NODE_BASE, VIEW_NODE_SPAN);
        self.cell = (0.0, 0.0);
        self.measurer.abandon();
        self.held = Held::new();
        // the canvases of the last host are gone with it
        self.surfaces.forget_draws();
        self.canvas_sizes.clear();
    }

    /// Renders the chosen entry on the state in force.
    fn render(&mut self) -> Vec<Patch> {
        let base = self.in_force();
        let name = self.views[self.chosen].name.clone();
        let part = self.part.clone();
        let Some(host_id) = self.section.as_ref().map(|s| s.host) else {
            return Vec::new();
        };
        let owned = self.owned;
        if let Err(e) = self.cache.on(&self.run, &owned.provider, &owned.name, &base) {
            return self.stopped(host_id, &e);
        }
        let ck = self.cache.checked();
        let state = self.run.state();
        let Some(pv) = self.cache.with(|_, p| p.program_value(&part).cloned()) else {
            return self.stopped(host_id, "the Program is gone");
        };
        if self.is_controls() {
            return self.render_controls(host_id);
        }
        if self.is_panel() {
            let controls = self.controls.clone();
            let read = match draw_panel(&mut self.host(), &name, &state, &pv, &controls) {
                Ok(r) => r,
                Err(e) => return self.stopped(host_id, &e),
            };
            let outcome = self.panel.render(read, self.cell, &mut self.measurer);
            return self.panel_patches(outcome, host_id);
        }
        let drawn = match self.cache.with(|ck, p| draw(ck, p, &name, &state, &pv)) {
            Ok(d) => d,
            Err(e) => return self.stopped(host_id, &e),
        };
        let mut view = std::mem::replace(&mut self.view, View::new(host_id, VIEW_NODE_BASE, VIEW_NODE_SPAN));
        let shown = {
            let mut host = self.host();
            show(&mut view, &ck, &mut host, &drawn)
        };
        self.view = view;
        match shown {
            Ok((patches, _findings)) => {
                self.draw_surfaces();
                patches
            }
            Err(e) => self.stopped(host_id, &e),
        }
    }

    /// Asks the page to draw each canvas of the shown view that is sized and whose inputs changed.
    fn draw_surfaces(&mut self) {
        let out = {
            let ck = self.cache.checked();
            let sizes = &self.canvas_sizes;
            self.surfaces.update(&ck, &self.view, &|id| sizes.get(&id).copied())
        };
        for r in &out.requests {
            if let Request::GpuDraw { program, node, .. } = r {
                self.program_nodes.entry(*program).or_default().insert(*node);
            }
        }
        self.gpu.extend(out.requests);
        self.surfaces_refused(&out.refused);
    }

    /// The generated controls view: a form for each Control, drawn from its declaration, showing the last value played.
    fn render_controls(&mut self, host_id: u32) -> Vec<Patch> {
        let rendered = {
            let shown_map = &self.shown;
            let shown = |c: &str, k: Option<&str>| shown_map.get(&(c.to_owned(), k.map(str::to_owned))).cloned();
            let node = controls_view(&self.controls, &shown);
            let value = value_of(&self.controls, &shown);
            let options = options_of(&self.controls, &shown);
            let opts = Options {
                value_of: Some(&value),
                options_of: Some(&options),
            };
            self.view.render(&node, None, &opts)
        };
        match rendered {
            Ok(r) => r.patches,
            Err(t) => {
                let message = format!("the controls make {} nodes, more than a view may hold", t.nodes);
                self.stopped(host_id, &message)
            }
        }
    }

    /// The patches a panel's outcome comes to. A panel whose tree has a mistake is replaced by its first finding.
    fn panel_patches(&mut self, outcome: PanelOutcome, host: u32) -> Vec<Patch> {
        match outcome {
            PanelOutcome::Idle | PanelOutcome::Waiting => Vec::new(),
            PanelOutcome::Drawn(patches) => patches,
            PanelOutcome::Failed { diagnostics, patches } => {
                let said = diagnostics
                    .first()
                    .map_or_else(String::new, |d| format!("{}: {} ({})", d.code, d.message, d.fix));
                let mut out = patches;
                self.nodes.take();
                self.nodes.el_text(host, "p", &[("class", "wb-stopped")], &said);
                out.extend(self.nodes.take());
                out
            }
            PanelOutcome::TooBig(t) => self.stopped(
                host,
                &format!("the panel makes {} nodes, more than a panel may hold", t.nodes),
            ),
        }
    }

    /// A view that cannot be shown says so in its place, so typing and the other views go on.
    fn stopped(&mut self, host: u32, message: &str) -> Vec<Patch> {
        self.enter(host);
        let mut out = vec![Patch::Clear { id: host }];
        self.nodes.take();
        self.nodes.el_text(host, "p", &[("class", "wb-stopped")], message);
        out.extend(self.nodes.take());
        out
    }

    fn choose(&mut self, node: u32, kind: u32, value: u32) -> Vec<Patch> {
        if self.section.as_ref().is_none_or(|s| s.picker != node) || kind != event::CHANGE {
            return Vec::new();
        }
        self.chosen = (value as usize).min(self.views.len() - 1);
        self.cancel_drag();
        self.drop_previews();
        // a new host, so a view's nodes and a panel's never share one
        let old = self.section.as_ref().map_or(0, |s| s.host);
        self.nodes.take();
        let host = self.make_host();
        if let Some(s) = &mut self.section {
            s.host = host;
        }
        self.enter(host);
        let mut out = vec![Patch::Remove { id: old }];
        out.extend(self.nodes.take());
        out.extend(self.render());
        out
    }

    /// Takes back the preview of a drag in flight, through the log, before the view it was made in goes.
    fn cancel_drag(&mut self) {
        let mut host = RunHost {
            run: &mut self.run,
            cache: &mut self.cache,
            provider: &self.owned.provider,
            name: &self.owned.name,
            original: &self.owned.text,
            rebuilds: &mut self.rebuilds,
        };
        self.desk.cancel(&mut host);
    }

    fn event(&mut self, ev: &Event) -> Reply {
        if matches!(ev.kind, event::GAMEPAD | event::MIDI | event::GESTURE) {
            return self.device_event(ev);
        }
        if ev.kind == event::RESIZE {
            let host = self.section.as_ref().map(|s| s.host);
            let patches = if self.is_panel() && host == Some(ev.node) {
                self.resize(f64::from(ev.box_w), f64::from(ev.box_h))
            } else {
                if self.view.canvases().iter().any(|c| c.id == ev.node) {
                    self.canvas_sizes
                        .insert(ev.node, (ev.box_w.round() as u32, ev.box_h.round() as u32));
                    self.draw_surfaces();
                }
                Vec::new()
            };
            return Reply {
                patches,
                ..Reply::default()
            };
        }
        if self.is_controls() {
            return self.controls_event(ev);
        }
        if self.is_panel() {
            return self.panel_event(ev);
        }
        // a native input a view binds to a target plays as a panel's does
        if matches!(ev.kind, event::INPUT | event::CHANGE_VALUE) {
            return self.play_event(ev);
        }
        let Some(pe) = PointerEvent::from_abi(ev) else {
            return Reply::default();
        };
        let ck = self.cache.checked();
        let grip = (pe.phase == Phase::Down)
            .then(|| grip_at(&self.view, pe.target, &|g| read_move(&ck, g).ok()))
            .flatten()
            .map(|(_, m)| m);
        let extent = self.extent();
        let viewport = self.seen.take().map(|s| viewport_of(&s));
        let mut host = RunHost {
            run: &mut self.run,
            cache: &mut self.cache,
            provider: &self.owned.provider,
            name: &self.owned.name,
            original: &self.owned.text,
            rebuilds: &mut self.rebuilds,
        };
        let outcome = self
            .desk
            .pointer(&mut host, &pe, grip.as_ref(), extent, viewport.as_ref());
        let mut reply = Reply::default();
        // only a press that took hold sets the base: another pointer's press, which the desk ignores, must not replace
        // the base of the drag in flight (its preview is in force by then). A press writes nothing, and a press of the
        // pointer that holds a drag has taken the old preview back first.
        if outcome == Outcome::Pressed {
            self.drag_base = self.in_force();
        }
        match outcome {
            Outcome::Released(Released::Committed { text, .. }) => {
                reply.commit = Some(commit_of(&self.drag_base, &text));
                reply.patches = self.render();
            }
            Outcome::Released(Released::Refused(_)) | Outcome::Cancelled => reply.patches = self.render(),
            _ => {}
        }
        reply.wake = self.desk.is_dragging();
        reply
    }

    /// A click or a press on the panel. A tab's choice is the page's own; the rest of a panel's gestures are the
    /// Controls', not made here yet.
    fn panel_event(&mut self, ev: &Event) -> Reply {
        let mut reply = Reply::default();
        match ev.kind {
            event::POINTER_DOWN => self.panel.down(ev.target),
            event::ACTIVATE => match self.panel.click(ev.target, true) {
                Click::Tab(patches) => reply.patches = patches,
                Click::Press(_) => return self.play_event(ev),
                Click::Nothing => {}
            },
            event::INPUT | event::CHANGE_VALUE => return self.play_event(ev),
            _ => {}
        }
        reply
    }

    /// The panel's host changed size (or was first measured): the panel is solved again.
    fn resize(&mut self, width: f64, height: f64) -> Vec<Patch> {
        if !self.is_panel() {
            return Vec::new();
        }
        self.cell = (width, height);
        let host = self.section.as_ref().map_or(0, |s| s.host);
        let outcome = self.panel.resize(self.cell, &mut self.measurer);
        self.panel_patches(outcome, host)
    }

    /// The page's answer to a measure request. A panel is solved again only for an answer to the ask in flight (the
    /// strings it waits for): `Panel::settle` counts every round that still misses, so settling on a stale answer
    /// would burn a panel's rounds.
    fn measured(&mut self, bytes: &[u8]) -> Result<Vec<Patch>, MeasureDecodeError> {
        if !self.measurer.answer(bytes)? || !self.is_panel() {
            return Ok(Vec::new());
        }
        let host = self.section.as_ref().map_or(0, |s| s.host);
        let outcome = self.panel.settle(&mut self.measurer);
        Ok(self.panel_patches(outcome, host))
    }

    fn tick(&mut self) -> Reply {
        let mut host = RunHost {
            run: &mut self.run,
            cache: &mut self.cache,
            provider: &self.owned.provider,
            name: &self.owned.name,
            original: &self.owned.text,
            rebuilds: &mut self.rebuilds,
        };
        let flushed = self.desk.flush(&mut host);
        let mut reply = Reply::default();
        if self.previewing {
            self.flush_controls(&mut reply);
        }
        if self.player.gestures_open() {
            self.settle_devices(&mut reply);
        }
        if matches!(flushed, Flushed::Previewed) {
            reply.patches = self.render();
        }
        // not an assignment: an open device gesture (`settle_devices`) keeps the frames going too
        reply.wake |= self.desk.is_dragging();
        reply
    }

    /// The frame extent the chosen view was last drawn in, which the desk holds a pointer's frame by.
    fn extent(&mut self) -> Option<wb_ui::node::Extent> {
        let base = self.in_force();
        let name = self.views[self.chosen].name.clone();
        let part = self.part.clone();
        let owned = self.owned;
        self.cache.on(&self.run, &owned.provider, &owned.name, &base).ok()?;
        let state = self.run.state();
        let pv = self.cache.with(|_, p| p.program_value(&part).cloned())?;
        self.cache.with(|ck, p| draw(ck, p, &name, &state, &pv)).ok()?.extent
    }
}

/// What a release is judged against: the page's viewport.
fn viewport_of(s: &Seen) -> Rect {
    let [left, top, right, bottom] = s.viewport.map(f64::from);
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

/// The one edit that turns `base` into `text`, in the editor's UTF-16 units.
fn commit_of(base: &str, text: &str) -> Commit {
    let (start, old_end, new_end) = diff(base, text, 0);
    let units = |s: &str| s.encode_utf16().count() as u32;
    Commit {
        start: units(&base[..start]),
        del: units(&base[start..old_end]),
        text: text[start..new_end].encode_utf16().collect(),
        base_hash: wb_abi::text_hash(base.encode_utf16()),
    }
}

/// The render check's findings of the Program `part`, as the report's diagnostics (the entry file's only).
fn findings_of(ck: &bench_check::Checked, program: &mut Program, part: &str) -> Vec<RunDiag> {
    let mut check = RenderCheck::new();
    part_findings(ck, program, &mut check, text_hash(ck), part)
        .into_iter()
        .filter(|d| d.file == FileId(0))
        .map(|d| gpu_findings::run_diag(&d))
        .collect()
}
