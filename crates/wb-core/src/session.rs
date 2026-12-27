//! The session: the open document, what the page shows of it, and every call the page makes.
//! Each call answers with one [`Frame`] of everything it changed.

mod agent;
mod agent_kind;
mod agent_view;
mod agent_world;
mod book;
mod lost;

use crate::chrome::dock::Dock;
use crate::chrome::panes::{BarState, FileRow, Panes, RunState};
use crate::diagnostics::{Diagnostics, Entry, RunSlots, Slot};
use crate::downloads::Downloads;
use crate::history::StepInfo;
use crate::keys;
use crate::model::{Finding, Model, Step, finding_at, from_utf16, from_word, word_of};
use crate::nodes::Nodes;
use crate::page;
use crate::result::Outcome;
use crate::run::{from_wire, run_job};
use crate::texts::{DEFAULT_NAME, Open, Texts, open_single};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use std::collections::BTreeMap;
use wb_abi::schema::{event, flags, mime};
use wb_abi::{EditStep, Frame, Request, RunDecodeError, RunJob, RunReport, Span16, Window};
use wb_base::Severity;
use wb_bundle::{Doc, build_with_book};

/// Quiet time after the last edit before the document is checked and the function run again.
pub const SETTLE_MS: f64 = 250.0;
/// Diagnostics a frame carries for underlines; the findings list is cut by the same limit.
const MAX_DIAGS: usize = 500;

pub use crate::texts::Refused;

/// The warning listed under `editor` for a write the timeline dropped (the retired JS core module's H012, cause timeline): a job the run worker
/// refused as stale, or typing and a job in flight when the run moved to a moment with another text.
pub const TIMELINE_DROPPED: &str = "H012";

/// The warning listed under `editor` when an edit is refused (kit's H012, a write that cannot apply: the retired JS page module's codes.js):
/// the edit is kept nowhere and the text is unchanged, and the message says the refusal's reason in words
/// ([`crate::texts::Refused::words`]) at the file and line the edit was made at. One row per file,
/// replaced by that file's next edit ([`crate::texts::Texts::refused_edits`]).
pub const EDIT_REFUSED: &str = "H012";

/// What the page's chrome shows now, to patch only what changed.
#[derive(Default)]
struct Shown {
    bar: Option<BarState>,
    run: Option<RunState>,
    list: Option<Vec<Entry>>,
    status: Option<String>,
    /// The count the Diagnostics tab carries.
    count: usize,
    /// The rows already told to the console, by what makes a row the same one when it only moves (see `tell_console`).
    told: Vec<String>,
}

pub struct Session {
    /// The open workbench's texts: the Program and the files it uses, one shown, one history.
    texts: Texts,
    diag: Diagnostics,
    nodes: Nodes,
    /// The page's arrangement of panes: the frame it draws and the hosts it places.
    dock: Dock,
    /// How many view hosts the page holds: a view's host is made once and kept (a closed pane's waits in the stash).
    view_hosts: usize,
    /// The last time a call gave: a call that has none of its own (a storage answer) is framed at this.
    clock: f64,
    shown: Shown,
    /// The panes' views: what the page holds of each, to patch only what changed.
    panes: Panes,
    /// The views the Program declares, as the dock's panes have them.
    views: Vec<(u32, String)>,
    /// The tab title the run gave each of `views`, by slot; empty when it gave none.
    view_titles: Vec<String>,
    /// The page tree the views were last placed by, to place the panes again when the Ask pane comes or goes.
    view_tree: Option<wb_abi::PageCell>,
    /// What the chosen function came to; `None` before the first report.
    outcome: Option<Outcome>,
    chosen: Option<String>,
    /// The Program the person opened (the Program picker, `wb:open`); `None` runs the file's first Program with views.
    program: Option<String>,
    /// Every Program of the file the page can open, as the last report listed them.
    programs: Vec<String>,
    settle_due: Option<f64>,
    /// The checker's findings for the current text; `None` once an edit makes them stale.
    checked: Option<Vec<Finding>>,
    notice: Option<String>,
    requests: Vec<Request>,
    /// The compiled-code engine the thin layer provides, if it does; the run goes through it.
    compiler: Option<RefCell<Compiler>>,
    /// The settled check and run is asked of the host (a run worker) instead of done here.
    remote: bool,
    /// The tag of the latest run request.
    job: u32,
    /// The run request the host has not answered; an edit clears it, so its report is dropped.
    running: Option<u32>,
    /// The job whose report was last taken: the run may send it a second one, when it started later (*Run anyway*).
    accepted: Option<u32>,
    /// What a run worker thrown away left to make good (`session/lost.rs`).
    loss: lost::Loss,
    /// The history step of the last settled text sent: the next job is made on it.
    sent_step: u32,
    /// How many timeline moves the run worker told of (`at_step`): a job carries it, and one made before a move is stale.
    moves: u32,
    /// What the timeline dropped, listed with the load slot until the next job goes out.
    dropped: Vec<Entry>,
    /// The saves this instance asked for and not yet heard of, and the line beside the Download buttons.
    downloads: Downloads,
    download_line: String,
    /// The run worker's log, as its `LOG` tails gave it: what a recovery replays (the log, not the record).
    run_log: Vec<wb_abi::LogEntry>,
    /// What the run worker handed to a performer, kept beside its log (`session_run::handed`).
    handed: Vec<wb_abi::LogEntry>,
    /// By file, the destinations its run may call, as the last start entry of its log said.
    allowed: BTreeMap<String, Vec<wb_base::Value>>,
    /// The tag of the last request remembered for the worker in force (`handed`).
    last_tag: u32,
    /// How many run workers thrown away this core has heard of (`Request::Run`).
    replaced: u32,
    /// The first job sent with the tally since a worker was last thrown away, and whether its worker has answered.
    tally_job: Option<u32>,
    tally_taken: bool,
    /// The recovery job whose worker was thrown away, until it is known whether it ran (`Session::run_dropped`).
    unran: Option<u32>,
    /// How many times a person has started a run (`RunJob::opens`).
    opens: u32,
    /// The writes the file's runs handed over since a person last started one (`session_run::writes`).
    writes: crate::session_run::writes::Writes,
    /// The requests counted against each destination's limit (`session_run::counts`).
    counts: crate::session_run::counts::Counts,
    /// The source range the Debugger's current step names, while the text it is against is the one shown.
    mark: Option<crate::mark::Mark>,
    /// Which text the page's box holds and how long it is, as the last frame left it; `None` until the page has loaded one
    /// itself (`load_texts`), so a frame that shows another text can tell the box to take its whole text.
    boxed: Option<(usize, u32)>,
    /// The in-page agent: the Ask view and the request in front (leaf `KaGZWY`).
    agent: agent::Agent,
    /// The workbench's book: the Book pane's pages and the page shown (leaf `AdtNby`).
    book: book::BookPane,
    /// A document has been opened (`load_texts`). Until then the session holds an empty placeholder Program whose findings
    /// (a false E005) are not listed: the page's first load can take seconds, and the placeholder is not the user's.
    opened: bool,
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

impl Session {
    /// A session whose runs go through `compiler`, the page's host of compiled code.
    pub fn with_compiler(mut self, compiler: Compiler) -> Session {
        self.compiler = Some(RefCell::new(compiler));
        self
    }

    pub fn new() -> Session {
        Session {
            texts: Texts::default(),
            diag: Diagnostics::default(),
            nodes: Nodes::new(0),
            dock: Dock::new(page::DOCK_PLACE, page::default_layout(&[])),
            view_hosts: 0,
            clock: 0.0,
            shown: Shown::default(),
            panes: Panes::default(),
            views: Vec::new(),
            view_titles: Vec::new(),
            view_tree: None,
            outcome: None,
            chosen: None,
            program: None,
            programs: Vec::new(),
            settle_due: None,
            checked: None,
            notice: None,
            requests: Vec::new(),
            compiler: None,
            remote: false,
            job: 0,
            running: None,
            accepted: None,
            loss: lost::Loss::default(),
            sent_step: 0,
            moves: 0,
            dropped: Vec::new(),
            downloads: Downloads::default(),
            download_line: String::new(),
            run_log: Vec::new(),
            handed: Vec::new(),
            allowed: BTreeMap::new(),
            last_tag: 0,
            replaced: 0,
            tally_job: None,
            tally_taken: false,
            unran: None,
            opens: 0,
            writes: Default::default(),
            counts: Default::default(),
            mark: None,
            boxed: None,
            agent: agent::Agent::default(),
            book: book::BookPane::default(),
            opened: false,
        }
    }

    /// A session that never runs a program: at each settle it asks the host for a run
    /// (`Request::Run`, tagged with the history step it puts in force) and paints the report that answers
    /// (`apply_report`). An edit while a run is out stops nothing: that report is dropped as stale when it comes.
    pub fn with_remote_runs(mut self) -> Session {
        self.remote = true;
        self
    }

    /// The page's first frame: the chrome, with no document, and the core's key table.
    pub fn init(&mut self) -> Frame {
        page::chrome(&mut self.nodes);
        self.dock.set_panes(page::panes(0));
        self.dock.use_key(page::DOCK_KEY);
        self.requests.push(Request::Keys {
            bytes: keys::table().encode(),
        });
        self.frame(0.0, None)
    }

    /// Opens a document, replacing the open one and its undo history.
    pub fn load(&mut self, name: &str, text: &[u16], now: f64) -> Frame {
        self.load_texts(open_single(name, text), now)
    }

    /// Opens a workbench: the Program and the files it uses, in place of the open one and its history.
    /// The Program is shown first. Tests, halts and the run's findings of the old one go with it.
    pub fn load_texts(&mut self, open: Open, now: f64) -> Frame {
        self.opened = true;
        self.person_starts();
        self.texts.replace(open);
        // each workbench keeps its own arrangement: the key names the Program's file
        let key = page::dock_key(self.texts.entry().map_or(DEFAULT_NAME, |e| e.path.as_str()));
        if self.dock.key() != Some(key.as_str()) {
            self.dock.use_key(&key);
        }
        self.diag.open_another();
        self.agent_opened();
        // the old Program's views are gone with its run: a file that does not check sends no list to replace them
        self.set_views(&[], &[], None);
        self.chosen = None;
        self.program = None;
        self.programs.clear();
        self.boxed = None;
        self.edited(now);
        self.frame(now, None)
    }

    /// Opens file `path` of package number `pkg` (see [`crate::texts::Text::pkg`]; two packages may share the `label`) alone as
    /// the Program (the run worker's Open on a Preset), the package still opening beside it, in a new history. `None` when
    /// no such package has such a file.
    pub fn open_file(&mut self, label: &str, pkg: usize, path: &str, now: f64) -> Option<Frame> {
        (0..self.texts.len())
            .filter_map(|i| self.texts.get(i))
            .find(|t| t.pkg == pkg && t.package.as_deref() == Some(label))?;
        let files = self.texts.package_files(pkg);
        let program = files.iter().find(|(p, _)| p == path)?;
        let name = program.0.clone();
        let text = String::from_utf8_lossy(&program.1).into_owned();
        let docs = files
            .into_iter()
            .map(|(path, bytes)| crate::texts::Doc { path, bytes })
            .collect();
        // every file a person opens comes through here, and ahead of the job that runs it
        self.requests.push(Request::ForgetKeys { file: name.clone() });
        Some(self.load_texts(
            Open {
                program: Some((name, text)),
                packages: vec![crate::texts::PackageDoc {
                    label: label.to_owned(),
                    files: docs,
                }],
                // the book stays with the workbench a Preset was opened from
                book: self.texts.book_docs(),
            },
            now,
        ))
    }

    /// Shows text `i` of the set. `None` when there is no such text.
    pub fn show_text(&mut self, i: usize, now: f64) -> Option<Frame> {
        self.texts.show(i).then(|| self.frame(now, None))
    }

    /// The open texts, in the picker's order.
    pub fn texts(&self) -> &Texts {
        &self.texts
    }

    /// The step in force: its id, the files it changed and whether one is package code (a new run).
    pub fn step(&self) -> Option<StepInfo> {
        self.texts.step()
    }

    pub fn edit(&mut self, start: usize, end: usize, with: &[u16], now: f64) -> Result<Frame, Refused> {
        if let Err(why) = self.texts.edit(start, end, &from_utf16(with), now) {
            // the refusal is listed (the file's [`RefusedEdit`](crate::texts::Texts::refused_edits)); the load slot
            // says it even when no frame follows the refusal
            self.write_load_slot();
            return Err(why);
        }
        // a page of the book is read by the Book pane, not run
        if !self.texts.shown_is_book() {
            self.edited(now);
        }
        Ok(self.frame(now, None))
    }

    /// The frame after a refused edit ([`Session::edit`] answered `Err`): the refusal is listed
    /// (the load slot was written there), so this frame shows the H012 row at once, and it carries
    /// the one edit step that undoes the box's change (the browser typed it before asking), so the
    /// box is the core's text again. The caret ends at `start` for an insertion, at `end` where a
    /// selection was restored (leaf BnMqi4, e1kwcX).
    pub fn refusal_frame(&mut self, start: usize, end: usize, with: &[u16], now: f64) -> Frame {
        let core = self.text_units();
        let (start, end) = (start.min(core.len()), end.min(core.len()).max(start.min(core.len())));
        let mut boxed = core.clone();
        boxed.splice(start..end, with.iter().copied());
        self.healing_frame(&boxed, Some(end), end, now)
    }

    /// The frame that makes a box holding `boxed` the shown text again, when it differs. `caret` is where
    /// the caret ends (UTF-16 units, held inside the text); `None` carries the box's `caret` along the step
    /// instead: a caret after the removed text moves back by its length, one inside it goes to its start.
    fn healing_frame(&mut self, boxed: &[u16], caret: Option<usize>, box_caret: usize, now: f64) -> Frame {
        let core = self.text_units();
        let step = net_edit(boxed, &core).map(|s| {
            let at = caret.unwrap_or_else(|| {
                let (start, del) = (s.start as usize, s.del as usize);
                match box_caret {
                    c if c <= start => c,
                    c if c >= start + del => c - del + s.text.len(),
                    _ => start,
                }
            });
            EditStep {
                caret: at.min(core.len()) as u32,
                ..s
            }
        });
        self.frame(now, step)
    }

    /// The findings of every slot, in order.
    pub fn diagnostics(&self) -> Vec<Entry> {
        self.diag.list()
    }

    /// The list when it is to be told: the first time always, then when an entry's text differs.
    pub fn notify_diagnostics(&mut self) -> Option<Vec<Entry>> {
        self.diag.notify()
    }

    /// A problem the host or a tool reported: appended to the `host` slot.
    pub fn report_host(&mut self, list: Vec<Entry>) {
        self.diag.report(list);
    }

    /// The run worker's `tests`, `halted` and `run` slots, written together.
    pub fn run_slots(&mut self, slots: RunSlots, now: f64) -> Frame {
        self.diag.write_run(slots);
        self.frame(now, None)
    }

    /// The run worker's `SLOTS` message as it crosses the page (`wb_abi::RunSlots`): each finding is placed in the Program's
    /// text as the report's are, then the three slots are written together. A finding a run makes after its report (a surface
    /// the browser could not build, WB002) reaches the Diagnostics pane this way; the next report clears it.
    pub fn apply_run_slots(&mut self, slots: &wb_abi::RunSlots, now: f64) -> Frame {
        let path = self.texts.entry().map(|e| e.path.clone()).unwrap_or_default();
        let entries = |list: &[wb_abi::RunDiag], source: &str| -> Vec<Entry> {
            let m = self.entry_model();
            list.iter()
                .map(|d| {
                    let sev = from_word(d.severity);
                    let found = finding_at(
                        &m.map,
                        d.start as usize,
                        d.end as usize,
                        sev,
                        &d.code,
                        &d.message,
                        &d.tip,
                    );
                    let at = found
                        .as_ref()
                        .and_then(|f| m.map.byte(f.d.start as usize))
                        .and_then(|b| m.map.position(b));
                    Entry::new(source, &d.code, sev, &d.message, &d.tip)
                        .at(&path, at.map(|p| p.line))
                        .within(at.map(|p| p.column + 1), found.map(|f| f.d.start))
                })
                .collect()
        };
        let written = RunSlots {
            tests: entries(&slots.tests, "tests"),
            halted: entries(&slots.halted, "run"),
            run: entries(&slots.run, "run"),
        };
        self.diag.write_run(written);
        self.frame(now, None)
    }

    /// A workbench's own edit of its texts, as the live views made it (a release, an action's edits): each commit's `del`
    /// units at `start` become its `text`, all of them one undo step of its own. The frame carries the shown file's part
    /// for the editor to apply, as an undo does.
    /// `moves` is the timeline's move count the release was described against: when the editor core has heard of another
    /// (the timeline moved, so the text it was made on is not the moment shown) the write is dropped, listed as H012, and
    /// the frame says so. A write made against a text that is no longer the editor's (`base_hash`), or whose range is not in
    /// it, is dropped and listed the same way: the run worker's action line says only that the
    /// edits were sent, so this listing is the verdict. `None` only when no text is open.
    ///
    /// Each edit names its file (`None`: the Program; else a package file by its run path, `<label>/<path>`) and is
    /// checked against that file's text: the edits are one step, all or none, so one that names no file the job sends, a
    /// read-only one, a stale text or a range outside it drops the whole commit (project/2026-12-07-package-file-writes-design.md).
    pub fn commit(&mut self, commits: &[wb_abi::Commit], moves: u32, now: f64) -> Option<Frame> {
        self.texts.entry()?;
        if moves != self.moves {
            self.drop_note("the Grip was released after the run had moved to another moment");
            return Some(self.frame(now, None));
        }
        let mut edits = Vec::new();
        for c in commits {
            let at = match &c.file {
                None => Some(0),
                Some(path) => self.texts.run_file_index(path),
            };
            let Some(i) = at else {
                self.drop_note_for("text", "the write names a file the editor does not hold");
                return Some(self.frame(now, None));
            };
            let text = &self.texts.get(i).expect("an index the texts gave").model.text;
            if wb_abi::text_hash(text.encode_utf16()) != c.base_hash {
                self.drop_note_for("text", "the text in the editor is not the text the write was made against (typing not yet settled, or a text that did not build)");
                return Some(self.frame(now, None));
            }
            let (start, del) = (c.start as usize, c.del as usize);
            edits.push((i, start, start + del, from_utf16(&c.text)));
        }
        if edits.is_empty() {
            return Some(self.frame(now, None));
        }
        if let Err(r) = self.texts.edit_files_alone(&edits, now) {
            // The drop note is this refusal's listing for the whole commit; the per-file finding
            // edit_files_alone recorded would name the same file twice (session 78), so the refused
            // file's row is forgotten whatever its equality with a row already listed, and the note
            // names the file and the reason instead.
            let why = r.reason.words();
            let file = self.texts.get(r.file).map(|t| t.path.clone()).unwrap_or_default();
            self.texts.forget_refusal(r.file);
            self.drop_note_for("text", &format!("the write to {file} was refused: {why}"));
            return Some(self.frame(now, None));
        }
        self.edited(now);
        // The box follows the file it shows: the step is that file's part of the commit, if it has one.
        let shown = self.texts.shown();
        let step = edits
            .iter()
            .zip(commits)
            .find(|((i, ..), _)| *i == shown)
            .map(|(_, c)| EditStep {
                start: c.start,
                del: c.del,
                text: c.text.clone(),
                caret: wb_abi::schema::sentinel::NO_CARET,
            });
        Some(self.frame(now, step))
    }

    /// The page hands over the box's whole text: the core finds the one edit it differs by.
    pub fn replace_text(&mut self, text: &[u16], caret: usize, now: f64) -> Frame {
        // A refused text (read only, a NUL, too large) changes nothing: the frame carries the step that
        // puts the box back, the caret carried along it.
        if self.texts.replace_text(from_utf16(text), caret, now).is_err() {
            return self.healing_frame(text, None, caret, now);
        }
        if !self.texts.shown_is_book() {
            self.edited(now);
        }
        self.frame(now, None)
    }

    pub fn undo(&mut self, now: f64) -> Option<Frame> {
        let moved = self.texts.undo(now)?;
        if !moved.book_only {
            self.edited(now);
        }
        Some(self.frame(now, moved.step.map(edit_step)))
    }

    pub fn redo(&mut self, now: f64) -> Option<Frame> {
        let moved = self.texts.redo(now)?;
        if !moved.book_only {
            self.edited(now);
        }
        Some(self.frame(now, moved.step.map(edit_step)))
    }

    /// The run worker moved the run to a moment held at history step `step`, after `moves` timeline moves (`STEP`): the history
    /// moves there without making a step or a job, and the text, `canUndo` and `canRedo` are that moment's. Typing not yet sent
    /// and a job still out are dropped, listed as H012 (the run holds that text). `None`, with nothing moved, for a step the
    /// history no longer holds (another workbench was opened): the count and base still follow, a move older than the last heard is `None`.
    pub fn at_step(&mut self, step: u32, moves: u32, now: f64) -> Option<Frame> {
        if moves < self.moves {
            return None;
        }
        let now = if now > 0.0 { now } else { self.clock };
        let was = self.texts.shown();
        let before = self.text_units();
        // a step the history lacks moves no text, but the run is there: the count and the base follow it, or every later job is stale
        let moved = self.texts.at_step(step, now).unwrap_or_default();
        self.moves = moves;
        self.sent_step = step;
        let waiting = self.settle_due.take().is_some();
        let out = self.running.take().is_some();
        self.accepted = None;
        if waiting || out {
            self.drop_note("the text typed after the last settle was not sent to the run: the run moved to an earlier moment's text");
        }
        self.checked = None;
        // the shown text moved by the sum of the steps: one change to the box is the net of them
        let edit = (self.texts.shown() == was && !moved.is_empty())
            .then(|| net_edit(&before, &self.text_units()))
            .flatten();
        Some(self.frame(now, edit))
    }

    /// A write was asked for and the timeline moved before it was in force: listed once, as a warning under `editor`.
    fn drop_note(&mut self, what: &str) {
        self.drop_note_for("timeline", what);
    }

    /// A write dropped for `cause` (`timeline`: the moment moved; `text`: the editor's text is not the one the write was
    /// made on): listed once, as a warning under `editor`.
    fn drop_note_for(&mut self, cause: &str, what: &str) {
        if self.dropped.is_empty() {
            let (why, hint) = match cause {
                "timeline" => (
                    "because the timeline moved",
                    "Make the edit again at the moment now shown.",
                ),
                _ => (
                    "against a text that is not the editor's",
                    "Make the edit again on the text now shown.",
                ),
            };
            self.dropped.push(Entry::new(
                "editor",
                TIMELINE_DROPPED,
                Severity::Warning,
                &format!("A write was dropped {why} (cause: {cause}): {what}"),
                hint,
            ));
        }
    }

    /// A key the page matched against the core's table (`keys::table`): Undo or Redo, as the editor's own keys ask.
    /// `None` when it is not one, when a composition is open (the IME owns the text, as for the editor's keys) or
    /// when there is nothing to undo or redo. The frame carries the edit step the editor applies.
    pub fn key(&mut self, ev: &wb_abi::Event, now: f64) -> Option<Frame> {
        if self.texts.model().composing {
            return None;
        }
        match keys::history_key(ev)? {
            keys::HistoryKey::Undo => self.undo(now),
            keys::HistoryKey::Redo => self.redo(now),
        }
    }

    /// An event from a node the chrome made, as the page encodes it (`chrome_event`): a key the core's table matched (Undo
    /// or Redo, see [`Session::key`]), or a pointer, input or resize on the dock. `None` when there is nothing to paint.
    pub fn chrome_event(&mut self, ev: &wb_abi::Event, now: f64) -> Option<Frame> {
        if ev.kind == event::KEY_DOWN {
            return self.key(ev, now);
        }
        if let Some(f) = self.book_link(ev, now) {
            return Some(f);
        }
        if let Some(f) = self.agent_input(ev, now) {
            return Some(f);
        }
        self.dock.event(ev).then(|| self.frame(now, None))
    }

    /// The page's answer to the storage read the dock asked: the saved arrangement. `None` when it changes nothing (missing,
    /// refused, unreadable, or an arrangement made since the question).
    pub fn stored(&mut self, tag: u32, status: u32, bytes: &[u8], now: f64) -> Option<Frame> {
        self.dock.stored(tag, status, bytes).then(|| self.frame(now, None))
    }

    /// Offers the shown file's package as its bundle (`wb_package::write_bundle`); nothing when the Program is shown.
    fn download_package(&mut self) {
        let Some(t) = self.texts.get(self.texts.shown()) else {
            return;
        };
        let (Some(label), pkg) = (t.package.clone(), t.pkg) else {
            return;
        };
        let mut files = wb_package::Files::new();
        for (path, bytes) in self.texts.package_files(pkg) {
            files.insert(path, bytes);
        }
        // the label is the page's text: a slash or a control in it must not become a path in the file's name
        let safe: String = label
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\') || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let name = format!("{safe}.bundle.json");
        let bytes = wb_package::write_bundle(&files).into_bytes();
        let ask = self.downloads.offer(&name, mime::TEXT, bytes);
        self.requests.push(ask);
    }

    /// The page's answer to a download this instance asked for: the line beside the button, and the zip when the platform
    /// refused the extension. `None` for a tag this instance did not ask (nothing to paint).
    pub fn saved(&mut self, tag: u32, outcome: u32, code: &str, now: f64) -> Option<Frame> {
        let done = self.downloads.answer(tag, outcome, code);
        if done.line.is_empty() {
            return None;
        }
        self.download_line = done.line;
        self.requests.extend(done.again);
        Some(self.frame(now, None))
    }

    /// The line beside the Download buttons: how the last save came out.
    pub fn download_line(&self) -> &str {
        &self.download_line
    }

    /// The Editor bar as markup, for a test to read.
    pub fn bar_markup(&self) -> String {
        self.panes.bar_markup()
    }

    /// The node id of the pane control keyed `key` (`undo`, `redo`, `download`, `file`, `fn`, `d<i>`), as the page holds it.
    pub fn pane_node(&self, key: &str) -> Option<u32> {
        self.panes.id_of(key).or_else(|| self.agent.id_of(key))
    }

    /// The dock, for a caller that reads the arrangement or the frame it drew.
    pub fn dock(&self) -> &Dock {
        &self.dock
    }

    pub fn compose(&mut self, on: bool, now: f64) -> Frame {
        if on {
            self.texts.begin_composition();
        } else {
            self.texts.end_composition(now);
        }
        self.frame(now, None)
    }

    /// Lines `lo..hi` of the shown text get text and spans in each frame; `hi == 0` means every line.
    pub fn set_window(&mut self, lo: usize, hi: usize) -> Frame {
        self.texts.set_window(lo, hi);
        self.frame(0.0, None)
    }

    /// Time passed: a deferred reparse, or the settled check and run, may be due.
    pub fn tick(&mut self, now: f64) -> Option<Frame> {
        let reparsed = self.texts.tick(now);
        let due = self.settle_due.is_some_and(|d| now >= d) && !self.texts.stale() && !self.texts.model().composing;
        if due {
            self.settle();
        }
        (reparsed || due || self.settle_due.is_some()).then(|| self.frame(now, None))
    }

    /// An event on a node the page was told to listen on.
    pub fn event(&mut self, node: u32, kind: u32, value: u32, now: f64) -> Frame {
        if let Some(f) = self.book_control(node, kind, value, now) {
            return f;
        }
        if kind == event::CLICK
            && let Some(f) = self.agent_click(node, now)
        {
            return f;
        }
        if kind == event::CLICK && self.dock.click(node) {
            // the dock changed
        } else if let Some(key) = self.panes.key_at(node) {
            let composing = self.texts.model().composing;
            match (key.as_str(), kind) {
                // the buttons do what the keys do: the same calls, and none while the IME owns the text
                ("undo", event::CLICK) if !composing => {
                    if let Some(f) = self.undo(now) {
                        return f;
                    }
                }
                ("redo", event::CLICK) if !composing => {
                    if let Some(f) = self.redo(now) {
                        return f;
                    }
                }
                ("download", event::CLICK) => self.requests.push(Request::NeedWasm),
                ("download_package", event::CLICK) => self.download_package(),
                ("file", event::CHANGE) => {
                    self.texts.show(value as usize);
                }
                ("fn", event::CHANGE) => {
                    if let Some(f) = self.entry_model().functions.get(value as usize) {
                        self.chosen = Some(f.clone());
                        self.settle();
                    }
                }
                ("program", event::CHANGE) => {
                    if let Some(p) = self.programs.get(value as usize).cloned() {
                        return self.open_program(&p, now).unwrap_or_default();
                    }
                }
                (k, event::CLICK) if k.starts_with('d') => {
                    if let Ok(i) = k[1..].parse::<usize>() {
                        return self.reveal(i, now);
                    }
                }
                _ => {}
            }
        }
        self.frame(now, None)
    }

    /// Opens the Program `name` of the file (the picker's choice, `wb:open`): the next settled job names it and the run
    /// worker starts a new run on it; `None` when the file has no such Program with views. The first Program is the one the
    /// page opens by default, so choosing it clears the choice.
    pub fn open_program(&mut self, name: &str, now: f64) -> Option<Frame> {
        if !self.programs.iter().any(|p| p == name) {
            return None;
        }
        let first = self.programs.first().is_some_and(|p| p == name);
        let now_open = self.program.clone().or_else(|| self.programs.first().cloned());
        if now_open.as_deref() != Some(name) {
            self.program = (!first).then(|| name.to_owned());
            self.person_starts();
            self.settle();
        }
        Some(self.frame(now, None))
    }

    /// The Programs of the file the page can open, as the last report listed them, and the one open now.
    pub fn programs(&self) -> (&[String], Option<&str>) {
        (
            &self.programs,
            self.program.as_deref().or(self.programs.first().map(String::as_str)),
        )
    }

    /// A click on finding `i` of the list: its file is shown, and when it already was, the editor puts its caret at the
    /// finding (a step that changes no text, as an undo's step carries a caret). A finding with no place in a text (the
    /// host's, a halt's) changes nothing.
    fn reveal(&mut self, i: usize, now: f64) -> Frame {
        let Some(entry) = self.diag.list().into_iter().nth(i) else {
            return self.frame(now, None);
        };
        let at = entry
            .file
            .as_deref()
            .and_then(|name| (0..self.texts.len()).find(|&t| self.texts.get(t).is_some_and(|x| x.path == name)));
        let Some(at) = at else { return self.frame(now, None) };
        if at != self.texts.shown() {
            self.texts.show(at);
            return self.frame(now, None);
        }
        let step = entry.offset.map(|o| EditStep {
            start: o,
            del: 0,
            text: Vec::new(),
            caret: o,
        });
        self.frame(now, step)
    }

    /// The run worker's `MARK`: the range `start..end` (UTF-16 units) of the text called `file` is what the Debugger's current
    /// step covers. It is painted as a `MARK` span in that text, which is shown (a step of another file opens it) with the
    /// caret at the range's start, until the text changes. `None`, with nothing changed, for a file the page does not hold, a
    /// range that is empty or past the text, or a `hash` that is not the text's now (the step was of an older text).
    pub fn mark(&mut self, file: &str, start: u32, end: u32, hash: u32, now: f64) -> Option<Frame> {
        let at = (0..self.texts.len()).find(|&t| self.texts.get(t).is_some_and(|x| x.path == file))?;
        let model = &self.texts.get(at)?.model;
        if start >= end || end as usize > model.len16() || wb_abi::text_hash(model.text.encode_utf16()) != hash {
            return None;
        }
        self.mark = Some(crate::mark::Mark {
            file: file.to_owned(),
            start,
            end,
            hash,
        });
        if at != self.texts.shown() {
            self.texts.show(at);
        }
        Some(self.frame(
            now,
            Some(EditStep {
                start,
                del: 0,
                text: Vec::new(),
                caret: start,
            }),
        ))
    }

    /// The page offers itself as a file; `wasm` is the core's own bytes, which the page holds. The saved page opens on every
    /// document this one did, as held now: the Program, each package's files (hashes rewritten, see
    /// [`Texts::package_files`]) and the book, written by `wb-bundle` as `wb bundle` writes them.
    pub fn bundle(&mut self, wasm: &[u8]) -> Frame {
        let open = self.texts.open_doc();
        let name = open.program.as_ref().map_or(DEFAULT_NAME, |(n, _)| n.as_str());
        let program_text = open.program.as_ref().map_or("", |(_, t)| t.as_str());
        let mut docs = vec![Doc::of_text(name, program_text, None)];
        docs.extend(open.packages.iter().flat_map(|p| {
            p.files.iter().map(|d| Doc {
                name: d.path.as_str(),
                bytes: &d.bytes,
                package: Some(p.label.as_str()),
            })
        }));
        let book: Vec<Doc> = open
            .book
            .iter()
            .map(|d| Doc {
                name: d.path.as_str(),
                bytes: &d.bytes,
                package: None,
            })
            .collect();
        let html = build_with_book(wasm, &docs, &book, None);
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        self.requests.push(Request::Download {
            name: format!("{stem}.html"),
            mime: mime::HTML,
            bytes: html.into_bytes(),
            tag: 0,
        });
        self.frame(0.0, None)
    }

    /// The previous core panicked; show the message (the page keeps the text and restarts the core).
    pub fn panic_notice(&mut self, message: &str) -> Frame {
        // the core that kept the run's log is gone, and with it what the run had handed over
        self.loss = lost::Loss::Held;
        self.notice = Some(message.to_string());
        self.nodes.text(
            page::NOTICE,
            &format!("The core stopped ({message}) and was restarted. Your text is kept; undo history is not."),
        );
        let mut f = self.frame(0.0, None);
        f.panic = Some(message.to_string());
        f
    }

    /// The core keeps failing and the page stopped restarting it: the text stays in the box, read-only.
    pub fn stopped_notice(&mut self, message: &str) -> Frame {
        self.notice = Some(message.to_string());
        self.nodes.text(
            page::NOTICE,
            &format!(
                "The core keeps failing ({message}), so it is not restarted again. The text is kept in the editor, read-only; copy it out."
            ),
        );
        let mut f = self.frame(0.0, None);
        f.panic = Some(message.to_string());
        f
    }

    /// The shown text as UTF-16 units, for the page's sync check.
    pub fn text_units(&self) -> Vec<u16> {
        self.texts.model().text.encode_utf16().collect()
    }

    /// The Program's model, or the shown one when only packages are open.
    fn entry_model(&self) -> &Model {
        self.texts.entry().map_or(self.texts.model(), |e| &e.model)
    }

    // ---- inside ---------------------------------------------------------------------------

    /// The text changed: checks are stale and a new settle is due.
    fn edited(&mut self, now: f64) {
        // the run worker is not stopped: its report, now stale, is dropped when it comes (the retired JS core module's "Nothing replaced
        // is heard"), and the run takes the next settled text as it takes any
        self.running = None;
        self.accepted = None;
        self.checked = None;
        self.settle_due = Some(now + SETTLE_MS);
    }

    /// Checks the document and runs the chosen function, here or (a remote session) by a request.
    fn settle(&mut self) {
        self.settle_due = None;
        // Packages alone have no Program to check or run.
        let Some(entry) = self.texts.entry() else { return };
        let (name, text, functions) = (
            entry.path.clone(),
            entry.model.text.clone(),
            entry.model.functions.clone(),
        );
        if self.chosen.as_ref().is_none_or(|c| !functions.contains(c)) {
            self.chosen = functions.first().cloned();
        }
        // a step the run holds keeps its id: typing after this job starts a group of its own
        self.texts.close_history();
        let step = self.texts.step().map_or(0, |s| s.id);
        let mut job = RunJob {
            job: 0,
            name,
            function: self.chosen.clone(),
            text,
            step,
            base_step: self.sent_step,
            moves: self.moves,
            files: self.texts.run_files(),
            program: self.program.clone(),
            opens: self.opens,
            ..RunJob::default()
        };
        if self.remote {
            self.send_loss(&mut job);
        }
        self.sent_step = step;
        self.dropped.clear();
        if self.remote {
            self.job += 1;
            job.job = self.job;
            self.running = Some(self.job);
            self.requests.push(Request::Run {
                job: job.job,
                bytes: job.encode(),
                worker: self.replaced,
            });
        } else {
            let report = run_job(&job, self.compiler.as_ref());
            self.accept(&report);
        }
    }

    /// The views the Program declares are the panes after the fixed ones: each keeps the id its name gives, opens beside the
    /// editor when new, and is dropped when it leaves the text. A workbench file's page tree, when the report carries one,
    /// is their default arrangement (`page::workbench_layout`, leaf 4jWnye); otherwise `page::default_layout`.
    fn set_views(&mut self, names: &[String], titles: &[String], tree: Option<&wb_abi::PageCell>) {
        // a hash collision is settled by name order, so reordering the views keeps each one's id (and its saved place)
        let kept: Vec<&String> = names.iter().take(page::MAX_VIEWS).collect();
        let mut by_name: Vec<&String> = kept.clone();
        by_name.sort();
        let mut taken: Vec<(u32, &String)> = Vec::new();
        for name in by_name {
            let mut id = page::view_pane_id(name);
            while taken.iter().any(|(v, _)| *v == id) {
                id += 1;
            }
            taken.push((id, name));
        }
        let views: Vec<(u32, String)> = kept
            .iter()
            .map(|n| {
                (
                    taken.iter().find(|(_, t)| std::ptr::eq(*t, *n)).expect("kept").0,
                    (*n).clone(),
                )
            })
            .collect();
        while self.view_hosts < views.len() {
            let host = page::view_host(self.view_hosts);
            self.nodes
                .put(host, page::STASH, "div", &[("class", "wb-pane wb-view-pane")]);
            self.view_hosts += 1;
        }
        self.views = views;
        self.view_titles = titles.iter().take(page::MAX_VIEWS).cloned().collect();
        self.view_tree = tree.cloned();
        self.place_panes();
    }

    /// The panes the page has now: the fixed ones, the Ask pane while the page has `sample`, the Book pane while the workbench
    /// carries a book, and the Program's views.
    fn chrome_panes(&self, findings: usize) -> Vec<crate::chrome::dock::Pane> {
        let mut panes = page::panes_with(findings, &self.views, &self.view_titles);
        if self.agent.requests.enabled() {
            panes = page::with_ask(panes);
        }
        if self.book.exists() {
            panes = page::with_book(panes);
        }
        panes
    }

    /// Hands the dock the page's panes (the fixed ones, the Ask pane while the page has `sample`, the views) and their
    /// default arrangement.
    pub(super) fn place_panes(&mut self) {
        let ids: Vec<u32> = self.views.iter().map(|(id, _)| *id).collect();
        let default = match &self.view_tree {
            Some(t) => page::workbench_layout(t, &self.views),
            None => page::default_layout(&ids),
        };
        let panes = self.chrome_panes(self.shown.count);
        // a workbench with a book opens it first, in the Editor's tile (until the person arranges the page)
        let default = if self.book.exists() {
            let known: Vec<u32> = panes.iter().map(|p| p.id).collect();
            page::with_book_first(default, &known)
        } else {
            default
        };
        self.dock.set_panes_placing(
            panes,
            default,
            page::PANE_EDITOR,
            &[(page::PANE_ASK, page::PANE_RUN), (page::PANE_BOOK, page::PANE_EDITOR)],
        );
    }

    /// The run worker was lost (the page's watchdog replaced it): a recovery job for the fresh one, holding the text in
    /// force and the log kept, under a new tag so the lost job's answer is never heard. `None` with no Program open.
    pub fn run_lost(&mut self, now: f64) -> Option<Frame> {
        let entry = self.texts.entry()?;
        let mut job = RunJob {
            job: 0,
            name: entry.path.clone(),
            function: self.chosen.clone(),
            text: entry.model.text.clone(),
            step: self.sent_step,
            base_step: self.sent_step,
            moves: self.moves,
            kind: wb_abi::schema::job_kind::RECOVER,
            program: self.program.clone(),
            files: self.texts.run_files(),
            log: self.kept_log(),
            opens: self.opens,
            tally: true,
        };
        self.job += 1;
        job.job = self.job;
        self.running = Some(self.job);
        self.recovery_sent(job.job);
        self.requests.push(Request::Run {
            job: job.job,
            bytes: job.encode(),
            worker: self.replaced,
        });
        Some(self.frame(now, None))
    }

    /// Shows a report: the checker's findings mapped onto the text, and the result.
    fn accept(&mut self, report: &RunReport) {
        if let Some(views) = &report.views {
            self.set_views(views, &report.view_titles, report.page.as_ref());
        }
        self.checked = Some(
            report
                .diags
                .iter()
                .filter_map(|d| {
                    let sev = from_word(d.severity);
                    finding_at(
                        &self.entry_model().map,
                        d.start as usize,
                        d.end as usize,
                        sev,
                        &d.code,
                        &d.message,
                        &d.tip,
                    )
                })
                .collect(),
        );
        self.outcome = Some(from_wire(&report.outcome));
        if report.views.is_some() {
            self.programs.clone_from(&report.programs);
            // a Program that has left the file is not the one chosen any more
            if self.program.as_ref().is_some_and(|p| !self.programs.contains(p)) {
                self.program = None;
            }
        }
        // a late finding of the last run (the run slot) belongs to that run, not to this one
        self.diag.replace(Slot::Run, Vec::new());
    }

    /// The run worker's answer. `Ok(None)` when the text changed since (or the run was
    /// cancelled): a stale result never paints. An error when the bytes are not a report.
    pub fn apply_report(&mut self, bytes: &[u8]) -> Result<Option<Frame>, RunDecodeError> {
        let report = RunReport::decode(bytes)?;
        self.tally_heard(report.job);
        let again = self.running.is_none() && self.accepted == Some(report.job);
        if self.running != Some(report.job) && !again {
            // the recovery's own report, dropped as stale: the run did recover, whatever the editor did since
            if report.refusal != wb_abi::schema::refusal::DEFERRED {
                self.recovery_answered(report.job);
            }
            return Ok(None);
        }
        if report.refusal == wb_abi::schema::refusal::DEFERRED {
            // the job waits for a recovery's replay or for the store: it is still out, and its own report comes later.
            // A frame all the same, so the page asks the run for its views and with them what it wants (the store).
            return Ok(Some(self.frame(0.0, None)));
        }
        self.running = None;
        self.accepted = Some(report.job);
        self.recovery_answered(report.job);
        if report.refusal == wb_abi::schema::refusal::STALE_TIMELINE {
            // the run refused the job as made before a move of the timeline: nothing of it is in force
            self.drop_note("the run had moved to another moment before the text reached it");
            return Ok(Some(self.frame(0.0, None)));
        }
        self.accept(&report);
        Ok(Some(self.frame(0.0, None)))
    }

    /// The run worker's answer was not a report (`apply_report` refused it): the run out is shown
    /// as a stop, so the status does not read "checking..." for good. `None` when none is out.
    pub fn run_unreadable(&mut self) -> Option<Frame> {
        let job = self.running?;
        self.run_failed(job, "the run worker's report was unreadable")
    }

    /// The run worker died before it answered job `job`: shown as a stop, if that job is current.
    pub fn run_failed(&mut self, job: u32, message: &str) -> Option<Frame> {
        self.recovery_answered(job);
        if self.running != Some(job) {
            return None;
        }
        self.running = None;
        self.outcome = Some(Outcome::Stopped(message.to_string()));
        Some(self.frame(0.0, None))
    }

    /// The Program's findings: the checker's while they describe its text, else the parser's.
    fn findings(&self) -> &[Finding] {
        self.checked.as_deref().unwrap_or(&self.entry_model().diags)
    }

    /// Writes the `load` slot: what the texts in force found, the Program's first.
    fn write_load_slot(&mut self) {
        let place = |m: &Model, f: &Finding| {
            m.map
                .byte(f.d.start as usize)
                .and_then(|b| m.map.position(b))
                .map(|p| (p.line, p.column + 1))
        };
        let entry = |source: &str, path: &str, m: &Model, f: &Finding| {
            let sev = from_word(f.d.severity);
            let at = place(m, f);
            Entry::new(source, &f.code, sev, &f.d.message, &f.tip)
                .at(path, at.map(|p| p.0))
                .within(at.map(|p| p.1), Some(f.d.start))
        };
        if !self.opened && self.texts.model().text.is_empty() {
            self.diag.replace(Slot::Load, self.dropped.clone());
            return;
        }
        let mut list = Vec::new();
        let source = if self.checked.is_some() { "checker" } else { "parser" };
        if let Some(e) = self.texts.entry() {
            list.extend(self.findings().iter().map(|f| entry(source, &e.path, &e.model, f)));
        }
        for i in 0..self.texts.len() {
            let t = self.texts.get(i).expect("in range");
            if t.role != crate::texts::Role::Program {
                list.extend(t.model.diags.iter().map(|f| entry("parser", &t.path, &t.model, f)));
            }
        }
        for r in self.texts.refusals() {
            list.extend(r.diagnostics.iter().map(|d| {
                let message = format!("package `{}` is refused and not loaded: {}", r.label, d.message);
                let entry = Entry::new("host", d.code, d.severity, &message, &d.fix);
                match &d.file {
                    Some(f) => entry.at(f, None),
                    None => entry,
                }
            }));
        }
        for w in self.texts.warnings() {
            list.extend(w.diagnostics.iter().map(|d| {
                let message = format!("package `{}` loaded but is incomplete: {}", w.label, d.message);
                let entry = Entry::new("host", d.code, d.severity, &message, &d.fix);
                match &d.file {
                    Some(f) => entry.at(f, None),
                    None => entry,
                }
            }));
        }
        for r in self.texts.refused_edits() {
            if let Some(t) = self.texts.get(r.file) {
                list.push(
                    Entry::new(
                        "editor",
                        EDIT_REFUSED,
                        Severity::Warning,
                        &format!("the edit was refused and nothing of it is kept: {}", r.reason.words()),
                        "make the edit again on the text now shown",
                    )
                    .at(&t.path, Some(r.line)),
                );
            }
        }
        list.extend(self.dropped.iter().cloned());
        self.diag.replace(Slot::Load, list);
    }

    /// The picker's rows: the Program, then each package's files under its label; a label that two packages share is
    /// numbered (`label (2)`) so the headings tell them apart.
    fn file_rows(&self) -> Vec<FileRow> {
        let texts: Vec<_> = (0..self.texts.len()).filter_map(|i| self.texts.get(i)).collect();
        let heading = |t: &crate::texts::Text| {
            if t.role == crate::texts::Role::Book {
                return Some("Book".to_owned());
            }
            let label = t.package.as_deref()?;
            let mut same: Vec<usize> = texts
                .iter()
                .filter(|o| o.package.as_deref() == Some(label))
                .map(|o| o.pkg)
                .collect();
            same.dedup();
            let n = same.iter().position(|p| *p == t.pkg).unwrap_or(0) + 1;
            Some(if n == 1 {
                label.to_owned()
            } else {
                format!("{label} ({n})")
            })
        };
        texts
            .iter()
            .map(|t| FileRow {
                path: t.path.clone(),
                group: heading(t),
                role: format!("{:?}", t.role),
                read_only: t.read_only.map(|r| format!("{r:?}")),
            })
            .collect()
    }

    fn status(&self) -> String {
        if self.settle_due.is_some() || self.running.is_some() {
            return "checking...".into();
        }
        match self.findings().len() {
            0 => "ok".into(),
            1 => "1 finding".into(),
            n => format!("{n} findings"),
        }
    }

    /// Asks the page to print each row that is new since the last frame as a line of its console. A row that only moves
    /// (an edit above it) is the same row, so typing does not print it again; one that goes and comes back is new.
    fn tell_console(&mut self, list: &[Entry]) {
        // Not the text: a message names a pane width or a typed token, so it changes with no new finding. Not the
        // place either: an edit above moves a row, and typing at an error moves it each key.
        let key = |e: &Entry| format!("{} {} {}", e.file.as_deref().unwrap_or(""), e.code, e.severity.as_str());
        let mut pool = std::mem::take(&mut self.shown.told);
        for e in list {
            let k = key(e);
            match pool.iter().position(|p| *p == k) {
                Some(i) => {
                    pool.swap_remove(i);
                }
                None => self.requests.push(Request::Console {
                    severity: word_of(e.severity),
                    line: e.console_line(),
                }),
            }
        }
        self.shown.told = list.iter().map(key).collect();
    }

    /// Each pane is a function of its state; a pane whose state is what the page already shows makes no patch at all, and
    /// one that changed makes the diff of its trees.
    fn sync_chrome(&mut self) {
        let functions = self.entry_model().functions.clone();
        if self.chosen.as_ref().is_none_or(|c| !functions.contains(c)) {
            self.chosen = functions.first().cloned();
        }
        let bar = BarState {
            files: self.file_rows(),
            shown: self.texts.shown(),
            can_undo: self.texts.history().depths().0 > 0,
            can_redo: self.texts.history().depths().1 > 0,
            read_only: self
                .texts
                .get(self.texts.shown())
                .and_then(|t| t.read_only)
                .map(|r| format!("{r:?}")),
            in_package: self.texts.get(self.texts.shown()).is_some_and(|t| t.package.is_some()),
            download_line: self.download_line.clone(),
        };
        if self.shown.bar.as_ref() != Some(&bar) {
            self.nodes.patches.extend(self.panes.show_bar(&bar));
            // a refused tree is tried again at the next frame, not taken as shown
            if !self.panes.take_refused() {
                self.shown.bar = Some(bar);
            }
        }
        let run = RunState {
            functions,
            chosen: self.chosen.clone(),
            outcome: self.outcome.clone(),
            programs: self.programs.clone(),
            // the one open: the one chosen, else the file's first
            program: self.program.clone().or_else(|| self.programs.first().cloned()),
        };
        if self.shown.run.as_ref() != Some(&run) {
            self.nodes.patches.extend(self.panes.show_run(&run));
            // a refused tree is tried again at the next frame, not taken as shown
            if !self.panes.take_refused() {
                self.shown.run = Some(run);
            }
        }
        let list = self.diag.list();
        self.tell_console(&list);
        let list = self.diag.list();
        if self.shown.list.as_ref() != Some(&list) {
            self.nodes.patches.extend(self.panes.show_diagnostics(&list));
            // a note is listed but not counted: it is information, not a defect
            let count = list.iter().filter(|e| e.severity != Severity::Note).count();
            if count != self.shown.count {
                self.shown.count = count;
                let panes = self.chrome_panes(count);
                self.dock.retitle(panes);
            }
            if !self.panes.take_refused() {
                self.shown.list = Some(list);
            }
        }
        let status = self.status();
        if self.shown.status.as_ref() != Some(&status) {
            self.nodes.patches.extend(self.panes.show_status(&status));
            // a refused tree is tried again at the next frame, not taken as shown
            if !self.panes.take_refused() {
                self.shown.status = Some(status);
            }
        }
    }

    fn window(&self, hash: u32) -> (Window, Vec<Span16>) {
        let m = self.texts.model();
        let win = self.texts.window();
        let n = m.nlines();
        let (lo, hi) = if win.1 == 0 {
            (0, n)
        } else {
            let lo = win.0.min(n);
            (lo, win.1.clamp(lo, n))
        };
        let line_starts: Vec<u32> = (lo..=hi)
            .map(|i| m.map.utf16(m.line_bytes[i]).unwrap_or(0) as u32)
            .collect();
        let text: Vec<u16> = m.text[m.line_bytes[lo]..m.line_bytes[hi]].encode_utf16().collect();
        let (from, to) = (line_starts[0], line_starts[line_starts.len() - 1]);
        // Spans are sorted by start and never overlap, so the window's are a slice.
        let a = m.spans.partition_point(|s| s.end <= from);
        let b = m.spans.partition_point(|s| s.start < to).max(a);
        let mut spans = m.spans[a..b].to_vec();
        // the Debugger's step, while the text is the one it was made against
        if let Some(mark) = self
            .mark
            .as_ref()
            .filter(|k| k.hash == hash && self.texts.shown_path() == Some(k.file.as_str()))
        {
            let (start, end) = (mark.start.max(from), mark.end.min(to));
            if start < end {
                spans = crate::mark::carve(spans, start, end);
            }
        }
        (
            Window {
                lo: lo as u32,
                hi: hi as u32,
                line_starts,
                text,
            },
            spans,
        )
    }

    /// Builds the frame for what the call changed. `now` schedules the timer a pending settle needs.
    fn frame(&mut self, now: f64, edit: Option<EditStep>) -> Frame {
        // the exports with no time of their own pass 0.0: the settle's timer is still due at the last time heard
        let now = if now > 0.0 { now } else { self.clock };
        self.clock = now;
        self.write_load_slot();
        self.sync_chrome();
        self.sync_agent();
        self.sync_book();
        let hash = wb_abi::text_hash(self.texts.model().text.encode_utf16());
        // a mark of the shown text goes with the first change to it
        let shown_path = self.texts.shown_path().map(str::to_owned);
        if self
            .mark
            .as_ref()
            .is_some_and(|k| Some(k.file.as_str()) == shown_path.as_deref() && k.hash != hash)
        {
            self.mark = None;
        }
        let (window, spans) = self.window(hash);
        let mut patches = self.nodes.take();
        patches.extend(self.dock.render());
        self.requests.extend(self.dock.take_requests());
        let mut requests = std::mem::take(&mut self.requests);
        let (stale, composing) = (self.texts.stale(), self.texts.model().composing);
        let wait = match (self.settle_due, stale) {
            // While an IME composition is open nothing settles, so do not wake every 10 ms to find that out.
            (Some(d), _) => Some((d - now).max(if composing { 150.0 } else { 10.0 })),
            (None, true) => Some(crate::model::QUIET_MS),
            (None, false) => None,
        };
        if let Some(ms) = wait {
            requests.push(Request::Timer {
                ms: ms.clamp(10.0, 1000.0) as u32,
            });
        }
        let (undo_depth, redo_depth) = self.texts.history().depths();
        // The underlines are the shown text's: the Program's findings, or the parser's for a package file.
        let shown_diags = if self.texts.shown() == 0 && self.texts.entry().is_some() {
            self.findings()
        } else {
            &self.texts.model().diags
        };
        let model = self.texts.model();
        // another text is shown than the one the box holds: the box takes the whole of it, caret at its start
        let shown = self.texts.shown();
        // (a step that only places the caret, as the Debugger's mark does in a file it opens, rides along as the caret)
        let moved = self.boxed.filter(|(was, _)| *was != shown);
        let edit = match (moved, edit) {
            (Some((_, len)), step) => {
                let caret = step
                    .filter(|s| s.del == 0 && s.text.is_empty() && s.caret != wb_abi::schema::sentinel::NO_CARET)
                    .map_or(0, |s| s.caret);
                Some(EditStep {
                    start: 0,
                    del: len,
                    text: model.text.encode_utf16().collect(),
                    caret,
                })
            }
            (None, step) => step,
        };
        let boxed = Some((shown, model.len16() as u32));
        let frame = Frame {
            flags: if stale { flags::STALE } else { 0 } | if composing { flags::COMPOSING } else { 0 },
            text_len: model.len16() as u32,
            text_hash: hash,
            nlines: model.nlines() as u32,
            window,
            spans,
            diags: shown_diags.iter().take(MAX_DIAGS).map(|f| f.d.clone()).collect(),
            patches,
            requests,
            edit,
            commits: Vec::new(),
            commit_moves: 0,
            undo_depth: undo_depth as u32,
            redo_depth: redo_depth as u32,
            panic: None,
        };
        self.boxed = boxed;
        frame
    }
}

/// The one change that takes `before` to `after` (UTF-16 units): what differs between the common head and the common tail.
fn net_edit(before: &[u16], after: &[u16]) -> Option<EditStep> {
    if before == after {
        return None;
    }
    let head = before.iter().zip(after).take_while(|(a, b)| a == b).count();
    let tail = before[head..]
        .iter()
        .rev()
        .zip(after[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    Some(EditStep {
        start: head as u32,
        del: (before.len() - head - tail) as u32,
        text: after[head..after.len() - tail].to_vec(),
        caret: wb_abi::schema::sentinel::NO_CARET,
    })
}

fn edit_step(s: Step) -> EditStep {
    EditStep {
        start: s.start as u32,
        del: s.del as u32,
        text: s.text.encode_utf16().collect(),
        caret: s.caret as u32,
    }
}
