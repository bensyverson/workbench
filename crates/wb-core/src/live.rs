//! The live views of a settled file (leaf p8UBsO). When the file holds a Program whose language declares views, the run
//! worker opens a [`Live`]: a run of that Program, the views it offers, and the Grips of the one shown. It makes its own
//! DOM patches, with node ids from a range of its own (`wb_abi::schema::VIEW_NODE_BASE` up), and answers the page's events
//! on them: a Grip previews through a rebuild of the run and commits as one text edit that goes back to the editor core.
//!
//! The run borrows the checked texts it was built from, so a `Live` owns them in one leaked allocation it frees when it
//! drops (below, the one `unsafe`).

mod audio;
pub use audio::{AudioBlock, AudioFormat};
pub(crate) mod actions;
pub use actions::ActionInfo;
mod clocked;
pub use clocked::Timeline;
mod controls;
mod debug;
#[cfg(test)]
mod device_gesture;
mod effects;
mod files;
mod gesture;
mod gpu_findings;
mod holds;
mod kept;
pub(crate) mod key_play;
mod panel_findings;
mod params;
mod query;
pub use query::SliderInfo;

/// The identity of the single Program page's one pointer tracker (`Inner::held`, the generated controls view's `Held`):
/// every `Source::Pointer` the page plays — from the tracker and from a one-shot click or `send` — names it, the page
/// keeping one pointer against its Downs. It is fixed: there is exactly one tracker, for the page's life.
pub(super) const PAGE_POINTER: u32 = 0;

use crate::drawn_on::{DrawnOn, Inputs};
use crate::live_host::{Cache, RunHost, with_control_step};
use crate::live_render::{draw, draw_panel, show};
use crate::model::diff;
use crate::nodes::Nodes;
use crate::slider_row::{Drawn, Slider};
use bench_check::{FileId, MemorySources, UiEntryKind};
use bench_eval::{Budget, PageTree, Program, find_programs};
use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event};
use wb_abi::{Event, MeasureDecodeError, Patch, Request, RunDiag, Seen};
use wb_base::Severity;
use wb_commands::{RenderCheck, part_findings, text_hash};
use wb_panel::DEFAULT_CELL;
use wb_run::{CompilerRef, Driver, EngineKind, HashEvery, Pacing, Run, RunOptions, Source, language_of};
use wb_ui::control_input::Routed;
use wb_ui::controls::{Control, Field, Kind};
use wb_ui::controls_hold::Held;
use wb_ui::controls_view::{controls_view_noted, options_of, value_of};
use wb_ui::drag_desk::DragDesk;
use wb_ui::events::{Phase, PointerEvent};
use wb_ui::grip_desk::{GripDesk, Outcome, grip_at};
use wb_ui::grip_target::read_move;
use wb_ui::grips::{Flushed, Released};
use wb_ui::keys::{KeyState, declared_key_map};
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

/// The page's code for a run held before it starts because the place does not offer an input or effect the Program uses:
/// the Timeline pane lists it with *Run anyway* (`[host.refuse-up-front]`).
pub const HOST_HELD: &str = "WB009";

/// Every code the page itself gives, for the registry (the README's Codes line is this list).
pub const CODES: &[wb_base::Code] = &[
    wb_base::Code {
        code: HOST_HELD,
        severity: Severity::Warning,
        title: "The place does not offer an input or effect the Program uses (see `uses:` in `wb check`): the run waits for Run anyway, and then each such capability does its offline behavior",
    },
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
    wb_base::Code {
        code: TOO_MANY_VIEWS,
        severity: Severity::Warning,
        title: "The Program declares more views than the page holds panes for: the views past the limit have none",
    },
    wb_base::Code {
        code: PANEL_PROBLEM,
        severity: Severity::Note,
        title: "A panel has a problem (overflow, clipped, squeezed, empty, unmeasured) when solved at the size its pane really has; a note, or a warning where the author wrote `.fit` and it overflows or `.px(n)` and it is squeezed; it goes when the pane or the text changes it away",
    },
    wb_base::Code {
        code: LABEL_TRAPPED,
        severity: Severity::Warning,
        title: "A choice's `label:` function trapped for a member: the Control stays in the form, with that member's option read as words",
    },
    wb_base::Code {
        code: crate::live_bench::UNSETTLED_LOOP,
        severity: Severity::Warning,
        title: "A delayed feedback loop did not settle within its crossing budget: its crossings ran the budget with instants still due, and stay pending for the next input",
    },
];

/// The page's code for a `label:` function that traps for a member of its enum.
pub const LABEL_TRAPPED: &str = "WB008";

/// The page's code for views past `page::MAX_VIEWS`, which get no pane.
pub const TOO_MANY_VIEWS: &str = "WB004";

/// The page's code for a problem the panel solver finds at the size its pane really has (an overflow, a clipped text).
pub const PANEL_PROBLEM: &str = "WB007";

/// The page's code for a surface that is not drawn for a reason the `gpu` slot check (R codes) does not give.
pub const WB_SURFACE: &str = "WB002";

/// The first id of the live's own nodes (each view's box in its pane's host): above every view's range.
pub const CHROME_BASE: u32 = VIEW_NODE_BASE + VIEW_NODE_SPAN;
/// The first range slot a view takes (`VIEW_NODE_BASE + slot * VIEW_NODE_SPAN`): view `i` draws in slot `FIRST_VIEW_SLOT + i`,
/// so a node id says which view it belongs to. The slots below are the page core's (the design's question 6).
pub const FIRST_VIEW_SLOT: u32 = 8;

/// The first node id of view `i`'s range.
fn range_of(i: usize) -> u32 {
    VIEW_NODE_BASE + (FIRST_VIEW_SLOT + i as u32) * VIEW_NODE_SPAN
}
/// The name of the generated controls view; when a `ui` function is named so, the form is `controls (form)`.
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
    /// The kit's other own entry (the generated params view, `[param.slider]`): a slider for each top-level param.
    pub params: bool,
}

/// A release's edit of one file, as the editor core applies it (the one type both ends share, `wb_abi::Commit`).
pub use wb_abi::Commit;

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
    /// The run worker's compiled-code engine the hooks play on (`EngineKind::Wasm`); `None` plays them on the tree
    /// walker.
    compiler: Option<CompilerRef<'static>>,
    /// The C engine the hooks play on instead (`wb run --engine c`).
    c: Option<&'static dyn bench_lir::session::Backend>,
    /// The Program the person chose to open (`wb:open`, the Run pane's Program picker); `None` opens the first one with views.
    program: Option<String>,
}

struct Inner<'a> {
    owned: &'a Owned,
    run: Run<'a>,
    cache: Cache<'a>,
    part: String,
    /// Every Program of the file whose language has views: the ones the page can open.
    programs: Vec<String>,
    views: Vec<ViewInfo>,
    /// The package's `page` over the views' names (`[ui.page]`).
    page: Option<wb_abi::PageCell>,
    /// The view whose state is in `view`, `panel`, `cell` and `host_node` (the others' are `parked`): the one an event is
    /// being handled for, or the one being drawn.
    chosen: usize,
    parked: Vec<Option<Parked>>,
    view: View,
    /// The chosen entry when it is a panel (otherwise it holds nothing), the widths the page measured, the size of its
    /// host, and the Controls its sliders read their ranges from.
    panel: Panel,
    measurer: Measurer,
    cell: (f64, f64),
    controls: Vec<Control>,
    /// The sliders of the generated params view, and the elements of each row (drawn once per box: `params::render`).
    sliders: Vec<Slider>,
    slider_rows: Vec<Drawn>,
    params_drawn: bool,
    /// The Controls' player, whose decisions `controls.rs` applies to the run.
    player: Player<controls::Recorder>,
    /// What the generated controls view shows of each Control (and instance): the last value played.
    shown: BTreeMap<(String, Option<String>), Field>,
    /// Why the last files given to each `.file` Control were refused, which the form says beside it.
    file_notes: BTreeMap<String, String>,
    /// The file each `.file` Control's form names (`files.rs`).
    picked: BTreeMap<String, crate::files::Picked>,
    /// How many of the run's builds `forget_dropped_files` has judged.
    built: usize,
    /// The buttons and triggers of the generated controls view that a pointer holds.
    held: Held,
    /// The text the gesture in flight (a Control's preview or a param slider's drag) began on, and its owner: its commit is
    /// described against it.
    control_base: Option<gesture::GestureBase>,
    /// A Control's preview waits for the next frame.
    previewing: bool,
    /// Whether the page has had its first gesture (a Control that takes a key or a device waits for it).
    unlocked: bool,
    /// The Controls' keys: which code plays what, and which are held.
    keys: KeyState<'static>,
    /// The last gamepad reading, which the next is compared with.
    pad: Option<wb_ui::devices::Pad>,
    /// The trigger and button places the run's log holds down, read as it grows: an up of none of them is swallowed
    /// (`controls.rs`, `deliver`), and a branch releases each of them once.
    log_holds: holds::LogHolds,
    /// Device time in ms: a device's own stamp, advanced by a frame at each tick.
    clock_ms: f64,
    nodes: Nodes,
    /// The GPU surfaces of the shown view, the size the page reported for each canvas, and the requests not yet taken.
    surfaces: Surfaces,
    canvas_sizes: BTreeMap<u32, (u32, u32)>,
    gpu: Vec<Request>,
    /// The box of the view in `view`, made in its pane's host.
    host_node: u32,
    desk: GripDesk,
    /// The views' record drags, and the view (by index) the one held is in.
    drags: DragDesk,
    drags_view: usize,
    /// The page's viewport at the pointer-up being handled (`Live::event_seen`), used once.
    seen: Option<Seen>,
    /// The text in force when the drag in flight began: what its edit is described against.
    drag_base: String,
    rebuilds: usize,
    findings: Vec<RunDiag>,
    /// The `gpu` slot check refused a surface at open, which its findings already say.
    slot_refused: bool,
    /// What the page told the run after its report (a surface it could not build): the run slot's whole list, sent as
    /// `SLOTS` until `late_told`. An edit taken in place clears it, and the next report clears the slot.
    late: Vec<RunDiag>,
    late_told: bool,
    /// The findings each panel's problems are now (view index to findings, `WB007`): they are among `findings` and `late`.
    panel_found: BTreeMap<usize, Vec<(panel_findings::Key, RunDiag)>>,
    /// The canvases each program was drawn to, to find the lambda of a program the page could not build.
    program_nodes: BTreeMap<u32, std::collections::BTreeSet<u32>>,
    /// Moves a clocked run by the page's display frames; pause, resume and step are its.
    driver: Driver,
    /// Audio out: the underruns the page's device has counted, and the T the views were last drawn at.
    audio_underruns: u64,
    audio_drawn: wb_run::Seconds,
    /// The T a seek is replaying toward, in slices (`seek_slice`).
    seeking: Option<wb_run::Seconds>,
    /// What each view (by index) was last drawn on, which a draw on the same skips: see [`DrawnOn`]. `None` until it is
    /// drawn, and again when its box is started afresh (`enter`).
    drawn_on: Vec<Option<DrawnOn>>,
    /// How many times each view was drawn (a skipped draw is not counted).
    draws: Vec<u64>,
}

/// A `page` entry's tree as the page's (`wb_abi::PageCell`, the one a workbench's `.show` makes): a pane by the view's name,
/// the Controls' form by the generated view's, a share in thousandths. A pane with no view (the form of a Program with no
/// Control to draw, a view past `page::MAX_VIEWS`) is left out, as is a split left empty by that.
fn page_cell(tree: &PageTree, views: &[ViewInfo]) -> Option<wb_abi::PageCell> {
    use wb_abi::PageCell;
    let items = |xs: &[(f64, PageTree)]| -> Vec<(u32, PageCell)> {
        xs.iter()
            .filter_map(|(share, c)| Some((((share * 1000.0).round().max(1.0)) as u32, page_cell(c, views)?)))
            .collect()
    };
    match tree {
        PageTree::Pane(name) => views
            .iter()
            .any(|v| &v.name == name)
            .then(|| PageCell::Pane(name.clone())),
        PageTree::Generated(word) => match word.as_str() {
            "controls" => views
                .iter()
                .find(|v| v.generated)
                .map(|v| PageCell::Pane(v.name.clone())),
            "params" => views.iter().find(|v| v.params).map(|v| PageCell::Pane(v.name.clone())),
            other => Some(PageCell::Pane(format!(".{other}"))),
        },
        PageTree::Row(xs) => Some(items(xs)).filter(|v| !v.is_empty()).map(PageCell::Row),
        PageTree::Column(xs) => Some(items(xs)).filter(|v| !v.is_empty()).map(PageCell::Column),
        PageTree::Tabs(xs) => {
            let v: Vec<PageCell> = xs.iter().filter_map(|c| page_cell(c, views)).collect();
            (!v.is_empty()).then_some(PageCell::Tabs(v))
        }
    }
}

/// What a checked text offers the live views: its first Program whose language has views, those views (the generated
/// controls view last, when a Control has a form), its Controls and the render check's findings.
struct Derived {
    part: String,
    /// Every Program of the file whose language has views, in file order.
    programs: Vec<String>,
    views: Vec<ViewInfo>,
    /// The package's `page` as the dock's tree over the views' names (`[ui.page]`); `None` when it has none.
    page: Option<wb_abi::PageCell>,
    controls: Vec<Control>,
    /// The top-level params of the entry file, a slider each.
    sliders: Vec<Slider>,
    findings: Vec<RunDiag>,
    /// The `gpu` slot check refused a surface (its findings are among `findings`).
    slot_refused: bool,
}

/// What `ck` offers the live views; `None` when it holds no Program whose language declares views.
fn derive(ck: &bench_check::Checked, chosen: Option<&str>) -> Option<Derived> {
    let mut built = Program::build(ck, Budget::default()).ok()?;
    // the Programs whose language has views: the first, or the one chosen when it is among them
    let with_views: Vec<(String, bench_check::DeclRef, Vec<Slider>)> = find_programs(ck)
        .into_iter()
        .filter_map(|(name, _)| {
            let lang = language_of(ck, &built.program, &name)?;
            ck.uis
                .iter()
                .any(|u| u.root == lang.info.root)
                .then(|| (name, lang.info.root, params::sliders_of(&lang.params)))
        })
        .collect();
    let programs: Vec<String> = with_views.iter().map(|(n, ..)| n.clone()).collect();
    let at = chosen
        .and_then(|c| with_views.iter().position(|(n, ..)| n == c))
        .unwrap_or(0);
    let (part, root, sliders) = with_views.into_iter().nth(at)?;
    let mut views: Vec<ViewInfo> = built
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
            params: false,
        })
        .collect();
    let mut findings = findings_of(ck, &mut built.program, &part);
    // what the language's `check` warns of, at its place (an error stops the build: `build_findings::refused` says it)
    findings.extend(crate::build_findings::entry_diags(&built.warnings));
    let slot = gpu_findings::slot_findings(ck);
    let slot_refused = !slot.is_empty();
    findings.extend(slot);
    let controls = program_controls(ck, &mut built.program, root).unwrap_or_default();
    // the kit's own form of the Controls, when one has a form to draw (a record Control has none)
    if controls.iter().any(|c| !matches!(c.kind, Kind::Record)) {
        // a `ui` function may be named like the form: then the form takes a name no declaration can (not an identifier)
        let name = match views.iter().any(|v| v.name == GENERATED_NAME) {
            true => format!("{GENERATED_NAME} (form)"),
            false => GENERATED_NAME.to_owned(),
        };
        views.push(ViewInfo {
            name,
            label: "Controls".to_owned(),
            kind: UiEntryKind::View,
            generated: true,
            params: false,
        });
    }
    // the kit's own form of the top-level params, which every Program with one has (`[param.slider]`)
    if !sliders.is_empty() {
        let name = match views.iter().any(|v| v.name == params::GENERATED_NAME) {
            true => format!("{} (form)", params::GENERATED_NAME),
            false => params::GENERATED_NAME.to_owned(),
        };
        views.push(ViewInfo {
            name,
            label: "Params".to_owned(),
            kind: UiEntryKind::View,
            generated: false,
            params: true,
        });
    }
    // a `ui` of Controls alone (a keyboard for a sound) opens as its generated form; one of record Controls alone, which
    // have no form but `wb run` plays by their fields (finding K5), opens with no pane; one of actions alone opens with no
    // pane, for its Actions section; one with none of these has nothing to show
    if views.is_empty()
        && controls.is_empty()
        && !built
            .program
            .ui_items()
            .iter()
            .any(|i| i.entry.kind == UiEntryKind::Action)
    {
        return None;
    }
    if views.len() > crate::page::MAX_VIEWS {
        findings.push(RunDiag {
            start: 0,
            end: 0,
            severity: wb_abi::schema::severity::WARNING,
            code: TOO_MANY_VIEWS.into(),
            message: format!(
                "the Program offers {} views and the page holds {}: the last {} have no pane",
                views.len(),
                crate::page::MAX_VIEWS,
                views.len() - crate::page::MAX_VIEWS
            ),
            tip: String::new(),
        });
    }
    views.truncate(crate::page::MAX_VIEWS);
    let page = built
        .program
        .page_tree(root)
        .ok()
        .flatten()
        .and_then(|t| page_cell(&t, &views));
    Some(Derived {
        part,
        programs,
        views,
        page,
        controls,
        sliders,
        findings,
        slot_refused,
    })
}

/// What a view keeps while another is the one being handled (see `Inner::select`).
struct Parked {
    view: View,
    panel: Panel,
    cell: (f64, f64),
    host_node: u32,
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
        Live::open_in(name, text, MemorySources::new())
    }

    /// [`Live::open`] with the packages `provider` holds (the run job's files, `crate::sources::sources_of`). The hooks
    /// play on the tree walker.
    pub fn open_in(name: &str, text: &str, provider: MemorySources) -> Result<Option<Live>, String> {
        Live::open_on(name, text, provider, None)
    }

    /// As [`open_in`](Self::open_in), with the hooks played on `compiler` (the run worker's compiled-code engine): a
    /// build it cannot run falls back along the chain (`wb_run::EngineUse`, [`engine`](Self::engine) says which ran
    /// and why), with the same record.
    #[allow(
        unsafe_code,
        reason = "the run borrows the allocation this leaks; `Drop` frees it after the run"
    )]
    pub fn open_on(
        name: &str,
        text: &str,
        provider: MemorySources,
        compiler: Option<CompilerRef<'static>>,
    ) -> Result<Option<Live>, String> {
        Live::open_program(name, text, provider, compiler, None, None)
    }

    /// As [`open_on`](Self::open_on), opening the Program called `program` when the file has one with views (any other name,
    /// or `None`, opens the first).
    #[allow(
        unsafe_code,
        reason = "the run borrows the allocation this leaks; `Drop` frees it after the run"
    )]
    pub fn open_program(
        name: &str,
        text: &str,
        provider: MemorySources,
        compiler: Option<CompilerRef<'static>>,
        c: Option<&'static dyn bench_lir::session::Backend>,
        program: Option<&str>,
    ) -> Result<Option<Live>, String> {
        let owned = Box::into_raw(Box::new(Owned {
            provider,
            name: name.to_owned(),
            text: text.to_owned(),
            compiler,
            c,
            program: program.map(str::to_owned),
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

    /// The package's `page` as the page tree over [`views`](Self::views)' names (`[ui.page]`); `None` when it declares none.
    pub fn page(&self) -> Option<wb_abi::PageCell> {
        self.inner.page.clone()
    }

    /// Every Program of the file the page can open (its language has views), in file order.
    pub fn programs(&self) -> &[String] {
        &self.inner.programs
    }

    /// The views the language offers.
    pub fn views(&self) -> &[ViewInfo] {
        &self.inner.views
    }

    /// The title each view's tab shows, in the order of [`views`](Self::views): its own `///` title, else its name made
    /// readable.
    pub fn view_titles(&self) -> Vec<String> {
        self.inner
            .views
            .iter()
            .map(|v| crate::tab_title::title_of(&v.label, &v.name))
            .collect()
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

    /// The findings the page told the run since its report (a program the browser could not build, WB002), as the one
    /// `SLOTS` request that puts them in the run slot; once, until another comes.
    pub fn take_late(&mut self) -> Option<Request> {
        let run = self.take_late_findings()?;
        let slots = wb_abi::RunSlots {
            run,
            ..wb_abi::RunSlots::default()
        };
        Some(Request::Slots { bytes: slots.encode() })
    }

    /// The late findings when the page has not been told of them yet (once, until another comes).
    pub fn take_late_findings(&mut self) -> Option<Vec<RunDiag>> {
        if self.inner.late_told {
            return None;
        }
        self.inner.late_told = true;
        Some(self.inner.late.clone())
    }

    /// The late findings as they stand, told or not.
    pub fn late_findings(&self) -> &[RunDiag] {
        &self.inner.late
    }

    /// Draws every view in its pane's host (`page::view_host(i)` for view `i`, which the editor core made when the report
    /// named the views), afresh. `first` is the view whose patches come first and which an event naming no view is
    /// handled for.
    pub fn show(&mut self, first: usize) -> Vec<Patch> {
        self.inner.show_all(first)
    }

    /// Plays the files of one pick or drop into the `.file` Control `control` (`[host.file-control]`); the second value
    /// is why nothing was played.
    pub fn give_files(&mut self, control: &str, files: Vec<crate::files::GivenFile>) -> (Reply, Option<String>) {
        self.inner.give_files(control, files)
    }

    /// Whether `node` is an element of the generated controls view.
    pub fn in_form(&self, node: u32) -> bool {
        self.inner.view_of(node).is_some_and(|i| self.inner.views[i].generated)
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

    /// The codes the Controls take, for the page to match a key against (`Request::Keys`): empty when none take a key.
    pub fn key_table(&self) -> wb_abi::KeyTable {
        key_play::table_of(self.inner.keys.map())
    }

    /// Whether the views wait for the page's first gesture (`Request::Locked`): a Control takes a key or a device.
    pub fn locked(&self) -> bool {
        !self.inner.unlocked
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

    /// How many times each view (in the order of [`views`](Self::views)) was drawn: a draw on the inputs it was last
    /// drawn on is skipped and not counted.
    pub fn draws(&self) -> &[u64] {
        &self.inner.draws
    }
}

impl<'a> Inner<'a> {
    fn new(owned: &'a Owned) -> Result<Option<Inner<'a>>, String> {
        let cache = Cache::new(&owned.provider, &owned.name, &owned.text)?;
        let Some(Derived {
            part,
            programs,
            views,
            page,
            controls,
            sliders,
            findings,
            slot_refused,
        }) = derive(&cache.checked(), owned.program.as_deref())
        else {
            return Ok(None);
        };
        let count = views.len();
        let keys = KeyState::owned(controls.clone(), declared_key_map(&controls));
        let source = Source::new(&owned.provider, &owned.name, &owned.text);
        // a display's pacing: the page's frames drive a clocked run (a demand one takes none)
        let options = RunOptions {
            pacing: Pacing::Display,
            // a Program with sound keeps its blocks for the page to pull (`Live::pull_audio`); one without makes none
            collect_audio: true,
            engine: if owned.c.is_some() {
                EngineKind::C
            } else if owned.compiler.is_some() {
                EngineKind::Wasm
            } else {
                EngineKind::Tree
            },
            compiler: owned.compiler,
            c: owned.c,
            // the page hashes at checkpoints, not every step: a 1 MB state costs about 8 ms a hash, and rewind and
            // verification are dev tools at checkpoints (the chapter 2 brief, ruling 6)
            hash_every: HashEvery::Checkpoints,
            ..RunOptions::default()
        };
        let run = Run::start_source(&source, &part, options).map_err(|e| format!("{} {}", e.code, e.message))?;
        // sound needs the page's first gesture to start (a browser refuses an audio context before one)
        let has_sound = run.audio_format().is_some();
        Ok(Some(Inner {
            owned,
            run,
            cache,
            part,
            programs,
            views,
            page,
            chosen: 0,
            parked: (0..count)
                .map(|i| {
                    (i > 0).then(|| Parked {
                        view: View::new(0, range_of(i), VIEW_NODE_SPAN),
                        panel: Panel::new(0, range_of(i), VIEW_NODE_SPAN),
                        cell: DEFAULT_CELL,
                        host_node: 0,
                    })
                })
                .collect(),
            view: View::new(0, range_of(0), VIEW_NODE_SPAN),
            panel: Panel::new(0, range_of(0), VIEW_NODE_SPAN),
            measurer: Measurer::new(),
            cell: DEFAULT_CELL,
            player: Player::new(controls.clone(), controls::Recorder::default()),
            shown: BTreeMap::new(),
            file_notes: BTreeMap::new(),
            picked: BTreeMap::new(),
            built: 0,
            held: Held::new(),
            control_base: None,
            previewing: false,
            unlocked: !controls.iter().any(controls::declares_device) && keys.map().is_empty() && !has_sound,
            keys,
            pad: None,
            log_holds: Default::default(),
            clock_ms: 0.0,
            controls,
            slider_rows: vec![Drawn::default(); sliders.len()],
            sliders,
            params_drawn: false,
            nodes: Nodes::new(CHROME_BASE),
            surfaces: Surfaces::new(),
            canvas_sizes: BTreeMap::new(),
            gpu: Vec::new(),
            host_node: 0,
            desk: GripDesk::new(),
            drags: DragDesk::new(),
            drags_view: 0,
            seen: None,
            drag_base: String::new(),
            rebuilds: 0,
            findings,
            slot_refused,
            late: Vec::new(),
            panel_found: BTreeMap::new(),
            late_told: true,
            program_nodes: BTreeMap::new(),
            driver: Driver::new(),
            audio_underruns: 0,
            audio_drawn: wb_run::Seconds::ZERO,
            seeking: None,
            drawn_on: (0..count).map(|_| None).collect(),
            draws: vec![0; count],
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

    /// Every view's box in its pane's host, each drawn afresh; `first` is drawn first (the patches' order, and the view an
    /// event that names no node is handled for).
    fn show_all(&mut self, first: usize) -> Vec<Patch> {
        let first = first.min(self.views.len().saturating_sub(1));
        self.cancel_drag();
        self.drop_previews();
        self.measurer.abandon();
        self.nodes.take();
        let mut out = Vec::new();
        for i in 0..self.views.len() {
            self.select(i);
            out.push(Patch::Clear {
                id: crate::page::view_host(i),
            });
            let host = self.make_host(crate::page::view_host(i));
            self.enter(host);
        }
        out.extend(self.nodes.take());
        self.select(first);
        out.extend(self.render_all(first));
        out
    }

    /// Makes view `i` the one the fields hold, parking the one they held.
    fn select(&mut self, i: usize) {
        if i == self.chosen {
            return;
        }
        let Some(next) = self.parked[i].take() else { return };
        let out = Parked {
            view: std::mem::replace(&mut self.view, next.view),
            panel: std::mem::replace(&mut self.panel, next.panel),
            cell: std::mem::replace(&mut self.cell, next.cell),
            host_node: std::mem::replace(&mut self.host_node, next.host_node),
        };
        self.parked[self.chosen] = Some(out);
        self.chosen = i;
    }

    /// The view an event on `node` belongs to: by the range its id is in, or a view's box (a panel's size is reported on it).
    fn view_of(&self, node: u32) -> Option<usize> {
        let boxed = |i: usize| match i == self.chosen {
            true => self.host_node,
            false => self.parked[i].as_ref().map_or(0, |p| p.host_node),
        };
        if let Some(i) = (0..self.views.len()).find(|&i| boxed(i) == node && node != 0) {
            return Some(i);
        }
        let slot = node.checked_sub(VIEW_NODE_BASE)? / VIEW_NODE_SPAN;
        let i = slot.checked_sub(FIRST_VIEW_SLOT)? as usize;
        (i < self.views.len()).then_some(i)
    }

    fn is_controls(&self) -> bool {
        self.views.get(self.chosen).is_some_and(|v| v.generated)
    }

    fn is_params(&self) -> bool {
        self.views.get(self.chosen).is_some_and(|v| v.params)
    }

    fn is_panel(&self) -> bool {
        self.views
            .get(self.chosen)
            .is_some_and(|v| v.kind == UiEntryKind::Panel)
    }

    /// The box of the chosen entry, in its pane's host `parent`: a view's is a box its frame is stretched to fill, a panel's
    /// a box the page reports the size of (the panel is solved for it).
    fn make_host(&mut self, parent: u32) -> u32 {
        if self.is_panel() {
            let host = self.nodes.el(parent, "div", &[("class", "wb-panel")]);
            self.nodes.mark_box(host);
            host
        } else if self.is_controls() || self.is_params() {
            self.nodes.el(parent, "div", &[("class", "wb-controls")])
        } else {
            self.nodes.el(parent, "div", &[("class", "wb-view")])
        }
    }

    /// Starts the chosen entry afresh in `host`: nothing of the last is held, and a panel waits for its size.
    fn enter(&mut self, host: u32) {
        let range = range_of(self.chosen);
        self.host_node = host;
        self.view = View::new(host, range, VIEW_NODE_SPAN);
        self.panel = Panel::new(host, range, VIEW_NODE_SPAN);
        self.cell = (0.0, 0.0);
        if let Some(d) = self.drawn_on.get_mut(self.chosen) {
            *d = None;
        }
        if self.is_controls() {
            self.held = Held::new();
        }
        if self.is_params() {
            self.params_drawn = false;
        }
        // the canvases of the last box are gone with it
        self.surfaces.forget_draws(self.chosen as u32);
        self.canvas_sizes
            .retain(|id, _| !(range..range + VIEW_NODE_SPAN).contains(id));
    }

    /// Renders every view on the state in force, `first` first, and leaves the one that was chosen chosen.
    fn render_all(&mut self, first: usize) -> Vec<Patch> {
        self.forget_dropped_files();
        let keep = self.chosen;
        let mut out = Vec::new();
        let order = std::iter::once(first).chain((0..self.views.len()).filter(|&i| i != first));
        // read once: a compiled engine's state is decoded from its memory at each read
        let state = self.run.state();
        for i in order.collect::<Vec<_>>() {
            self.select(i);
            out.extend(self.render(&state));
        }
        self.select(keep);
        out
    }

    /// Renders the chosen entry on the state in force, `state`; a view or panel whose inputs are those it was last drawn
    /// on is not drawn again (it would patch nothing: [`DrawnOn`]).
    fn render(&mut self, state: &bench_eval::Val) -> Vec<Patch> {
        if self.is_params() {
            return self.render_params();
        }
        let base = self.in_force();
        let Some(name) = self.views.get(self.chosen).map(|v| v.name.clone()) else {
            return Vec::new();
        };
        let host_id = self.host_node;
        if host_id == 0 {
            return Vec::new();
        }
        let owned = self.owned;
        if let Err(e) = self.cache.on(&self.run, &owned.provider, &owned.name, &base) {
            return self.stopped(host_id, &e);
        }
        let chosen = self.chosen;
        let key = (!self.is_controls()).then(|| {
            let range = range_of(chosen);
            let inputs = Inputs {
                text: &base,
                // the run's package files are the ones it opened with, for its whole life
                files: "",
                cell: self.cell,
                canvases: self
                    .canvas_sizes
                    .range(range..range + VIEW_NODE_SPAN)
                    .map(|(id, size)| (*id, *size))
                    .collect(),
                params: self.cache.set(),
            };
            DrawnOn::new(
                &self.cache.checked(),
                &name,
                inputs,
                state,
                self.drawn_on[chosen].as_ref(),
            )
        });
        if let (Some(now), Some(was)) = (&key, &self.drawn_on[chosen])
            && now.same(was)
        {
            return Vec::new();
        }
        self.drawn_on[chosen] = None;
        self.draws[chosen] += 1;
        match self.draw_chosen(&name, host_id, state) {
            Ok(patches) => {
                self.drawn_on[chosen] = key;
                patches
            }
            // a view that stopped is drawn again at the next chance, when it may draw
            Err(e) => self.stopped(host_id, &e),
        }
    }

    /// Draws the chosen entry, named `name`, in its box `host_id` on `state`; why it cannot be drawn.
    fn draw_chosen(&mut self, name: &str, host_id: u32, state: &bench_eval::Val) -> Result<Vec<Patch>, String> {
        let ck = self.cache.checked();
        let part = self.part.clone();
        let pv = self
            .cache
            .with(|_, p| p.program_value(&part).cloned())
            .ok_or("the Program is gone")?;
        if self.is_controls() {
            return Ok(self.render_controls(host_id));
        }
        if self.is_panel() {
            let controls = self.controls.clone();
            let read = draw_panel(&mut self.host(), &part, name, state, &pv, &controls)?;
            let outcome = self.panel.render(read, self.cell, &mut self.measurer);
            return Ok(self.panel_patches(outcome, host_id));
        }
        let drawn = self.cache.with(|ck, p| draw(ck, p, &part, name, state, &pv))?;
        let mut view = std::mem::replace(
            &mut self.view,
            View::new(host_id, range_of(self.chosen), VIEW_NODE_SPAN),
        );
        // a view that trapped left a stopped banner in the box, and the fresh view does not know it: clear the box first,
        // so the banner goes with the tree made again in it (leaf xCyZ7k)
        let banner = view.dom().is_none();
        let shown = {
            let controls = self.controls.clone();
            let mut host = self.host();
            show(&mut view, &ck, &mut host, &drawn, &controls)
        };
        self.view = view;
        let (mut patches, _findings) = shown?;
        if banner {
            patches.insert(0, Patch::Clear { id: host_id });
        }
        self.draw_surfaces();
        Ok(patches)
    }

    /// Asks the page to draw each canvas of the shown view that is sized and whose inputs changed.
    fn draw_surfaces(&mut self) {
        let out = {
            let ck = self.cache.checked();
            let sizes = &self.canvas_sizes;
            self.surfaces
                .update(self.chosen as u32, &ck, &self.view, &|id| sizes.get(&id).copied())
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
        // a Control with `to:` shows the literal its target holds now, which a preview, a commit and an undo each move
        let base = self.in_force();
        let controls = self.controls.clone();
        let mut targets = self.host().target_fields(&base, &controls);
        // a Control with `shows:` shows the state's value after each step (`[control.shows]`); one on an optional target
        // shows it as the Program's pick while the target is `none` (`[control.auto]`)
        let state = self.run.state();
        let ck = self.cache.checked();
        for c in controls.iter().filter(|_| !self.previewing) {
            let read = c
                .shows
                .as_deref()
                .and_then(|path| wb_ui::controls_read::state_field(&ck, &state, path));
            if read.is_none() {
                continue;
            }
            if let Some(f) = c.shown_of(targets.get(&c.name).cloned(), read) {
                targets.insert(c.name.clone(), f);
            }
        }
        let rendered = {
            let shown_map = &self.shown;
            let shown = |c: &str, k: Option<&str>| {
                targets
                    .get(c)
                    .filter(|_| k.is_none())
                    .or_else(|| shown_map.get(&(c.to_owned(), k.map(str::to_owned))))
                    .cloned()
            };
            let notes = &self.file_notes;
            let node = controls_view_noted(&self.controls, &shown, &|c| notes.get(c).cloned());
            let value = value_of(&self.controls, &shown);
            let options = options_of(&self.controls, &shown);
            let opts = Options {
                value_of: Some(&value),
                options_of: Some(&options),
                files: Some(&self.controls),
                ..Options::default()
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
        // a solve that came to something (not one waiting for widths, nor one with no size) says what it found
        if !matches!(outcome, PanelOutcome::Idle | PanelOutcome::Waiting) {
            self.panel_solved();
        }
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
        if matches!(ev.kind, event::KEY_DOWN | event::KEY_UP | event::BLUR) {
            return self.key_event(ev);
        }
        if let Some(reply) = self.params_event(ev) {
            return reply;
        }
        // the view the node belongs to is the one the event is for; a pointer that holds a drag, whose release names a node
        // no view knows, stays with the view that began it
        let named = if ev.target >= VIEW_NODE_BASE {
            ev.target
        } else {
            ev.node
        };
        if let Some(i) = self.view_of(named).or_else(|| self.view_of(ev.node)) {
            self.select(i);
        }
        if ev.kind == event::RESIZE {
            let host = self.host_node;
            let patches = if self.is_panel() && host == ev.node {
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
        if ev.kind == event::ACTIVATE && self.drags.swallows() {
            return Reply::default();
        }
        // a press that only took back a drag whose release was lost plays its cancel here and goes on: the press itself
        // belongs to the other gestures too (a Grip, a hold, another handle)
        let mut carried = Reply::default();
        if let Some((reply, taken)) = self.record_drag_event(ev) {
            if taken {
                return reply;
            }
            carried = reply;
        }
        // a hold's press, slide, release or lost pointer (`[gesture.hold]`); a pointer that holds one is this view's whatever node
        // its release names
        if matches!(
            ev.kind,
            event::POINTER_DOWN | event::POINTER_MOVE | event::POINTER_UP | event::POINTER_CANCEL
        ) {
            let held = self.held.holds_pointer(ev.pointer);
            let routed = self.held.route(&self.controls, &self.view, ev);
            if !routed.is_empty() {
                let mut reply = self.play_routed(routed, wb_ui::hold_marks::Source::Pointer(PAGE_POINTER));
                merge_carried(&mut reply, &carried);
                return reply;
            }
            if held {
                return carried;
            }
        }
        if ev.kind == event::ACTIVATE
            && let Some(mut reply) = self.set_click(ev)
        {
            merge_carried(&mut reply, &carried);
            return reply;
        }
        let Some(pe) = PointerEvent::from_abi(ev) else {
            return carried;
        };
        let ck = self.cache.checked();
        let grip = (pe.phase == Phase::Down)
            .then(|| grip_at(&self.view, pe.target, &|g| read_move(&ck, g).ok()))
            .flatten()
            // a Control's `step` snaps the drag as the Control's slider would, when the gesture declares none
            .map(|(_, m)| with_control_step(m, &self.controls));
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
            Outcome::Released(Released::Committed { to, .. }) => {
                reply.commit = Some(commit_of(None, &self.drag_base, &to.text));
                reply.patches = self.render_all(self.chosen);
            }
            Outcome::Released(Released::Refused(_)) | Outcome::Cancelled => {
                reply.patches = self.render_all(self.chosen)
            }
            _ => {}
        }
        reply.wake = self.desk.is_dragging();
        merge_carried(&mut reply, &carried);
        reply
    }

    /// A pointer event of a record drag in the shown view (`[drag.record]`); `None` for any other. The `bool` says whether
    /// the event is the drag desk's alone: `false` is a press that only took back a drag whose release was lost, which the
    /// caller plays here and then handles as the press of the other gestures too.
    fn record_drag_event(&mut self, ev: &Event) -> Option<(Reply, bool)> {
        // the frame is read at the press, which the drag then keeps
        let extent = (ev.kind == event::POINTER_DOWN).then(|| self.extent()).flatten();
        let viewport = self.seen.as_ref().map(viewport_of);
        let ck = self.cache.checked();
        let (routed, taken) = self.drags.pointer(&ck, &self.view, ev, extent, viewport.as_ref())?;
        if ev.kind == event::POINTER_DOWN {
            self.drags_view = self.chosen;
        }
        Some((self.play_drag(routed), taken))
    }

    fn play_drag(&mut self, routed: Vec<Routed>) -> Reply {
        let mut reply = if routed.is_empty() {
            Reply::default()
        } else {
            self.play_routed(routed, wb_ui::hold_marks::Source::Pointer(PAGE_POINTER))
        };
        reply.wake |= self.drags.is_held();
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
                Click::Press(_) => reply = self.play_event(ev),
                Click::Nothing => {}
            },
            // a slider's drag plays on the element it began on, and nothing once a redraw lost it (`Panel::slide`)
            event::INPUT | event::CHANGE_VALUE if self.panel.slide(ev.target, ev.kind == event::CHANGE_VALUE) => {
                reply = self.play_event(ev)
            }
            _ => {}
        }
        // a drag a redraw lost takes its preview back, as a release with no commit does
        if self.panel.take_lost_drag() {
            self.drop_previews();
            reply.patches.extend(self.render_all(self.chosen));
            reply.wake = self.previewing || self.player.gestures_open();
        }
        reply
    }

    /// The panel's host changed size (or was first measured): the panel is solved again.
    fn resize(&mut self, width: f64, height: f64) -> Vec<Patch> {
        if !self.is_panel() {
            return Vec::new();
        }
        self.cell = (width, height);
        if width == 0.0 && height == 0.0 {
            self.panel_hidden();
        }
        let host = self.host_node;
        let outcome = self.panel.resize(self.cell, &mut self.measurer);
        self.panel_patches(outcome, host)
    }

    /// The page's answer to a measure request. A panel is solved again only for an answer to the ask in flight (the
    /// strings it waits for): `Panel::settle` counts every round that still misses, so settling on a stale answer
    /// would burn a panel's rounds.
    fn measured(&mut self, bytes: &[u8]) -> Result<Vec<Patch>, MeasureDecodeError> {
        if !self.measurer.answer(bytes)? {
            return Ok(Vec::new());
        }
        // every panel that waited for widths is solved again
        let keep = self.chosen;
        let mut out = Vec::new();
        for i in 0..self.views.len() {
            self.select(i);
            if self.is_panel() {
                let host = self.host_node;
                let outcome = self.panel.settle(&mut self.measurer);
                out.extend(self.panel_patches(outcome, host));
            }
        }
        self.select(keep);
        Ok(out)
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
        if self.drags.is_held() {
            let keep = self.chosen;
            self.select(self.drags_view);
            let routed = self.drags.flush(&self.cache.checked(), &self.view);
            self.select(keep);
            reply = self.play_drag(routed);
        }
        if self.previewing {
            self.flush_controls(&mut reply);
        }
        if self.player.gestures_open() {
            self.settle_devices(&mut reply);
        }
        if matches!(flushed, Flushed::Previewed) {
            reply.patches.extend(self.render_all(self.chosen));
        }
        // not an assignment: an open device gesture (`settle_devices`) keeps the frames going too
        reply.wake |= self.desk.is_dragging();
        reply
    }

    /// The frame extent the chosen view was last drawn in, which the desk holds a pointer's frame by.
    fn extent(&mut self) -> Option<wb_ui::node::Extent> {
        let base = self.in_force();
        let name = self.views.get(self.chosen).map(|v| v.name.clone())?;
        let part = self.part.clone();
        let owned = self.owned;
        self.cache.on(&self.run, &owned.provider, &owned.name, &base).ok()?;
        let state = self.run.state();
        let pv = self.cache.with(|_, p| p.program_value(&part).cloned())?;
        self.cache
            .with(|ck, p| draw(ck, p, &part, &name, &state, &pv))
            .ok()?
            .extent
    }
}

/// The reply of the event that followed a taken-back drag's cancel keeps what that cancel's play owes: its patches and
/// whether a frame is owed. A commit belongs to the event itself and is never carried.
fn merge_carried(reply: &mut Reply, carried: &Reply) {
    reply.patches.extend(carried.patches.iter().cloned());
    reply.wake |= carried.wake;
}

/// What a release is judged against: the page's viewport.
pub(crate) fn viewport_of(s: &Seen) -> Rect {
    let [left, top, right, bottom] = s.viewport.map(f64::from);
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

/// The one edit of `file` (`None`: the Program) that turns `base` into `text`, in the editor's UTF-16 units.
pub(crate) fn commit_of(file: Option<String>, base: &str, text: &str) -> Commit {
    let (start, old_end, new_end) = diff(base, text, 0);
    let units = |s: &str| s.encode_utf16().count() as u32;
    Commit {
        file,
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
