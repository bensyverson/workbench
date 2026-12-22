//! A workbench file in the page (leaf 4jWnye): its composed run (`wb_run::WorkbenchRun`), opened by the run worker's
//! session in place of the single Program's run when the settled text holds a workbench. Each cell of the workbench's
//! page tree (`[wb.page]`) is a pane, named for what it shows: a part by its name (its `text` hook, `[wb.page-text]`), a
//! generated view by its word with the dot (`.controls`, `.text`, ...), so the two never collide. `.controls` (and
//! `.params`) shows the workbench's sliders, which play into the run. A settled edit is taken in place by the run's
//! `rebuild_now`, or refused for a new run. The run borrows its texts, so a `LiveBench` owns them in one leaked
//! allocation it frees when it drops, as `Live` does.

mod actions;
mod audio;
mod control_to;
mod grips;
mod panel_play;
mod pending_commit;
mod places;
mod query;
mod record_drag;
mod version;
pub use places::{Place, layer_box, layer_px};
pub use query::PaneShows;

use crate::live::{CHROME_BASE, Commit, FIRST_VIEW_SLOT};
use crate::live_bench_layer::LayerPane;
use crate::live_bench_views::PartControls;
use crate::live_host::Cache;
use crate::nodes::Nodes;
use crate::page;
use crate::session_run::log_kind;
use crate::slider_row::{Drawn, Slider};
use crate::sources::sources_of;
use crate::tab_title::{readable, title_of, told_apart};
use bench_check::{FileId, SourceProvider, UiEntryKind, check};
use bench_eval::{Budget, Program};
use grips::parts;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use version::Version;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event, severity};
use wb_abi::{Event, MeasureDecodeError, PageCell, Patch, Request, RunDiag, RunFile, RunJob, Seen};
use wb_base::{Severity, Value};
use wb_run::composed::{Cell, Hits, WireRec};
use wb_run::{
    Clock, CompilerRef, Composed, Driver, EngineKind, HashEvery, Pacing, RunError, RunOptions, Source, StateFate,
    Taken, WorkbenchRun,
};
use wb_ui::controls::Kind;
use wb_ui::drag_desk::DragDesk;
use wb_ui::grip_desk::GripDesk;
use wb_ui::grips::Basis;
use wb_ui::measure::Measurer;

/// How many instants one input's crossings may run in one go (see [`run_crossings`]).
const CROSSINGS_PER_EVENT: usize = 1000;

/// The instants a demand workbench's wires cross into, run after an input: a delayed wire's record crosses a
/// millisecond after the instant that sent it (`[wb.self-loop]`), and a record left in a part's queue past its max
/// crosses the same way (wb-run's `WorkbenchRun`). A workbench of demand parts that plays no sound takes no display
/// frames, so nothing else would run those instants: left pending, they wait for the next input, while `wb play`
/// runs every instant that is due. Bounded: a workbench whose parts emit forever in a loop would never settle, so
/// the crossings run at most [`CROSSINGS_PER_EVENT`]. The answer says whether they settled: `false` — the budget
/// ran out with instants still due — is a delayed loop that does not settle, which the caller records for the
/// page to say ([`LiveBench::take_unsettled`]), as `wb play` reports a conflict at its own 100_000-instant cap.
/// A clocked workbench's crossings run on its display frames, so it answers `true` without running any.
pub(crate) fn run_crossings(run: &mut WorkbenchRun<'_>) -> bool {
    let clocked = run.audio_format().is_some()
        || run
            .part_names()
            .iter()
            .any(|name| run.part(name).is_some_and(|part| part.clock() != Clock::Demand));
    if clocked {
        return true;
    }
    for _ in 0..CROSSINGS_PER_EVENT {
        if run.step().is_none() {
            return true;
        }
    }
    // the budget ran out: instants still due are a loop that did not settle; one that settled exactly at
    // the budget leaves none (the question `wb play` asks at its cap)
    run.next_instant().is_none()
}

/// The page's code for a delayed feedback loop whose crossings ran their budget with instants still due:
/// the loop did not settle, and its crossings stay pending for the next input.
pub const UNSETTLED_LOOP: &str = "WB010";

/// A delayed feedback loop that did not settle within its crossing budget: the wires whose crossings ran
/// it, as `from → to`, in the order the composition writes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unsettled {
    /// The wires that carry the loop, or the delayed wires when no loop is among them.
    wires: Vec<String>,
    /// Whether the wires named form a loop (a cycle among the delayed wires), not merely a chain.
    cycle: bool,
}

impl Unsettled {
    /// The wires that carry a loop that did not settle: the delayed wires a loop of delayed wires joins —
    /// a wire is of the loop when its far end reaches its own part through the delayed wires. A chain of
    /// delayed wires with no loop names them all, unlabelled a loop; a workbench with no delayed wire
    /// names none.
    fn of(wires: &[WireRec]) -> Unsettled {
        // a wire end is the handle as the file writes it (`sender.out.pong`); its part is the first segment
        fn part_of(end: &str) -> &str {
            end.split('.').next().unwrap_or(end)
        }
        let delayed: Vec<&WireRec> = wires.iter().filter(|w| w.delay).collect();
        let named = |w: &WireRec| format!("{} → {}", w.from, w.to);
        let on_loop: Vec<String> = delayed
            .iter()
            .copied()
            .filter(|w| {
                // the wire is of the loop when its far end reaches its own through the delayed wires
                let (from, to) = (part_of(&w.from), part_of(&w.to));
                let mut seen = vec![to];
                let mut queue = vec![to];
                while let Some(x) = queue.pop() {
                    if x == from {
                        return true;
                    }
                    for next in delayed.iter().filter(|o| part_of(&o.from) == x).map(|o| part_of(&o.to)) {
                        if !seen.contains(&next) {
                            seen.push(next);
                            queue.push(next);
                        }
                    }
                }
                false
            })
            .map(named)
            .collect();
        let (wires, cycle) = if on_loop.is_empty() {
            (delayed.iter().copied().map(named).collect(), false)
        } else {
            (on_loop, true)
        };
        Unsettled { wires, cycle }
    }

    /// What the page says of it, as one line: the budget it ran out of, the wires that carry it, and what
    /// becomes of the crossings.
    pub(crate) fn message(&self) -> String {
        let named = if self.wires.is_empty() {
            String::new()
        } else if self.cycle {
            format!(" The loop: {}.", self.wires.join(", "))
        } else {
            format!(" The delayed wires: {}.", self.wires.join(", "))
        };
        let did = if self.cycle {
            "the delayed loop did not settle"
        } else {
            "the crossings did not settle"
        };
        format!(
            "the crossings ran their {}-instant budget with instants still due: {did}.{named} The crossings stay pending; the next input runs them on.",
            CROSSINGS_PER_EVENT
        )
    }

    /// What to do of it, as one line: the Diagnostics row's tip.
    pub(crate) fn tip(&self) -> String {
        "make a part of the loop stop answering (answer once, or damp its answer), or drop `delay:` from one of its wires, so its values settle".to_owned()
    }
}

/// One view of a view cell or a stack: what `LayerPane` is made from.
#[derive(Clone, Debug, PartialEq)]
struct LayerSpec {
    part: String,
    view: String,
    hits: Hits,
    place: Option<(Vec<f64>, Vec<f64>)>,
}

/// What a pane shows.
#[derive(Clone, Debug, PartialEq)]
enum Shows {
    /// The sliders and the parts' Controls (`.controls`).
    Controls,
    /// A view cell, or a stack of views (`[wb.views]`, `[wb.stack]`): its layers, the first at the bottom.
    Layers(Vec<LayerSpec>),
    /// A part's `text` hook.
    Part(String),
    /// The sliders (`.params`).
    Sliders,
    /// Every part's text (`.text`).
    Texts,
    /// Every part's state (`.state`).
    States,
    /// A generated view the page does not draw yet: its word.
    NotYet(String),
}

/// A node whose text follows the run: what it shows.
#[derive(Clone, Debug)]
enum Follows {
    Pane(usize),
}

struct Owned {
    /// The files the run opened with.
    opened: Version,
    /// The version in force (`None`: `opened`).
    now: RefCell<Option<*const Version>>,
    /// The versions a later edit or a gesture brought, each kept until the run is gone, since the parts' builds and a
    /// rewind across the edit read them; save one a refused edit just held (`release`), which nothing has read.
    #[allow(
        clippy::vec_box,
        reason = "the box keeps each version where it is while the list grows"
    )]
    versions: RefCell<Vec<Box<Version>>>,
    name: String,
    text: String,
    /// The page's compiled-code engine the parts play their hooks on (`EngineKind::Wasm`); `None` plays them on the
    /// tree walker.
    compiler: Option<CompilerRef<'static>>,
    /// The C engine the parts play on instead (`wb run --engine c`).
    c: Option<&'static dyn bench_lir::session::Backend>,
}

impl Owned {
    /// The version in force.
    #[allow(unsafe_code, reason = "reads a version `hold` keeps for as long as `self` lives")]
    fn now(&self) -> &Version {
        match *self.now.borrow() {
            // SAFETY: only `hold`'s boxes are stored here, and the list keeps them until `self` drops; `release` never
            // drops the one in force.
            Some(v) => unsafe { &*v },
            None => &self.opened,
        }
    }

    /// The name of the version in force.
    fn version(&self) -> String {
        self.now().label.clone()
    }

    /// The package files in force.
    fn provider(&self) -> &dyn SourceProvider {
        self.now()
    }

    fn set_version(&self, v: &Version) {
        *self.now.borrow_mut() = (!std::ptr::eq(v, &self.opened)).then_some(v as *const Version);
    }

    /// The version `files` make, not held: the opened files as a Version when they are the opened ones', else
    /// a new one derived here. A caller that may refuse (a retext, a gesture's write) derives its candidate here
    /// and gives it to [`hold`](Self::hold) only once every refusal check that needs none has passed, so a
    /// refusal boxes no Version (leaf IS9AOD).
    fn candidate(&self, files: Vec<RunFile>) -> Version {
        if self.opened.is_files_of_opened(&files) {
            return Version::opened(files);
        }
        self.opened.derive(version_label(&files), files)
    }

    /// The version `cand` makes, held for as long as `self` lives: the opened one when `cand` is it or holds the
    /// opened files', the held one when its name is theirs, else a box of `cand`'s files. Only a caller whose
    /// refusal checks have all passed reaches this: a refused edit holds none (leaf IS9AOD).
    fn hold(&self, cand: &Version) -> &Version {
        if cand.label.is_empty() {
            return &self.opened;
        }
        if let Some(v) = self.find(&cand.label) {
            return v;
        }
        let boxed = Box::new(self.opened.derive(cand.label.clone(), cand.files()));
        self.versions.borrow_mut().push(boxed);
        self.find(&cand.label).expect("held just now")
    }

    /// Drops the version `label` `hold` just kept, for a caller whose edit the run's own `prepare_rebuild_in`
    /// refused: that check judges the parts on the version's files, so it runs after the version is held (leaf
    /// IS9AOD). The caller has taken the version back from the run (`remove_version`) and holds no borrow of it.
    fn release(&self, label: &str) {
        debug_assert!(self.now().label != label, "the version in force cannot be released");
        self.versions.borrow_mut().retain(|v| v.label != label);
    }

    /// Each version a rebuild in `log` names, with its files that differ from those the run opened with
    /// (`WorkbenchRecord::versions`).
    fn record_versions(&self, log: &[wb_run::Input]) -> Vec<wb_run::RecordVersion> {
        let mut out: Vec<wb_run::RecordVersion> = Vec::new();
        for i in log {
            if i.kind != wb_run::InputKind::Rebuild || out.iter().any(|v| v.version == i.name) {
                continue;
            }
            let Some(v) = self.find(&i.name).filter(|v| v.label != self.opened.label) else {
                continue;
            };
            out.push(wb_run::RecordVersion {
                version: i.name.clone(),
                files: v.differing(),
            });
        }
        out
    }

    /// The version named `label`, if one is held: the opened one by its name (empty), or one `hold` keeps.
    #[allow(
        unsafe_code,
        reason = "hands out a borrow of a boxed value the list keeps until `self` drops"
    )]
    fn find(&self, label: &str) -> Option<&Version> {
        if label == self.opened.label {
            return Some(&self.opened);
        }
        let list = self.versions.borrow();
        let at: *const Version = &**list.iter().find(|v| v.label == label)?;
        // SAFETY: a box is never moved out of the list, and its contents stay where they are when the list grows; the
        // list drops with `self`. The one box removed early is `release`'s, which only `take_text_in` drops, right after
        // it held it, once the run has given it back and before any borrow of it is kept.
        Some(unsafe { &*at })
    }

    /// Every Version this holds — the one it opened with and each `hold` has kept — as their count and the total
    /// bytes of file text they store (a Version stores only the files that differ from the opened ones). Read by the
    /// C8KSPq test (`tests/it/live_bench_memory.rs`), which holds what a long drag on a package literal keeps.
    fn held(&self) -> (usize, usize) {
        let list = self.versions.borrow();
        let bytes = list.iter().map(|v| v.stored_bytes()).sum::<usize>() + self.opened.stored_bytes();
        (list.len() + 1, bytes)
    }
}

/// The name a version of the package files goes by in the run's log: a hash of what the files say.
fn version_label(files: &[RunFile]) -> String {
    let mut held = Vec::new();
    for f in files {
        held.extend_from_slice(f.path.as_bytes());
        held.push(0);
        held.extend_from_slice(&f.bytes);
        held.push(0);
    }
    format!("files-{}", &wb_base::sha256_hex(&held)[..16])
}

struct Inner<'a> {
    run: WorkbenchRun<'a>,
    composed: Composed,
    names: Vec<String>,
    shows: Vec<Shows>,
    page: Option<PageCell>,
    sliders: Vec<Slider>,
    /// The elements of each slider's row, by slider.
    slider_rows: Vec<Drawn>,
    owned: &'a Owned,
    /// The Programs of the text in force, which the parts' views and Controls are called on.
    cache: Cache<'a>,
    /// The Grips of the views: one drag at a time over the whole page, the layer it began in, the text in force when it
    /// began (its edit is described against it), the edit it made (once, for the editor core) and how many rebuilds the
    /// Grip host made.
    desk: GripDesk,
    /// The views' record drags, and the layer the one held is in.
    drags: DragDesk,
    drags_layer: (usize, usize),
    drag_layer: Option<(usize, usize)>,
    /// The text and package files a Grip's drag began on.
    drag_base: Basis,
    rebuilds: usize,
    /// The page's viewport at the pointer-up being handled (`LiveBench::event_seen`), used once.
    seen: Option<Seen>,
    /// The widths the page measured for the panels' strings.
    measurer: Measurer,
    /// The layers of each pane that shows views, by pane.
    layers: Vec<Vec<LayerPane>>,
    /// The parts' Controls as one form, in the `.controls` pane.
    part_controls: Option<PartControls>,
    /// Whether the page has had its first gesture (a Control that takes a key waits for it).
    unlocked: bool,
    /// The next view number: each view and form takes node ids from its own range.
    next_view: u32,
    /// Audio out: the underruns the page's device has counted, and the T the panes were last drawn at.
    audio_underruns: u64,
    audio_drawn: wb_run::Seconds,
    /// The nodes whose text follows the run, and the text each was last given.
    following: Vec<(u32, Follows, String)>,
    nodes: Nodes,
    driver: Driver,
    findings: Vec<RunDiag>,
    /// The part of `findings` the packages' `label:` functions give; it follows the files, not the text.
    label_findings: Vec<RunDiag>,
    text: String,
    /// The run's fault as the page says it: its node (made on the first pane's host when first needed) and its words,
    /// empty when there is none.
    fault: Option<(u32, String)>,
    /// The slider drag in flight: its preview is in force, its release commits it.
    drag: Option<Drag<'a>>,
    /// The edit a release made, for the editor core.
    commit: pending_commit::PendingCommit,
    /// Why a slider's last write was refused, by slider.
    refused: BTreeMap<String, String>,
    /// How many builds of each part `replay_picks` has judged.
    built: BTreeMap<String, usize>,
    /// The form stopped naming a dropped file since it was last drawn (`replay_picks`).
    forgot: bool,
    /// The last crossings run ran out of its budget with instants still due: a delayed feedback loop that
    /// did not settle. A crossings run that settles takes it back; a rebuild clears it with the run.
    unsettled: bool,
    /// Crossings runs since the last [`Inner::take_unsettled`] that ran out of their budget with instants
    /// still due: the commands that made them each say so.
    unsettled_runs: usize,
}

/// What a gesture moves, for the one gesture the page holds at a time.
#[derive(Clone, Debug, PartialEq)]
enum DragBy {
    Slider(usize),
    /// A part's Control with `to:`, by the address it writes.
    Control(String),
}

/// A slider's or a Control's gesture whose literal is written into the text in force, and the text and package files it
/// began on.
struct Drag<'a> {
    by: DragBy,
    base: String,
    files: &'a Version,
    /// The log entry of the drag's last preview: a release that logs no rebuild of its own stands for its commit.
    last_preview: Option<usize>,
    /// Whether the release logged a rebuild of its own, which is then the drag's counted entry.
    release_logged: bool,
}

/// The composed run of a workbench file and its panes.
pub struct LiveBench {
    inner: ManuallyDrop<Inner<'static>>,
    owned: NonNull<Owned>,
}

impl Drop for LiveBench {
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

/// A composed workbench text: its record and the composition's warnings in the file.
struct Composition {
    composed: Composed,
    findings: Vec<RunDiag>,
    /// The first states composing evaluated, which the run started on the same text takes.
    first: wb_run::FirstStates,
}

/// Whether `job`'s text is a workbench file. One that does not check is taken at its word: it uses `workbench`, and the
/// kept log opens no Program's run.
pub(crate) fn is_workbench_file(job: &RunJob) -> bool {
    let provider = sources_of(&job.files);
    let ck = check(&job.name, &job.text, &provider);
    if ck.ok() {
        let built = Program::build(&ck, Budget::default());
        return built.is_ok_and(|b| !wb_workbench::workbenches(&ck, &b.program).is_empty());
    }
    let uses = bench_syntax::parse(&job.text).file.uses;
    uses.iter().any(|u| !u.is_file && u.path == "workbench")
        && !job.log.entries.iter().any(|e| e.kind == log_kind::START)
}

/// Composes the first workbench of `text`. `Ok(None)` when it holds none; the message when it holds one that does not
/// compose (the composition's first error).
fn compose_text(provider: &dyn SourceProvider, name: &str, text: &str) -> Result<Option<Composition>, String> {
    let ck = check(name, text, provider);
    if !ck.ok() {
        return Ok(None);
    }
    let Ok(mut built) = Program::build(&ck, Budget::default()) else {
        return Ok(None);
    };
    let Some(wb) = wb_workbench::workbenches(&ck, &built.program).into_iter().next() else {
        return Ok(None);
    };
    let c = wb_workbench::compose(&ck, &mut built.program, &wb);
    if let Some(e) = c.diagnostics.iter().find(|d| d.diagnostic.severity == Severity::Error) {
        return Err(format!("{} {}", e.diagnostic.code, e.diagnostic.message));
    }
    let composed = c
        .record
        .ok_or_else(|| format!("the workbench `{wb}` does not compose"))?;
    let mut findings: Vec<RunDiag> = c
        .diagnostics
        .iter()
        .filter(|d| d.file == FileId(0))
        .map(|d| RunDiag {
            start: d.diagnostic.range.start as u32,
            end: d.diagnostic.range.end as u32,
            severity: severity::WARNING,
            code: d.diagnostic.code.clone(),
            message: d.diagnostic.message.clone(),
            tip: d.diagnostic.tip.clone(),
        })
        .collect();
    // what the parts' languages' `check` warns of, at its place in the workbench file
    findings.extend(crate::build_findings::entry_diags(&built.warnings));
    Ok(Some(Composition {
        composed,
        findings,
        first: c.first,
    }))
}

/// The pane a cell names, and the cell as the report carries it; `None` for a cell that is no pane of the run's.
fn pane_of(word: &str) -> Option<Shows> {
    match word {
        "editor" | "diagnostics" => None,
        "controls" => Some(Shows::Controls),
        "params" => Some(Shows::Sliders),
        "text" => Some(Shows::Texts),
        "state" => Some(Shows::States),
        other => Some(Shows::NotYet(other.to_owned())),
    }
}

/// The page tree over pane names, collecting each pane in reading order.
fn tree_of(c: &Cell, names: &mut Vec<String>, shows: &mut Vec<Shows>) -> PageCell {
    let items = |items: &[(f64, Cell)], names: &mut Vec<String>, shows: &mut Vec<Shows>| {
        items
            .iter()
            .map(|(share, cell)| (((share * 1000.0).round().max(1.0)) as u32, tree_of(cell, names, shows)))
            .collect()
    };
    match c {
        Cell::Part(p) => {
            names.push(p.clone());
            shows.push(Shows::Part(p.clone()));
            PageCell::Pane(p.clone())
        }
        Cell::PartView { part, view } => {
            let name = format!("{part}.view.{view}");
            names.push(name.clone());
            shows.push(Shows::Layers(vec![LayerSpec {
                part: part.clone(),
                view: view.clone(),
                hits: Hits::Marked,
                place: None,
            }]));
            PageCell::Pane(name)
        }
        Cell::Stack(layers) => {
            let name = layers
                .iter()
                .map(|l| format!("{}.view.{}", l.part, l.view))
                .collect::<Vec<_>>()
                .join(" + ");
            names.push(name.clone());
            shows.push(Shows::Layers(
                layers
                    .iter()
                    .map(|l| LayerSpec {
                        part: l.part.clone(),
                        view: l.view.clone(),
                        hits: l.hits,
                        place: l.place.clone(),
                    })
                    .collect(),
            ));
            PageCell::Pane(name)
        }
        Cell::View(word) => {
            let name = format!(".{word}");
            if let Some(s) = pane_of(word) {
                names.push(name.clone());
                shows.push(s);
            }
            PageCell::Pane(name)
        }
        Cell::Row(xs) => PageCell::Row(items(xs, names, shows)),
        Cell::Column(xs) => PageCell::Column(items(xs, names, shows)),
        Cell::Tabs(xs) => PageCell::Tabs(xs.iter().map(|c| tree_of(c, names, shows)).collect()),
    }
}

/// The tree without the panes past `page::MAX_VIEWS` of `names` (the ones the session does not open), so no cell names a
/// pane with no slot; a row or column left empty goes too.
fn clip(tree: Option<PageCell>, names: &[String]) -> Option<PageCell> {
    fn go(c: PageCell, dropped: &[&String]) -> Option<PageCell> {
        let keep = |items: Vec<(u32, PageCell)>| -> Vec<(u32, PageCell)> {
            items
                .into_iter()
                .filter_map(|(s, c)| go(c, dropped).map(|c| (s, c)))
                .collect()
        };
        match c {
            PageCell::Pane(n) if dropped.contains(&&n) => None,
            PageCell::Pane(n) => Some(PageCell::Pane(n)),
            PageCell::Row(xs) => Some(keep(xs)).filter(|v| !v.is_empty()).map(PageCell::Row),
            PageCell::Column(xs) => Some(keep(xs)).filter(|v| !v.is_empty()).map(PageCell::Column),
            PageCell::Tabs(xs) => {
                let v: Vec<PageCell> = xs.into_iter().filter_map(|c| go(c, dropped)).collect();
                (!v.is_empty()).then_some(PageCell::Tabs(v))
            }
        }
    }
    let (kept, past) = names.split_at(names.len().min(page::MAX_VIEWS));
    let dropped: Vec<&String> = past.iter().filter(|n| !kept.contains(n)).collect();
    tree.and_then(|t| go(t, &dropped))
}

impl LiveBench {
    /// Opens the workbench file `text` (named `name`, its packages' files `files`, a job's) if it checks and holds a
    /// workbench.
    /// `Ok(None)` when it holds none; the message when it holds one that does not compose or whose run will not start.
    /// Its parts play their hooks on the tree walker.
    pub fn open(name: &str, text: &str, files: &[RunFile]) -> Result<Option<LiveBench>, String> {
        LiveBench::open_on(name, text, files, None)
    }

    /// As [`open`](Self::open), with the parts' hooks played on `compiler` (the run worker's compiled-code engine):
    /// a part whose build it cannot run falls back along the chain (`wb_run::EngineUse`), with the same record.
    #[allow(
        unsafe_code,
        reason = "the run borrows the allocation this leaks; `Drop` frees it after the run"
    )]
    pub fn open_on(
        name: &str,
        text: &str,
        files: &[RunFile],
        compiler: Option<CompilerRef<'static>>,
    ) -> Result<Option<LiveBench>, String> {
        LiveBench::open_with(name, text, files, compiler, None, None, None)
    }

    /// As [`open_on`](Self::open_on), telling the run the wall clock `wall` before its instant at 0, so the first step reads
    /// it (`[host.date]`).
    #[allow(
        unsafe_code,
        reason = "the run borrows the allocation this leaks; `Drop` frees it after the run"
    )]
    pub fn open_with(
        name: &str,
        text: &str,
        files: &[RunFile],
        compiler: Option<CompilerRef<'static>>,
        c: Option<&'static dyn bench_lir::session::Backend>,
        wall: Option<wb_run::WallReading>,
        kept: Option<wb_base::Value>,
    ) -> Result<Option<LiveBench>, String> {
        let owned = Box::into_raw(Box::new(Owned {
            opened: Version::opened(files.to_vec()),
            versions: RefCell::new(Vec::new()),
            now: RefCell::new(None),
            name: name.to_owned(),
            text: text.to_owned(),
            compiler,
            c,
        }));
        // SAFETY: `owned` is a live allocation from `Box::into_raw`; the reference lasts until `Drop` (or, on an early
        // return, until the end of this function, which frees it after the borrower is gone).
        let r: &'static Owned = unsafe { &*owned };
        match Inner::new(r) {
            Ok(Some(inner)) => {
                let mut b = LiveBench {
                    inner: ManuallyDrop::new(inner),
                    owned: NonNull::new(owned).expect("a box is not null"),
                };
                if let Some(reading) = wall {
                    let _ = b.inner.run.observe_wall(reading);
                }
                if let Some(document) = kept {
                    b.restore_kept(&document)
                        .map_err(|e| format!("the kept values were not restored: {} {}", e.code, e.message))?;
                }
                b.open_instant();
                Ok(Some(b))
            }
            other => {
                // SAFETY: nothing of `inner` survived the match, so nothing borrows the allocation.
                drop(unsafe { Box::from_raw(owned) });
                other.map(|_| None)
            }
        }
    }

    /// The panes, by name, in the page tree's reading order.
    pub fn views(&self) -> &[String] {
        &self.inner.names
    }

    /// The title each pane's tab shows, in the order of [`views`](Self::views): a view's own `///` title, else its name
    /// made readable; the part's name is added to the titles that two panes share.
    pub fn view_titles(&self) -> Vec<String> {
        let label_of = |part: &str, view: &str| {
            self.inner.cache.with(|_, p| {
                p.ui_items_of(p.root_of(part)?)
                    .iter()
                    .find(|i| i.entry.name == view && matches!(i.entry.kind, UiEntryKind::View | UiEntryKind::Panel))
                    .map(|i| i.label.clone())
            })
        };
        let layer_title = |l: &LayerSpec| title_of(&label_of(&l.part, &l.view).unwrap_or_default(), &l.view);
        let titles = self
            .inner
            .names
            .iter()
            .zip(&self.inner.shows)
            .map(|(name, shows)| match shows {
                Shows::Layers(layers) if layers.len() == 1 => (layer_title(&layers[0]), Some(layers[0].part.clone())),
                Shows::Layers(layers) => (layers.iter().map(layer_title).collect::<Vec<_>>().join(" + "), None),
                _ => (readable(name), None),
            })
            .collect();
        told_apart(titles)
    }

    /// The page tree over the panes.
    pub fn page(&self) -> Option<&PageCell> {
        self.inner.page.as_ref()
    }

    /// The composition's warnings in the file.
    pub fn findings(&self) -> &[RunDiag] {
        &self.inner.findings
    }

    /// The codes the parts' Controls take, for the page to match a key against (`Request::Keys`): empty when none take a key.
    pub fn key_table(&self) -> wb_abi::KeyTable {
        self.inner
            .part_controls
            .as_ref()
            .map(PartControls::key_table)
            .unwrap_or_default()
    }

    /// Whether the page waits for its first gesture (`Request::Locked`): a Control takes a key.
    pub fn locked(&self) -> bool {
        self.inner.part_controls.as_ref().is_some_and(PartControls::locked)
            || (self.inner.run.audio_format().is_some() && !self.inner.unlocked)
    }

    /// The run's T, in seconds.
    pub fn t(&self) -> f64 {
        self.inner.run.t().as_f64()
    }

    /// The run's T, exactly.
    pub fn t_exact(&self) -> wb_run::Seconds {
        self.inner.run.t()
    }

    /// What the composed run noted and went on from.
    pub fn notes(&self) -> &[wb_run::Note] {
        self.inner.run.notes()
    }

    /// Gives the parts what the store holds, an object by `<part>.<field>`, before the first instant.
    pub fn restore_kept(&mut self, document: &wb_base::Value) -> Result<(), wb_run::RunError> {
        let wb_base::Value::Object(all) = document else {
            return Ok(());
        };
        let parts: Vec<(String, wb_base::Value)> = self
            .inner
            .run
            .part_names()
            .iter()
            .map(|part| {
                let fields = all.iter().filter_map(|(k, v)| {
                    let field = k.strip_prefix(part.as_str())?.strip_prefix('.')?;
                    Some((field, v.clone()))
                });
                (part.clone(), wb_base::Value::object(fields.collect::<Vec<_>>()))
            })
            .collect();
        self.inner.run.restore_kept(&parts).map(|_| ())
    }

    /// What the parts have to keep (`WorkbenchRun::take_kept`).
    pub fn take_kept(&mut self) -> Vec<(String, wb_base::Value)> {
        self.inner.run.take_kept()
    }

    /// The `persist` field names the parts keep now, as the document keys them (`<part>.<field>`): what the store
    /// should hold for the workbench.
    pub fn kept_fields(&self) -> Vec<String> {
        let mut fields = Vec::new();
        for part in self.inner.run.part_names() {
            if let Some(run) = self.inner.run.part(part) {
                fields.extend(run.kept_names().map(|f| format!("{part}.{f}")));
            }
        }
        fields
    }

    /// Tells the parts the host's wall clock reads now (`WorkbenchRun::observe_wall`); true when one logged it.
    pub fn observe_wall(&mut self, reading: wb_run::WallReading, behind_ms: i64) -> Result<bool, wb_run::RunError> {
        self.inner.run.observe_wall_behind(reading, behind_ms)
    }

    /// The text in force.
    pub fn in_force(&self) -> &str {
        &self.inner.text
    }

    /// The text in force of the package file a job names `path` (`<package label>/<path in the package>`): a gesture's
    /// preview of a package literal writes it, as an edit's files do.
    pub fn package_file(&self, path: &str) -> Option<String> {
        self.inner.owned.now().file(path).map(std::borrow::Cow::into_owned)
    }

    /// The Versions of the package files this run holds — the files it opened with and each a gesture or a settled
    /// edit has kept — as their count and the total bytes of their files' text. Read by the C8KSPq probe
    /// (`tests/it/live_bench_memory.rs`); no product code reads it.
    pub fn versions_held(&self) -> (usize, usize) {
        self.inner.owned.held()
    }

    /// The run's instant at 0 (`[wb.instant-zero]`), made as the page opens when nothing else would make it: a run the
    /// page sends no display frames (`.clock(.none)`, or no part clocked) and that plays no sound. Every part steps once,
    /// so a wire's value reaches its consumer before anyone acts, as `wb play` steps at 0; a clocked run makes it at its
    /// first frame, one with sound at the device's first pull.
    fn open_instant(&mut self) {
        if !self.wants_frames() && self.inner.run.audio_format().is_none() {
            self.inner.run.run_until(wb_run::Seconds::ZERO);
        }
    }

    /// Every pane drawn afresh in its host (`page::view_host(slot)`).
    pub fn show(&mut self) -> Vec<Patch> {
        self.inner.show()
    }

    /// The panes' texts and the sliders' values that changed since they were drawn.
    pub fn redraw(&mut self) -> Vec<Patch> {
        self.inner.redraw()
    }

    /// An event on a node a pane made: a slider moved plays its value into the run.
    pub fn event(&mut self, ev: &Event) -> Vec<Patch> {
        self.inner.event(ev)
    }

    /// The files of one pick or drop into a part's `.file` Control, as the element at `node` named it; the second value
    /// is why nothing was played.
    pub fn give_files(
        &mut self,
        node: u32,
        control: &str,
        files: Vec<crate::files::GivenFile>,
    ) -> (Vec<Patch>, Option<String>) {
        self.inner.give_files(node, control, files)
    }

    /// The parts' event outputs that take requests, as `<part>.<port>`.
    pub fn request_ports(&self) -> Vec<(String, &'static str)> {
        let run = &self.inner.run;
        run.part_names()
            .iter()
            .flat_map(|n| {
                let ports = run.part(n).map(wb_run::Run::request_ports).unwrap_or_default();
                ports.into_iter().map(move |(p, request)| (format!("{n}.{p}"), request))
            })
            .collect()
    }

    /// The destinations the run may call (`WorkbenchRun::destinations`).
    pub fn destinations(&self) -> Vec<wb_base::Value> {
        self.inner.run.destinations()
    }

    pub fn lock_destinations(&mut self, destinations: &[wb_base::Value]) {
        self.inner.run.lock_destinations(destinations);
    }

    /// The requests the parts' committed steps pushed since the last call.
    pub fn take_requests(&mut self) -> Vec<wb_run::Asked> {
        self.inner.run.take_requests()
    }

    /// `WorkbenchRun::started_over`.
    pub fn started_over(&self, asked: &wb_run::Asked) -> bool {
        self.inner.run.started_over(asked)
    }

    /// `WorkbenchRun::awaits`.
    pub fn awaits(&self, asked: &wb_run::Asked) -> bool {
        self.inner.run.awaits(asked)
    }

    /// Whether a later history is held: the run was moved back and has not been edited, or played to its end, since.
    pub fn holds_later(&self) -> bool {
        self.inner.run.later().is_some()
    }

    /// Gives the part that asked the outcome of `asked`. A run with no clock brings no instant of its own, so it is run
    /// to the outcome's here; the panes are drawn again.
    pub fn deliver_outcome(
        &mut self,
        asked: &wb_run::Asked,
        outcome: &wb_run::Outcome,
    ) -> (wb_run::Answered, Vec<Patch>) {
        let i = &mut *self.inner;
        let answered = i.run.answer(asked, outcome);
        let wb_run::Answered::Logged(at) = answered else {
            return (answered, Vec::new());
        };
        // a clocked run takes the outcome at its next instant, and a paused one when it plays on
        if !i.clocked() {
            i.run.run_until(at);
            let settled = run_crossings(&mut i.run);
            i.note_crossings(settled);
        }
        i.settle(None);
        (answered, i.redraw())
    }

    /// Whether `node` is an element of the parts' Controls form.
    pub fn in_form(&self, node: u32) -> bool {
        self.inner.part_controls.as_ref().is_some_and(|pc| pc.in_form(node))
    }

    /// The elements of the parts' views that take dropped files, with the name each writes (for tests).
    pub fn file_nodes(&self) -> Vec<(u32, String)> {
        self.inner.file_nodes()
    }

    /// A part's state as JSON (for tests).
    pub fn part_state_json(&self, part: &str) -> Option<wb_base::Value> {
        self.inner.run.state_json(part)
    }

    /// A pointer-up with the page's viewport: a release off the page cancels a drag.
    pub fn event_seen(&mut self, ev: &Event, seen: &Seen) -> Vec<Patch> {
        self.inner.seen = Some(*seen);
        let patches = self.inner.event(ev);
        self.inner.seen = None;
        patches
    }

    /// The parts a trap stopped, by name.
    pub fn stopped(&self) -> Vec<(String, RunError)> {
        let stopped = self.inner.run.stopped();
        stopped.into_iter().map(|(p, e)| (p.to_owned(), e.clone())).collect()
    }

    /// Why the slider `name` was last not written into the text (it still plays into the run), until a write of it lands.
    pub fn slider_refusal(&self, name: &str) -> Option<&str> {
        self.inner.refused.get(name).map(String::as_str)
    }

    /// One warn per crossings run since the last call that ran out of its budget with instants still due:
    /// the commands that made them say so of the delayed loop that did not settle.
    pub(crate) fn take_unsettled(&mut self) -> Vec<String> {
        self.inner.take_unsettled()
    }

    /// The loop that did not settle, if the workbench's crossings are still due from the last budget run:
    /// the wires that carry it, for the Diagnostics list to name (`WB010`).
    pub(crate) fn unsettled(&self) -> Option<Unsettled> {
        self.inner.unsettled()
    }

    /// The edits the releases made for the editor core, once: one per file (`Commit::file`), which the editor takes as
    /// one undo step.
    pub fn take_commits(&mut self) -> Vec<Commit> {
        self.inner.commit.take()
    }

    /// The one request to measure strings for this frame, if a panel wants widths the page has not given.
    pub fn take_request(&mut self) -> Option<Request> {
        self.inner.measurer.request()
    }

    /// The page's answer to a measure request: the patches that draw the panels that waited for it (none for an answer
    /// that is stale or leaves them waiting).
    pub fn measured(&mut self, bytes: &[u8]) -> Result<Vec<Patch>, MeasureDecodeError> {
        self.inner.measured(bytes)
    }

    /// One display frame `wall` seconds after the last: a clocked run advances.
    pub fn frame(&mut self, wall: f64) -> Vec<Patch> {
        let i = &mut *self.inner;
        // a drag's preview is at most one rebuild a frame
        i.flush_drag();
        let mut out = i.flush_record_drag();
        if i.run.audio_format().is_some() {
            // the device paces a run with sound: a display frame only draws where it has got to
            let t = i.run.t();
            if t != i.audio_drawn {
                i.audio_drawn = t;
                out.extend(i.redraw());
            }
            return out;
        }
        let err = if wall > 0.0 {
            i.driver.frame(&mut i.run, wall).err()
        } else {
            None
        };
        i.settle(err);
        out.extend(i.redraw());
        out
    }

    /// Whether the page should send display frames: a run on the display's clock, some part of it clocked (a tick or
    /// frames), that plays. A workbench of demand parts (`.clock(.none)`, or none clocked) takes none.
    pub fn wants_frames(&self) -> bool {
        self.inner.desk.is_dragging() || self.inner.drags.is_held() || self.paces()
    }

    /// Whether T follows the page's clock: a run on the display's clock, some part of it clocked, that plays.
    /// Whether giving an answer steps the run: no part and no sound puts it on a clock.
    pub(crate) fn answers_step(&self) -> bool {
        !self.inner.clocked()
    }

    pub(crate) fn log_len(&self) -> usize {
        self.inner.run.log().len()
    }

    pub fn paces(&self) -> bool {
        let i = &*self.inner;
        let clocked = i
            .composed
            .parts
            .iter()
            .any(|p| p.clock == "frame" || p.clock.starts_with("tick"));
        let sounds = i.run.audio_format().is_some();
        i.run.pacing() == Pacing::Display && (clocked || sounds) && !i.driver.paused()
    }

    /// What the run's half of the status line says: T in seconds on a display's clock, else (clock none) how many inputs
    /// the state comes after.
    pub fn status(&self) -> crate::chrome::status_run::RunStatus {
        use crate::chrome::status_run::RunStatus;
        let (paused, ms) = (self.inner.driver.paused(), (self.t() * 1000.0).round() as i64);
        if self.inner.run.audio_format().is_some() {
            RunStatus::Audio {
                ms,
                paused,
                underruns: self.inner.audio_underruns,
            }
        } else if self.inner.run.pacing() == Pacing::None {
            RunStatus::Inputs {
                count: wb_run::committed_through(self.inner.run.log(), self.inner.run.t()) as i64,
                paused,
            }
        } else {
            RunStatus::Seconds { ms, paused }
        }
    }

    /// Whether the run is paused.
    pub fn paused(&self) -> bool {
        self.inner.driver.paused()
    }

    pub fn pause(&mut self) {
        self.inner.driver.pause();
    }

    pub fn resume(&mut self) {
        let i = &mut *self.inner;
        i.driver.resume(&i.run);
    }

    /// Runs the next instant, paused or not.
    pub fn step(&mut self) -> Vec<Patch> {
        let i = &mut *self.inner;
        let err = i.driver.step(&mut i.run).err();
        i.settle(err);
        i.redraw()
    }

    /// Takes `text` in place: the composed run rebuilds on it (`rebuild_now`), keeping its state and its sliders. Refused,
    /// with nothing moved, when the text composes to other panes or another page tree, when the composition changed, or
    /// when a part cannot build it (the message says why): the session then judges it as a new run.
    pub fn retext(&mut self, text: &str) -> Result<Vec<Patch>, String> {
        let i = &mut *self.inner;
        i.take_text(text)?;
        // a text from outside ends a drag: its release is described against the text in force then; a refused one
        // leaves the drag in flight
        i.drag = None;
        i.settle(None);
        Ok(i.redraw())
    }

    /// As `retext`, for a settled edit that brings other package files: the files are held as a new version, and the
    /// run rebuilds on them (`rebuild_now_in`): only the parts of a package whose files changed (or a package that uses
    /// one) are built again, the rest keep their build and state, and an edit of a `ui` block alone restarts no part.
    /// The same refusals; the version is in force only when the edit is taken, and then a slider's or a Grip's preview
    /// rebuilds on it too.
    pub fn retext_files(&mut self, text: &str, files: &[RunFile]) -> Result<Vec<Patch>, String> {
        let owned: &'static Owned = self.inner.owned;
        // a refusal boxes no Version (leaf IS9AOD): the candidate is derived here and held inside
        // `take_text_in`, once every refusal check that needs none has passed
        let cand = owned.candidate(files.to_vec());
        if cand.same_files(owned.now()) {
            return self.retext(text);
        }
        let i = &mut *self.inner;
        i.take_text_in(&cand, text)?;
        i.drag = None;
        i.settle(None);
        Ok(i.redraw())
    }
}

impl<'a> Inner<'a> {
    /// Whether a clock paces the run, so that it takes an outcome at its next instant.
    fn clocked(&self) -> bool {
        self.run.audio_format().is_some()
            || self
                .composed
                .parts
                .iter()
                .any(|p| p.clock == "frame" || p.clock.starts_with("tick"))
    }

    /// Puts `text` in force in the composed run, in place: nothing moves when it is refused (see [`LiveBench::retext`]).
    fn take_text(&mut self, text: &str) -> Result<(), String> {
        self.take_text_in(self.owned.now(), text)
    }

    fn take_text_in(&mut self, v: &Version, text: &str) -> Result<(), String> {
        let owned: &Owned = self.owned;
        let changed_files = !v.same_files(owned.now());
        let provider: &dyn SourceProvider = v;
        let c = compose_text(provider, &owned.name, text)?.ok_or("the text holds no workbench")?;
        if changed_files {
            // the Controls form is drawn from the files once: one the new files change is a new run's
            let was = Cache::new(owned.provider(), &owned.name, &self.text)?;
            let now = Cache::new(provider, &owned.name, text)?;
            if PartControls::declared(&was, &self.composed) != PartControls::declared(&now, &c.composed) {
                return Err("the parts' Controls changed".to_owned());
            }
        }
        let (mut names, mut shows) = (Vec::new(), Vec::new());
        let page = c.composed.page.as_ref().map(|p| tree_of(p, &mut names, &mut shows));
        let page = clip(page, &names);
        names.truncate(page::MAX_VIEWS);
        shows.truncate(page::MAX_VIEWS);
        if names != self.names || page != self.page || shows != self.shows {
            return Err("the page tree changed".to_owned());
        }
        if c.composed.page_controls != self.composed.page_controls || c.composed.hidden != self.composed.hidden {
            return Err("the page's Controls changed".to_owned());
        }
        // Every refusal check that needs no held version has passed (leaf IS9AOD): the version is held now, and
        // the run is given its files before it judges the rebuild against them — `prepare_rebuild_in` builds
        // the parts on them. Its refusal takes the version back: a refused edit leaves none.
        let fresh = !v.label.is_empty() && owned.find(&v.label).is_none();
        let v = owned.hold(v);
        let (version, provider): (&str, &dyn SourceProvider) = (v.label.as_str(), v);
        if changed_files && !version.is_empty() {
            self.run.add_version(version, v);
        }
        // the run's own refusal comes before anything moves: a refused edit leaves a drag and its preview alone
        // the parts that build the text again start on the states composing it evaluated, so `init` is evaluated once
        let refused = match self.run.prepare_rebuild_from(version, text, &c.composed, &c.first) {
            Ok(Taken::InPlace) => None,
            Ok(Taken::NewRun(why)) => Some(why),
            Err(e) => Some(format!("{} {}", e.code, e.message)),
        };
        if let Some(why) = refused {
            if fresh {
                let label = version.to_owned();
                self.run.remove_version(&label);
                owned.release(&label);
            }
            return Err(why);
        }
        // what a drag previews is described against the text it began on, which this replaces
        self.cancel_drag();
        // a text the run already holds, a gesture's commit landing, logs a rebuild that is no new input
        let landing = !changed_files && text == self.text;
        match self.run.rebuild_now_in(version, text, &c.composed) {
            Ok(Taken::InPlace) => {
                if landing {
                    self.run.set_phase(self.run.log().len() - 1, wb_run::Phase::Preview);
                }
            }
            Ok(Taken::NewRun(why)) => return Err(why),
            Err(e) => return Err(format!("{} {}", e.code, e.message)),
        }
        self.composed = c.composed;
        // a rebuild takes a new text in force: the loop the old text left unsettled is not this one's
        self.unsettled = false;
        self.unsettled_runs = 0;
        self.replay_picks();
        // a delayed wire's crossing of what was built again is the edit's own, as an input's is
        let settled = run_crossings(&mut self.run);
        self.note_crossings(settled);
        self.findings = c.findings;
        self.text = text.to_owned();
        self.sliders = sliders_of(&self.run, &self.composed);
        if changed_files {
            // the views' Programs are of the files now in force; the run's parts may hold the old ones
            owned.set_version(v);
            if let Ok(cache) = Cache::new(provider, &owned.name, text) {
                self.cache = cache;
                self.label_findings = PartControls::label_findings(&self.cache, &self.composed);
            }
        }
        self.findings.extend(self.label_findings.iter().cloned());
        Ok(())
    }
}

impl<'a> Inner<'a> {
    /// Puts `text`, a gesture's preview (a slider's, a Control's with `to:` or a Grip's), in force on the composition in
    /// force: the run rebuilds on it as on an edit, and it is not composed again. A gesture writes one literal of a part's
    /// chain, which the composition does not read as text; the commit is the editor's text, which the session takes as an
    /// edit (`LiveBench::retext`, composed afresh). Why not, with nothing moved, when the run refuses it.
    /// (project/2026-12-07-incremental-preview-design.md) It rebuilds on the package files `v`, which are put in force
    /// with it: a gesture that wrote a literal of a package file previews that file's new version
    /// (project/2026-12-07-package-file-writes-design.md).
    fn preview_in(&mut self, v: &'a Version, text: &str) -> Result<(), String> {
        let version = v.label.clone();
        // the version is given to the run before its refusal check: `prepare_rebuild_in` judges the parts on
        // these files, and a run that was not given them refuses (N024). Its caller holds the version, and a
        // refusal here leaves it held: only `take_text_in` takes back a version it just held (leaf IS9AOD).
        if !std::ptr::eq(v, self.owned.now()) && !version.is_empty() {
            self.run.add_version(&version, v);
        }
        // the run's own refusal comes before anything moves: a refused preview leaves a drag in flight alone
        match self.run.prepare_rebuild_in(&version, text, &self.composed) {
            Ok(Taken::InPlace) => {}
            Ok(Taken::NewRun(why)) => return Err(why),
            Err(e) => return Err(format!("{} {}", e.code, e.message)),
        }
        self.cancel_drag();
        match self.run.rebuild_now_in(&version, text, &self.composed) {
            Ok(Taken::InPlace) => {}
            Ok(Taken::NewRun(why)) => return Err(why),
            Err(e) => return Err(format!("{} {}", e.code, e.message)),
        }
        self.replay_picks();
        let settled = run_crossings(&mut self.run);
        self.note_crossings(settled);
        move_findings(&mut self.findings, &self.text, text);
        self.text = text.to_owned();
        self.owned.set_version(v);
        self.sliders = sliders_of(&self.run, &self.composed);
        Ok(())
    }
}

/// Moves the findings' ranges from `old` to `new`, which differ in one stretch (a gesture writes one literal): a range
/// after the stretch moves by the change in length, one that holds it grows or shrinks with it.
fn move_findings(findings: &mut [RunDiag], old: &str, new: &str) {
    let head = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    let tail = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take_while(|(a, b)| a == b)
        .count()
        .min(old.len() - head)
        .min(new.len() - head);
    let (old_end, new_end) = (old.len() - tail, new.len() - tail);
    // a position inside the stretch goes to its start (for a range's start) or its end (for a range's end)
    let at = |x: u32, inside: usize| -> u32 {
        let x = x as usize;
        if x <= head {
            x as u32
        } else if x >= old_end {
            (x - old_end + new_end) as u32
        } else {
            inside as u32
        }
    };
    for f in findings {
        f.start = at(f.start, head);
        f.end = at(f.end, new_end);
    }
}

fn sliders_of(run: &WorkbenchRun, composed: &Composed) -> Vec<Slider> {
    composed
        .params
        .iter()
        .filter_map(|p| {
            let part = p.read_by.first()?.clone();
            let info = run.part(&part)?.params().iter().find(|i| i.name == p.name)?.clone();
            let mut slider = Slider::of(&p.name, p.doc.as_deref(), p.unit.clone(), p.curve, info.range, info.int);
            slider.part = part;
            Some(slider)
        })
        .collect()
}

impl<'a> Inner<'a> {
    fn new(owned: &'a Owned) -> Result<Option<Inner<'a>>, String> {
        let Some(c) = compose_text(&owned.opened, &owned.name, &owned.text)? else {
            return Ok(None);
        };
        let source = Source::new(&owned.opened, &owned.name, &owned.text);
        let options = RunOptions {
            pacing: Pacing::Display,
            engine: if owned.c.is_some() {
                EngineKind::C
            } else if owned.compiler.is_some() {
                EngineKind::Wasm
            } else {
                EngineKind::Tree
            },
            compiler: owned.compiler,
            c: owned.c,
            // a part with sound keeps its blocks for the page to pull (`LiveBench::pull_audio`); one without makes none
            collect_audio: true,
            // the page hashes at checkpoints, not every step: a 1 MB state costs about 8 ms a hash, and rewind and
            // verification are dev tools at checkpoints (the chapter 2 brief, ruling 6)
            hash_every: HashEvery::Checkpoints,
            ..RunOptions::default()
        };
        // each part starts on the state composing it evaluated, so an open evaluates each `init` once
        let run = WorkbenchRun::start_source_from(&source, &c.composed, &c.first, options)
            .map_err(|e| format!("{} {}", e.code, e.message))?;
        let (mut names, mut shows) = (Vec::new(), Vec::new());
        let page = c.composed.page.as_ref().map(|p| tree_of(p, &mut names, &mut shows));
        let page = clip(page, &names);
        names.truncate(page::MAX_VIEWS);
        shows.truncate(page::MAX_VIEWS);
        let sliders = sliders_of(&run, &c.composed);
        // the parts hold the text's check, of the files the page opened with: the views' cache takes it
        let held = run
            .part_names()
            .first()
            .and_then(|n| run.part(n)?.checked_of(&owned.text));
        let cache = match held {
            Some(ck) => Cache::of_checked(ck, &owned.opened, &owned.text)?,
            None => Cache::new(&owned.opened, &owned.name, &owned.text)?,
        };
        let label_findings = PartControls::label_findings(&cache, &c.composed);
        let mut findings = c.findings;
        findings.extend(label_findings.iter().cloned());
        let built = run
            .part_names()
            .iter()
            .filter_map(|n| Some((n.clone(), run.part(n)?.build_events().len())))
            .collect();
        Ok(Some(Inner {
            owned,
            cache,
            desk: GripDesk::new(),
            drags: DragDesk::new(),
            drags_layer: (0, 0),
            drag_layer: None,
            drag_base: Basis::default(),
            rebuilds: 0,
            seen: None,
            measurer: Measurer::new(),
            layers: Vec::new(),
            part_controls: None,
            unlocked: false,
            next_view: 0,
            audio_underruns: 0,
            audio_drawn: wb_run::Seconds::ZERO,
            run,
            composed: c.composed,
            names,
            shows,
            page,
            sliders,
            slider_rows: Vec::new(),
            following: Vec::new(),
            nodes: Nodes::new(CHROME_BASE),
            driver: Driver::new(),
            findings,
            label_findings,
            text: owned.text.clone(),
            fault: None,
            drag: None,
            commit: pending_commit::PendingCommit::default(),
            refused: BTreeMap::new(),
            built,
            forgot: false,
            unsettled: false,
            unsettled_runs: 0,
        }))
    }

    /// Lets go of every place a pointer holds in a view or the form, played into the run: the views that held them are going, and
    /// a release would never reach them (`[gesture.hold]`: every down has its up).
    fn release_held(&mut self) {
        let Some(pc) = &mut self.part_controls else { return };
        for layer in self.layers.iter_mut().flatten() {
            let routed = layer.release_all();
            if !routed.is_empty() {
                let source = layer.source();
                pc.play_in(&layer.part, &mut self.run, routed, source);
            }
        }
        pc.release_pointers(&mut self.run);
        if let Some(settled) = pc.crossings.take() {
            self.note_crossings(settled);
        }
    }

    /// The views' hold elements and the form's buttons and triggers drawn held where a place is down, whoever holds it
    /// (`[gesture.hold]`): the patches for the marks that changed.
    fn mark_held(&mut self) -> Vec<Patch> {
        let Some(pc) = &mut self.part_controls else {
            return Vec::new();
        };
        let mut out = pc.mark_form();
        let version = pc.downs().version();
        for layer in self.layers.iter_mut().flatten() {
            let part = layer.part.clone();
            out.extend(layer.mark_held(version, |controls| pc.marker_for(&part, controls)));
        }
        out
    }

    fn show(&mut self) -> Vec<Patch> {
        self.release_held();
        self.cancel_drag();
        self.measurer.abandon();
        parts!(self).sync();
        self.nodes = Nodes::new(CHROME_BASE);
        self.fault = None;
        self.following.clear();
        self.slider_rows = vec![Drawn::default(); self.sliders.len()];
        self.layers = (0..self.shows.len()).map(|_| Vec::new()).collect();
        self.part_controls = None;
        self.next_view = 0;
        for (slot, shows) in self.shows.clone().iter().enumerate() {
            let host = page::view_host(slot);
            self.nodes.clear(host);
            // the params and the parts' Controls are rows of one grid
            let class = match shows {
                Shows::Sliders | Shows::Controls => "wb-bench-pane wb-form",
                _ => "wb-bench-pane",
            };
            let pane = self.nodes.el(host, "div", &[("class", class)]);
            match shows {
                Shows::Sliders => self.slider_form(pane, false),
                Shows::Controls => {
                    // a Controls form answers the empty slider list: the page does not say "no sliders" above it
                    let declared = PartControls::declared(&self.cache, &self.composed).0;
                    let controls = declared.iter().any(|c| !matches!(c.kind, Kind::Record));
                    self.slider_form(pane, controls);
                    self.controls_form(pane);
                }
                Shows::Layers(specs) => self.layer_boxes(slot, pane, specs),
                Shows::NotYet(word) => {
                    let said = format!("`.{word}` is not drawn in the page yet.");
                    self.nodes.el_text(pane, "p", &[("class", "wb-stopped")], &said);
                }
                Shows::Part(_) | Shows::Texts | Shows::States => {
                    let pre = self.nodes.el(pane, "pre", &[("class", "wb-text wb-part-text")]);
                    self.following.push((pre, Follows::Pane(slot), String::new()));
                }
            }
        }
        // a panel or a view plays the part's Controls even where the page draws no form of them
        if self.part_controls.is_none() && self.layers.iter().flatten().next().is_some() {
            self.part_controls = PartControls::for_panels(&self.cache, &self.composed);
        }
        let mut out = self.nodes.take();
        self.set_part_targets();
        if let Some(pc) = &mut self.part_controls {
            out.extend(pc.draw().unwrap_or_default());
        }
        out.extend(self.redraw());
        out
    }

    fn slider_form(&mut self, pane: u32, with_controls: bool) {
        if self.sliders.is_empty() && !with_controls {
            self.nodes
                .el_text(pane, "p", &[("class", "wb-stopped")], "This workbench has no sliders.");
        }
        for (k, s) in self.sliders.clone().iter().enumerate() {
            let value = self.slider_value(k);
            self.slider_rows[k] = s.draw(&mut self.nodes, pane, value);
        }
    }

    /// The parts' Controls as one form under the sliders, `<part>.<control>`.
    fn controls_form(&mut self, pane: u32) {
        let host = self.nodes.el(pane, "div", &[("class", "wb-part-controls")]);
        let first = self.next_range();
        self.part_controls = PartControls::new(&self.cache, &self.composed, host, first);
        if self.unlocked
            && let Some(pc) = &mut self.part_controls
        {
            pc.unlock();
        }
    }

    /// The first node id of the next view's range.
    fn next_range(&mut self) -> u32 {
        let id = self.next_view;
        self.next_view += 1;
        VIEW_NODE_BASE + (FIRST_VIEW_SLOT + id) * VIEW_NODE_SPAN
    }

    /// The boxes of a view cell's or a stack's layers in its pane.
    fn layer_boxes(&mut self, slot: usize, pane: u32, specs: &[LayerSpec]) {
        let stacked = specs.len() > 1;
        if stacked {
            self.nodes.attr(pane, "class", "wb-bench-pane wb-stack");
        }
        for sp in specs {
            let first = self.next_range();
            let panel = self.cache.with(|_, p| {
                p.root_of(&sp.part).is_some_and(|root| {
                    p.ui_items_of(root)
                        .iter()
                        .any(|i| i.entry.name == sp.view && i.entry.kind == UiEntryKind::Panel)
                })
            });
            let kind = if panel { "wb-panel" } else { "wb-view" };
            let class = match (stacked, sp.hits) {
                (false, _) => format!("{kind} wb-layer wb-layer-alone"),
                (true, Hits::Marked) => format!("{kind} wb-layer wb-hits-marked"),
                (true, Hits::All) => format!("{kind} wb-layer wb-hits-all"),
                (true, Hits::None) => format!("{kind} wb-layer wb-hits-none"),
            };
            let host = self.nodes.el(pane, "div", &[("class", &class)]);
            if panel {
                // the page reports a panel's size (`RESIZE`), which it is solved for
                self.nodes.mark_box(host);
            }
            self.layers[slot].push(LayerPane::new(
                &sp.part,
                &sp.view,
                sp.place.clone(),
                host,
                pane,
                first,
                panel,
            ));
        }
    }

    /// Every view drawn again on the parts' state now, each stacked layer placed in the bottom one's extent.
    fn draw_layers(&mut self) -> Vec<Patch> {
        let mut out = Vec::new();
        let files = self.owned.version();
        for slot in 0..self.layers.len() {
            for l in 0..self.layers[slot].len() {
                let layer = &mut self.layers[slot][l];
                let state = self.run.part(&layer.part).map(|r| r.state());
                let mut p = parts!(self);
                // a text that does not check leaves the views on the last one that did
                p.sync();
                out.extend(layer.refresh(&mut p.host(), &files, state, &mut self.measurer, &mut self.nodes));
            }
            let bottom = self.layers[slot].first().and_then(LayerPane::extent);
            for layer in self.layers[slot].iter_mut().skip(1) {
                layer.restyle(&mut self.nodes, bottom);
            }
        }
        out
    }

    /// The input elements of the sliders follow the run: their range and step as an edit left them, their value as a
    /// param was moved (by a wire, or a rebuild) when no drag did.
    fn refresh_sliders(&mut self) {
        // a rebuild may leave more sliders than the pane drew rows for: those wait for the pane's next draw
        for k in 0..self.sliders.len().min(self.slider_rows.len()) {
            let v = self.slider_value(k);
            self.sliders[k].refresh(&mut self.nodes, &mut self.slider_rows[k], v);
        }
    }

    fn slider_value(&self, k: usize) -> f64 {
        let s = &self.sliders[k];
        self.run.param_value(&s.part, &s.name).unwrap_or_else(|| s.floor())
    }

    fn pane_text(&mut self, slot: usize) -> String {
        let parts: Vec<String> = self.composed.parts.iter().map(|p| p.name.clone()).collect();
        match &self.shows[slot] {
            Shows::Part(p) => {
                let p = p.clone();
                self.run
                    .text(&p)
                    .unwrap_or_else(|e| format!("{}: {} {}", p, e.code, e.message))
            }
            Shows::Texts => parts
                .iter()
                .map(|p| self.run.text(p).unwrap_or_else(|e| format!("{p}: {}", e.message)))
                .collect::<Vec<_>>()
                .join("\n"),
            Shows::States => parts
                .iter()
                .map(|p| {
                    let state = self
                        .run
                        .state_json(p)
                        .map_or_else(String::new, |v| wb_base::canonical(&v));
                    format!("{p}: {state}")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Shows::Sliders | Shows::Controls | Shows::Layers(_) | Shows::NotYet(_) => String::new(),
        }
    }

    /// Says the run's fault in the first pane, or takes the words back when there is none: `err` (what the call
    /// refused) first, else the first part whose run a trap stopped. The patches come with the next [`Inner::redraw`].
    fn settle(&mut self, err: Option<RunError>) {
        let message = err
            .map(|e| format!("{} {}", e.code, e.message))
            .or_else(|| {
                self.composed.parts.iter().find_map(|p| {
                    let e = self.run.part(&p.name)?.stopped()?;
                    Some(format!("part `{}`: {} {}", p.name, e.code, e.message))
                })
            })
            .unwrap_or_default();
        match &mut self.fault {
            Some((node, said)) => {
                if *said != message {
                    self.nodes.text(*node, &message);
                    *said = message;
                }
            }
            None if !message.is_empty() && !self.shows.is_empty() => {
                let host = page::view_host(0);
                let node = self
                    .nodes
                    .el_text(host, "p", &[("class", "wb-stopped"), ("role", "alert")], &message);
                self.fault = Some((node, message));
            }
            None => {}
        }
    }

    /// Remembers how the crossings run just made ended: `false` — one input's crossings ran the whole
    /// budget with instants still due, a delayed loop that does not settle — is named for the page to say;
    /// a crossings run that settles takes the name back.
    fn note_crossings(&mut self, settled: bool) {
        self.unsettled = !settled;
        if !settled {
            self.unsettled_runs += 1;
        }
    }

    /// One warn per crossings run since the last call that ran out of its budget with instants still due:
    /// the commands that made them say so of the loop that did not settle, naming its wires.
    fn take_unsettled(&mut self) -> Vec<String> {
        let runs = std::mem::take(&mut self.unsettled_runs);
        if runs == 0 {
            return Vec::new();
        }
        vec![Unsettled::of(&self.composed.wires).message(); runs]
    }

    /// The loop that did not settle, if the workbench's crossings are still due from the last budget run:
    /// the wires that carry it, for the Diagnostics list to name (`WB010`).
    fn unsettled(&self) -> Option<Unsettled> {
        self.unsettled.then(|| Unsettled::of(&self.composed.wires))
    }

    /// A rebuild of a part with a demand clock derives its state again from `init` (wb-run's README, "a rebuild": an edit
    /// must show), which forgets what the Controls' last records set while the form still shows them. A Control's value is
    /// an input, not state, so each is played again into the rebuilt run, once for each text put in force
    /// (`[gesture.play]`: the form shows what the run holds, and it holds the pick).
    /// It runs before the edit's own crossings, which is where a replay puts them back (`Input::replayed`); `forgot`
    /// notes that the form changed, having stopped naming a file a rebuilt part dropped.
    fn replay_picks(&mut self) {
        let mut reset: Vec<String> = Vec::new();
        for name in self.run.part_names() {
            let Some(part) = self.run.part(name) else { continue };
            let events = part.build_events();
            let seen = self.built.entry(name.clone()).or_insert(0);
            // a part whose state a rebuild kept still holds its picks
            if events
                .get(*seen..)
                .is_some_and(|fresh| fresh.iter().any(|e| e.state == Some(StateFate::Init)))
            {
                reset.push(name.clone());
            }
            *seen = events.len();
        }
        if reset.is_empty() {
            return;
        }
        let Some(pc) = &mut self.part_controls else {
            return;
        };
        self.forgot |= pc.forget_dropped_files(&self.run, &reset);
        let picks = pc.replay(&mut self.run, &reset);
        // the record holds what the rebuild's fresh `init` forgot, on the rebuild's own entry, so a replay puts the
        // picks back when the rebuild lands (leaf 7CcCLY)
        if !picks.is_empty() {
            self.run.note_replayed(&picks);
        }
    }

    fn redraw(&mut self) -> Vec<Patch> {
        self.replay_picks();
        let forgot = std::mem::take(&mut self.forgot);
        self.refresh_sliders();
        let mut out = self.draw_layers();
        out.extend(self.mark_held());
        if (self.set_part_targets() | forgot)
            && let Some(pc) = &mut self.part_controls
        {
            out.extend(pc.draw().unwrap_or_default());
        }
        for k in 0..self.following.len() {
            let text = match self.following[k].1 {
                Follows::Pane(slot) => self.pane_text(slot),
            };
            if text != self.following[k].2 {
                self.nodes.text(self.following[k].0, &text);
                self.following[k].2 = text;
            }
        }
        out.extend(self.nodes.take());
        out
    }

    /// The files of one pick or drop: `node` is the element, which names the Control as the part's view writes it or as
    /// the form does.
    fn give_files(
        &mut self,
        node: u32,
        control: &str,
        files: Vec<crate::files::GivenFile>,
    ) -> (Vec<Patch>, Option<String>) {
        let part = self
            .layers
            .iter()
            .flatten()
            .find(|l| l.owns(node))
            .map(|l| l.part.clone());
        let Some(pc) = self.part_controls.as_mut() else {
            return (
                Vec::new(),
                Some(format!("`{control}` is not a `.file` Control of this workbench")),
            );
        };
        // a part's element names the part's own Control: one the page leaves out plays nothing, not another part's
        // Control that happens to have its name
        let name = match part {
            Some(p) => match pc.page_name(&p, control) {
                Some(name) => name,
                None => {
                    let why = format!("`{control}` of `{p}` is not on this workbench's page");
                    return (Vec::new(), Some(why));
                }
            },
            None => control.to_owned(),
        };
        let (mut patches, why) = pc.give_files(&mut self.run, &name, files);
        let crossings = pc.crossings.take();
        self.settle(None);
        if let Some(settled) = crossings {
            self.note_crossings(settled);
        }
        patches.extend(self.redraw());
        (patches, why)
    }

    /// The elements of the parts' views that take dropped files, with the name each writes (for tests).
    fn file_nodes(&self) -> Vec<(u32, String)> {
        fn walk(d: &wb_ui::dom::DomNode, out: &mut Vec<(u32, String)>) {
            if let Some(name) = d.attrs.get(wb_ui::file_gestures::DROP) {
                out.push((d.id, name.clone()));
            }
            d.kids.iter().for_each(|k| walk(k, out));
        }
        let mut out = Vec::new();
        for l in self.layers.iter().flatten() {
            if let Some(d) = l.dom() {
                walk(d, &mut out);
            }
        }
        out
    }

    /// An event on the parts' Controls form: what it plays goes into the run.
    fn controls_event(&mut self, ev: &Event) -> Option<Vec<Patch>> {
        let ck = self.cache.checked();
        let pc = self.part_controls.as_mut()?;
        let mut patches = pc.event(&ck, &mut self.run, ev)?;
        let refused = pc.refused.take();
        let crossings = pc.crossings.take();
        let writes = pc.take_writes();
        self.apply_writes(writes);
        self.settle(refused);
        if let Some(settled) = crossings {
            self.note_crossings(settled);
        }
        patches.extend(self.redraw());
        Some(patches)
    }

    /// The page's first gesture, or a key: what a key plays goes into the run.
    fn key_event(&mut self, ev: &Event) -> Option<Vec<Patch>> {
        if ev.kind == event::GESTURE {
            self.unlocked = true;
            self.part_controls.as_mut()?.unlock();
            return Some(Vec::new());
        }
        let pc = self.part_controls.as_mut()?;
        let mut patches = pc.key_event(&mut self.run, ev)?;
        let crossings = pc.crossings.take();
        let writes = pc.take_writes();
        self.apply_writes(writes);
        if let Some(settled) = crossings {
            self.note_crossings(settled);
        }
        patches.extend(self.redraw());
        Some(patches)
    }

    fn event(&mut self, ev: &Event) -> Vec<Patch> {
        if matches!(ev.kind, event::GESTURE | event::KEY_DOWN | event::KEY_UP | event::BLUR) {
            return self.key_event(ev).unwrap_or_default();
        }
        if let Some(patches) = self.controls_event(ev) {
            return patches;
        }
        if let Some(patches) = self.layer_event(ev) {
            return patches;
        }
        if !matches!(ev.kind, event::INPUT | event::CHANGE_VALUE) {
            return Vec::new();
        }
        let Some(k) = self
            .slider_rows
            .iter()
            .position(|r| r.is(ev.node))
            .filter(|&k| k < self.sliders.len())
        else {
            return Vec::new();
        };
        let from_range = self.slider_rows[k].input == ev.node;
        let Some(v) = self.sliders[k].value_of(from_range, &ev.value) else {
            return Vec::new();
        };
        self.slide(k, v, ev.kind == event::CHANGE_VALUE);
        // a typed value the run held to its range is shown as held, whatever the field was last given
        if !from_range {
            self.slider_rows[k].forget_field();
        }
        self.redraw()
    }

    /// A slider moved to `v` (`release`: its gesture ended). The value is written as the param's literal in the text
    /// and the composed run rebuilt on it (a preview); the release makes the one edit for the editor core, against the
    /// text the gesture began on. A param whose literal cannot be written plays into the run, as a wire's would.
    fn slide(&mut self, k: usize, v: f64, release: bool) {
        // one gesture holds the text at a time: a Grip's preview is taken back, so the slider's edit is described
        // against the text the editor holds
        if self.desk.is_dragging() {
            self.cancel_drag();
        }
        if self.drag.as_ref().is_some_and(|d| d.by != DragBy::Slider(k)) {
            self.finish_drag();
        }
        let name = self.sliders[k].name.clone();
        let err = match self.preview(k, v, release) {
            Ok(()) => {
                self.refused.remove(&name);
                None
            }
            Err(why) => {
                self.refused.insert(name.clone(), why);
                match self.run.input_now(&name, Value::Number(v)) {
                    Ok(stamp) => {
                        self.run.run_until(stamp);
                        let settled = run_crossings(&mut self.run);
                        self.note_crossings(settled);
                        None
                    }
                    Err(e) => Some(e),
                }
            }
        };
        if release {
            self.finish_drag();
        }
        self.settle(err);
    }

    /// Writes `v` at the slider's literal in the text its drag began on (or the text in force, for a new drag) and puts
    /// the result in force. Why not, when it cannot be.
    fn preview(&mut self, k: usize, v: f64, release: bool) -> Result<(), String> {
        let name = self.sliders[k].name.clone();
        let literal = self.sliders[k].literal(v);
        self.put(DragBy::Slider(k), &name, release, |cache, base| {
            cache.write_slider(base, &name, literal.clone())
        })
    }
}

#[cfg(test)]
mod move_findings_tests {
    use super::{RunDiag, move_findings};

    fn at(start: u32, end: u32) -> RunDiag {
        RunDiag {
            start,
            end,
            severity: 0,
            code: String::new(),
            message: String::new(),
            tip: String::new(),
        }
    }

    #[test]
    fn ranges_after_one_changed_stretch_move_and_ranges_before_it_stay() {
        let mut f = [at(0, 3), at(12, 15)];
        move_findings(&mut f, "abc n(1.0) xyz", "abc n(10.25) xyz");
        assert_eq!((f[0].start, f[0].end), (0, 3));
        assert_eq!((f[1].start, f[1].end), (14, 17), "two characters longer");
        let mut back = [at(14, 17)];
        move_findings(&mut back, "abc n(10.25) xyz", "abc n(1.0) xyz");
        assert_eq!((back[0].start, back[0].end), (12, 15));
    }

    #[test]
    fn a_range_holding_the_stretch_grows_and_one_inside_it_collapses_to_its_edges() {
        let mut f = [at(0, 14), at(6, 9)];
        move_findings(&mut f, "abc n(1.0) xyz", "abc n(10.25) xyz");
        assert_eq!((f[0].start, f[0].end), (0, 16));
        assert!(f[1].start <= f[1].end, "{:?}", (f[1].start, f[1].end));
    }
}
