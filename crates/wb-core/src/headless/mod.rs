//! The headless page (leaf E01FCf): the page's two cores in one process, with no browser, on a virtual clock, driven by
//! `wb-verbs` commands. It is the base of `wb run` (project/2026-12-08-wb-run-design.md, sections 4, 5 and 8, and its
//! rulings): the editor core (`Session::with_remote_runs`) and the run worker (`SessionRun`) are joined as
//! `web/relay.js` and `web/boot.js` join them (`host.rs`), the clock moves only on command (`clock.rs`), the patches are
//! kept as a DOM without a browser (`mirror.rs`), and each command answers a [`Block`] of typed rows (`exec.rs`), printed
//! as text or as one JSON object (`print.rs`). Its decisions are all here, in Rust; the CLI only reads stdin and writes
//! the files a block names.
//!
//! A later leaf adds its verbs in a file of its own here and one arm in `exec.rs`'s dispatch.

mod addressing;
mod affine;
mod ask;
mod audio;
pub(crate) mod book_verbs;
pub(crate) mod book_world;
mod clock;
mod effects;
mod exec;
mod expect;
mod fetch;
#[cfg(test)]
mod fit_tests;
mod gestures;
mod hit;
mod host;
mod layouts;
mod live;
mod meter;
mod mirror;
mod names;
mod panel_text;
mod pick;
mod policy;
pub(crate) mod print;
mod render;
mod resolve;
mod responses;
mod shot;
mod tool;

use crate::Session;
use crate::session_run::SessionRun;
use crate::texts::Open;
use wb_verbs::{Command, Surface, Verb, VerbError};

/// The page's own codes for a command `wb run` refused or that failed.
pub mod codes {
    /// A verb of the table that the headless page does not run yet.
    pub const NOT_BUILT: &str = "WB020";
    /// `diagnostics` listed an error.
    pub const DIAGNOSTIC_ERROR: &str = "WB021";
    /// An argument that does not resolve against the open workbench: no such pane, a value that is not a number.
    pub const UNRESOLVED: &str = "WB022";
    /// `@<T>` names a time the clock has passed.
    pub const PAST: &str = "WB023";
    /// The command needs a run and the page has none (the file does not build, or holds no Program with views).
    pub const NO_RUN: &str = "WB024";
    /// A gesture's element has no node at or above it that listens to the pointer events the gesture sends.
    pub const NOTHING_HEARS: &str = "WB030";
    /// `key` names a code the run's key table does not route.
    pub const KEY_UNBOUND: &str = "WB031";
    /// A `wait` or `@<T>` that asks the clock to move further than one move may.
    pub const TOO_FAR: &str = "WB025";
    /// An `expect` whose subject did not hold.
    pub const EXPECT_FAILED: &str = "WB026";
}

/// Every code the headless page gives, for the registry.
pub const CODES: &[wb_base::Code] = &[
    wb_base::Code {
        code: codes::NOT_BUILT,
        severity: wb_base::Severity::Error,
        title: "A verb of the command table that `wb run` does not run yet",
    },
    wb_base::Code {
        code: codes::DIAGNOSTIC_ERROR,
        severity: wb_base::Severity::Error,
        title: "`diagnostics` found an error-severity row in the page's Diagnostics list",
    },
    wb_base::Code {
        code: codes::UNRESOLVED,
        severity: wb_base::Severity::Error,
        title: "A command's argument does not resolve against the open workbench (no such pane, not a number)",
    },
    wb_base::Code {
        code: codes::PAST,
        severity: wb_base::Severity::Error,
        title: "A line's `@<T>` names a time the headless clock has already passed",
    },
    wb_base::Code {
        code: codes::NO_RUN,
        severity: wb_base::Severity::Error,
        title: "The command needs a run and the page has none: the file does not build or holds no Program with views",
    },
    wb_base::Code {
        code: codes::NOTHING_HEARS,
        severity: wb_base::Severity::Error,
        title: "A gesture's element, or what holds it, listens to none of the pointer events the gesture sends",
    },
    wb_base::Code {
        code: codes::KEY_UNBOUND,
        severity: wb_base::Severity::Error,
        title: "`key` names a code the run's key table does not route",
    },
    wb_base::Code {
        code: codes::TOO_FAR,
        severity: wb_base::Severity::Error,
        title: "A `wait` or `@<T>` asks the headless clock to move further than one move may (an hour)",
    },
    wb_base::Code {
        code: codes::EXPECT_FAILED,
        severity: wb_base::Severity::Error,
        title: "An `expect` did not hold: the subject read was not what the line said",
    },
];

/// One row of a command's answer. Each starts with its kind when printed, so a script greps it.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// Where the run stands after a command that moved the clock: the run's T, in seconds.
    At(f64),
    /// A line of part `part`'s `text` hook.
    Text { part: String, line: String },
    /// A line of a view's outline (`wb preview --markup`'s rows) or a panel's.
    View { pane: String, line: String },
    /// A line of what a pane the kit draws shows (the Timeline, the params form, a workbench's text pane).
    Pane { pane: String, line: String },
    /// A row of the Diagnostics list, as the page prints it to the console (`Entry::console_line`).
    Diag(String),
    /// One addressable thing, as a line ready to run: its kind, the line, and what to know of it (a range, a place).
    Name {
        kind: NameKind,
        line: String,
        about: String,
    },
    /// A file the command made, for the executable to write (the library writes none).
    File { path: String, bytes: Vec<u8> },
    /// A view's nodes the command changed.
    Changed { pane: String, count: usize },
    /// A line of a file a command changed (`file:line`), as it was and as it is: the edit a `set`, a Control with `to:`, an
    /// `edit`, an action's edits or a Grip's release made.
    Edit {
        file: String,
        line: usize,
        old: String,
        new: String,
    },
    /// What an `expect` read of its subject.
    Read { subject: String, value: String },
    /// Something the page set aside and says once (a GPU surface not drawn headless).
    Note(String),
    /// The sound since the last read: `audio`'s answer, and the look after a command that moved the clock.
    Audio(AudioRow),
    /// A line of what `layouts` measured: a size, the dock, a pane's box, a view listed as unmeasured.
    Layout(String),
    /// The wall clock a `WallTime` reads from now on, as `now at=` set it (`2026-03-01T23:59:59-05:00`).
    Wall(String),
    /// A `persist` field the store now keeps, and its value as JSON.
    Store { field: String, value: String },
    /// A request a step pushed, performed after the instant, as Bench text.
    Effect { port: String, request: String },
    /// An input the host gave the run: a request's outcome, as Bench text.
    Input { port: String, value: String },
    /// A finding the author said must not happen (a `.fit` box that overflows, a `.px(n)` box squeezed): information
    /// that is warned of. It never fails a command.
    Warn(String),
}

/// A reading of the run's sound: levels in dB (a floor of -120 for silence) and the strongest partial.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioRow {
    /// How many samples (per channel) the window holds; 0 when the clock made none.
    pub samples: usize,
    pub peak_db: f64,
    pub rms_db: f64,
    pub pitch: Option<Pitch>,
}

/// The strongest partial of a window, in Hz, with the nearest equal-tempered note (A4 = 440 Hz) and the cents between.
#[derive(Clone, Debug, PartialEq)]
pub struct Pitch {
    pub hz: f64,
    pub note: String,
    pub cents: f64,
}

impl AudioRow {
    /// The row as `audio` prints it after its kind.
    pub fn text(&self) -> String {
        let mut t = format!("peak {:.1} dB  rms {:.1} dB", self.peak_db, self.rms_db);
        if let Some(p) = &self.pitch {
            t.push_str(&format!("  pitch {:.1} Hz  {} {:+.0} cents", p.hz, p.note, p.cents));
        }
        t
    }
}

/// What a `names` row names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    Pane,
    Program,
    Control,
    Param,
    Action,
    Element,
}

impl NameKind {
    pub fn word(self) -> &'static str {
        match self {
            NameKind::Pane => "pane",
            NameKind::Program => "program",
            NameKind::Control => "control",
            NameKind::Param => "param",
            NameKind::Action => "action",
            NameKind::Element => "element",
        }
    }
}

/// How a command ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// Done, or not done for a reason that is no failure (a verb not run headless).
    Note(String),
    Error {
        code: String,
        message: String,
        tip: String,
    },
    /// Not run: an act on an earlier line failed (`line`, 1-based), so the run is not in the state this line means.
    Cascaded {
        line: usize,
    },
}

impl Status {
    fn error(code: &str, message: impl Into<String>, tip: impl Into<String>) -> Status {
        Status::Error {
            code: code.to_owned(),
            message: message.into(),
            tip: tip.into(),
        }
    }

    fn of_verb_error(e: &VerbError) -> Status {
        Status::error(e.code, e.message.clone(), e.tip.clone())
    }

    pub fn failed(&self) -> bool {
        matches!(self, Status::Error { .. })
    }
}

/// One command's answer: the command in its canonical form, its rows and how it ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// The script line it came from (1-based), when it came from a script.
    pub line: Option<usize>,
    /// The canonical line (`Command::to_line`), or the line as written when it did not parse.
    pub command: String,
    pub rows: Vec<Row>,
    pub status: Status,
}

/// A script's answers, a block per command line (blank lines and comments make none).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Batch {
    pub blocks: Vec<Block>,
}

impl Batch {
    /// How many blocks ended ok (a note counts), failed and were cascaded.
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut c = (0, 0, 0);
        for b in &self.blocks {
            match b.status {
                Status::Ok | Status::Note(_) => c.0 += 1,
                Status::Error { .. } => c.1 += 1,
                Status::Cascaded { .. } => c.2 += 1,
            }
        }
        c
    }

    pub fn failed(&self) -> bool {
        self.counts().1 > 0
    }
}

/// What a verb does to the run, for the batch rule (project/agents/cli-design.md ▸ Batches, as the wb run design's
/// rulings read it): a failed act leaves the run in a state the script did not mean, so the acts and assertions after it
/// are cascaded; a failed assertion or look changes nothing, so the next lines run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Act,
    Assert,
    Look,
}

pub fn effect(verb: Verb) -> Effect {
    match verb {
        Verb::Expect | Verb::Diagnostics => Effect::Assert,
        Verb::Print
        | Verb::Names
        | Verb::Record
        | Verb::Layouts
        | Verb::Audio
        | Verb::Shot
        | Verb::Book
        | Verb::Ask => Effect::Look,
        _ => Effect::Act,
    }
}

/// The block of a line that was refused: bad grammar keeps the refusal's own code (and cascades); an `expect` refused for
/// its arguments is `WB026`, an assertion that failed.
pub fn refused_block(line: usize, raw: &str, e: &VerbError) -> Block {
    let status = if e.is_assertion_refusal() {
        Status::error(codes::EXPECT_FAILED, e.message.clone(), e.tip.clone())
    } else {
        Status::of_verb_error(e)
    };
    Block {
        line: Some(line),
        command: raw.trim().to_owned(),
        rows: Vec::new(),
        status,
    }
}

/// The headless page: a workbench opened as the page opens it, on a clock that moves only on command.
pub struct Page {
    host: host::Host,
}

impl Page {
    /// Opens `open` (the Program and its packages' files, as the page's `loadTexts` does) and settles it: the run is
    /// asked for, taken and shown before this returns, with the clock at 0.
    pub fn open(open: Open) -> Page {
        Page {
            host: host::Host::open(open),
        }
    }

    /// `open` on a headless host simulated by `settings` (`wb run --deny`): what it denies is not offered, so a Program
    /// that uses it runs without it (`[host.headless]`).
    pub fn open_with(open: Open, settings: &wb_host::Settings) -> Page {
        Page {
            host: host::Host::open_with(open, settings, None, None, LiveReads::default()),
        }
    }

    /// [`Page::open_with`] or [`Page::open_with_store`], with the runs' hooks on `c` (`wb run --engine c`).
    pub fn open_on(
        open: Open,
        settings: &wb_host::Settings,
        store: Option<&str>,
        c: Option<&'static dyn bench_lir::session::Backend>,
    ) -> Result<Page, String> {
        Page::open_live(open, settings, store, c, LiveReads::default())
    }

    /// [`Page::open_on`] for a run whose tool calls are performed for real by the servers of `reads`
    /// ([`Live::reads`]): the run judges their calls by it from the opening on, so it is told here and not later.
    pub fn open_live(
        open: Open,
        settings: &wb_host::Settings,
        store: Option<&str>,
        c: Option<&'static dyn bench_lir::session::Backend>,
        reads: LiveReads,
    ) -> Result<Page, String> {
        let document = match store.map(wb_base::parse) {
            None => None,
            Some(Ok(document @ wb_base::Value::Object(_))) => Some(document),
            Some(_) => return Err("not a JSON object".to_owned()),
        };
        Ok(Page {
            host: host::Host::open_with(open, settings, document, c, reads),
        })
    }

    /// `open_with` on a store of `persist` values (`wb run --store`): the text of the file, `{}` for a new one. A text that
    /// is not a JSON object is refused, so that its file is never written over.
    pub fn open_with_store(open: Open, settings: &wb_host::Settings, store: &str) -> Result<Page, String> {
        Page::open_on(open, settings, Some(store), None)
    }

    /// What to say of a run that is not on the engine it was asked to play on (`wb run --engine c`): a line a build.
    pub fn engine_notes(&self) -> Vec<String> {
        self.host.run.engine_notes()
    }

    /// The store's text as the run last asked it kept, a newline after it; `None` for a page given no store.
    pub fn store_text(&self) -> Option<String> {
        self.host.store.as_ref().map(|s| format!("{}\n", wb_base::canonical(s)))
    }

    /// Gives the page the workbench's book (its `book/` files as (`book/<file>`, text)), which `book` and `play` read.
    pub fn with_book(mut self, files: &[(String, String)]) -> Page {
        self.host.book = wb_book::Book::new(files);
        self
    }

    /// Gives `pick` its files: `read` answers a path as the script wrote it with the file's bytes, `None` for one it has
    /// not (the core does no I/O of its own: `wb run` reads the disk, a test an in-memory table).
    pub fn with_files(mut self, read: impl Fn(&str) -> Option<Vec<u8>> + 'static) -> Page {
        self.host.files = Some(Box::new(read));
        self
    }

    /// The answers `wb run --responses` gives fetches (`[host.responses]`): the file's `text`, `body` reading a row's
    /// body file. A text that does not read is refused, with why.
    pub fn with_responses(mut self, text: &str, body: impl Fn(&str) -> Option<Vec<u8>>) -> Result<Page, String> {
        self.host.responses = Some(responses::Responses::read(text, &body)?);
        Ok(self)
    }

    /// The writes `wb run --policy` allows (`[host.policy]`): the file's `text`. A text that does not read is refused,
    /// with why.
    pub fn with_policy(mut self, text: &str) -> Result<Page, String> {
        self.host.policy = Some(policy::Policy::read(text)?);
        Ok(self)
    }

    /// The fetches no row of the response file answered, as text.
    pub fn unmatched_requests(&self) -> &[String] {
        &self.host.unmatched
    }

    /// Gives `Save` somewhere to write: `write` takes a file's name (checked: no folder) and bytes. Without one a save
    /// is `done` and written nowhere.
    pub fn with_writer(mut self, write: impl Fn(&str, &[u8]) -> Result<(), String> + 'static) -> Page {
        self.host.files_out.writer = Some(Box::new(write));
        self
    }

    /// Gives `Decode` and `Encode` their codecs (the core has none of its own: `wb run` brings its own). Without them a
    /// request is refused `.notOffered`.
    pub fn with_codecs(mut self, codecs: impl wb_host::PictureCodecs + 'static) -> Page {
        self.host.codecs = Some(Box::new(codecs));
        self
    }

    /// Clicks the Book pane's link whose target is `target` (`wb:open?name=...`), as the page does, and settles. False
    /// when the pane draws no such link (the page shows another page of the book, or none).
    pub fn click_book_link(&mut self, target: &str) -> bool {
        self.host.activate_book_link(target)
    }

    /// Runs one command and answers its block.
    pub fn exec(&mut self, cmd: &Command) -> Block {
        exec::exec(&mut self.host, cmd, None)
    }

    /// [`Page::exec`] for what runs ahead of a script (`--diagnostics`, `--layouts`): where calls are real
    /// ([`Page::with_live`]), what the opening asked for still waits, so that the script's first line can answer it.
    pub fn exec_ahead(&mut self, cmd: &Command) -> Block {
        self.host.ahead = true;
        let block = self.exec(cmd);
        self.host.ahead = false;
        block
    }

    /// Runs a script, a command a line, by the house batch rule: a failed act cascades every later act and assertion
    /// (each reported, not run); a failed assertion or look lets the next lines run. A line that does not parse is a failed
    /// act.
    pub fn run_script(&mut self, script: &str) -> Batch {
        self.run_script_on(script, Surface::Headless)
    }

    /// [`Page::run_script`] for the commands `surface` carries (the in-page agent's has no files and no `ask`).
    pub fn run_script_on(&mut self, script: &str, surface: Surface) -> Batch {
        let mut batch = Batch::default();
        let mut failed_act: Option<usize> = None;
        // a stopped run is read in `diagnostics`, so the trap that failed an act does not cascade it
        let mut by_halt = false;
        for (i, raw) in script.lines().enumerate() {
            let n = i + 1;
            let cmd = match wb_verbs::parse_line(raw, surface) {
                Ok(None) => continue,
                Ok(Some(c)) => c,
                Err(e) => {
                    batch.blocks.push(refused_block(n, raw, &e));
                    // an `expect` refused for its arguments is an assertion that failed, and changes no state
                    if !e.is_assertion_refusal() {
                        self.host.script_failed = true;
                        failed_act.get_or_insert(n);
                    }
                    continue;
                }
            };
            let kind = effect(cmd.verb);
            let reads_the_stop = by_halt && cmd.verb == Verb::Diagnostics;
            if let (Some(at), Effect::Act | Effect::Assert, false) = (failed_act, kind, reads_the_stop) {
                batch.blocks.push(Block {
                    line: Some(n),
                    command: cmd.to_line(),
                    rows: Vec::new(),
                    status: Status::Cascaded { line: at },
                });
                continue;
            }
            let block = exec::exec(&mut self.host, &cmd, Some(n));
            if block.status.failed() && kind == Effect::Act && failed_act.is_none() {
                self.host.script_failed = true;
                failed_act = Some(n);
                by_halt = self.host.halted;
            }
            batch.blocks.push(block);
        }
        batch
    }

    /// Answers what still waits when a script has ended (`wb run`): the block of it, `None` when nothing did.
    pub fn finish(&mut self) -> Option<Block> {
        exec::finish(&mut self.host)
    }

    /// What a Program file that calls out uses, as `wb check` says it for a workbench file (which lists its own):
    /// `None` for one that calls nowhere.
    pub fn uses_note(&self) -> Option<String> {
        self.host.run.uses_note()
    }

    /// The clock: seconds of display time since the page opened.
    pub fn clock(&self) -> f64 {
        self.host.clock_seconds()
    }

    /// Shows text `i` of the Editor's picker and hands the box `text` as its whole text, as typing does (one edit, settled).
    pub fn edit_text(&mut self, i: usize, text: &str) {
        self.host.show_text(i);
        self.host.set_editor_text(text);
    }

    /// The editor core, as the page holds it.
    pub fn session(&self) -> &Session {
        &self.host.editor
    }

    /// The run worker's session.
    pub fn run(&self) -> &SessionRun {
        &self.host.run
    }
}

pub use crate::session_run::LiveReads;
pub use live::{KeptWriter, Live, MOST_LIVE_REQUESTS};
pub use render::{batch_json, batch_text, block_json, block_text};
