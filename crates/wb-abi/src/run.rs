//! What crosses between the editor core and the run worker: a [`RunJob`] (the text to check and
//! run) and the [`RunReport`] that answers it. The page forwards both as opaque bytes and never
//! reads them, so they live only here, and the core's `Request::Run` frames carry the job.
//!
//! Layout: little-endian `u32` words and length-prefixed UTF-8 strings. The first word is
//! `schema::VERSION`, the second names the message (`job` or `report`), so one cannot be read as
//! the other.

use crate::page_tree::{PageCell, read_cell, write_cell};
use crate::relay::LogTail;
use crate::schema::{self, job_kind, refusal};
use crate::wire::{KIND_JOB, KIND_REPORT, Reader, Writer};

pub use crate::wire::RunDecodeError;

/// Outcome tags of a report.
const IDLE: u32 = 0;
const VALUE: u32 = 1;
const FAILED: u32 = 2;
const STOPPED: u32 = 3;

/// The text of one settle, to check and run. `job` is the editor core's tag: the report names it
/// again, so the core can tell an answer to the current text from a stale one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunJob {
    pub job: u32,
    pub name: String,
    /// The function to run; `None` when the file has none to run.
    pub function: Option<String>,
    pub text: String,
    /// The history step this job puts in force (version 9).
    pub step: u32,
    /// The history step the text was made on: a run that is not at it refuses the job as stale.
    pub base_step: u32,
    /// How many timeline moves the editor core last heard of.
    pub moves: u32,
    /// A `schema::job_kind`.
    pub kind: u32,
    /// The package files of the step.
    pub files: Vec<RunFile>,
    /// What a recovery replays; empty otherwise.
    pub log: LogTail,
    /// The Program the person chose to open (`wb:open`, the Run pane's Program picker); `None` opens the file's first
    /// Program with views.
    pub program: Option<String>,
    /// How many times a person has started a run (opened a file, chose a Program) by this job: a run the job starts
    /// after a new one is theirs, and one an edit starts is not.
    pub opens: u32,
    /// The log carries the editor core's tally of the writes handed over, an empty one too: a worker that never took
    /// one cannot tell what a new run would repeat.
    pub tally: bool,
}

/// A package file of a step: its path and its bytes, as the file is (a Bench module is UTF-8 text; a picture or a ROM is
/// not, and a `file <c>: Bytes` constant reads it whole).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunFile {
    /// The file's package number in the open workbench (1 for the first; 0 when not told): two packages may share a label,
    /// which is the path's first segment.
    pub pkg: u32,
    pub path: String,
    pub bytes: Vec<u8>,
}

impl RunFile {
    /// The file as text, when its bytes are UTF-8.
    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.bytes).ok()
    }
}

/// A checker finding with its range in bytes of the job's text (the editor maps it to UTF-16
/// against the same text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunDiag {
    pub start: u32,
    pub end: u32,
    /// A `schema::severity`.
    pub severity: u32,
    pub code: String,
    pub message: String,
    pub tip: String,
}

/// What the run came to. Values are canonical JSON text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    Idle(String),
    Value(String),
    Failed(String),
    Stopped(String),
}

impl Default for RunOutcome {
    fn default() -> RunOutcome {
        RunOutcome::Idle(String::new())
    }
}

/// The answer to a [`RunJob`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunReport {
    pub job: u32,
    pub diags: Vec<RunDiag>,
    pub outcome: RunOutcome,
    /// The history step the run is at (version 9).
    pub step: u32,
    /// A `schema::refusal`: why this answers no run.
    pub refusal: u32,
    /// The views the Program declares, by name, as the run worker opened them (version 10): each is a pane of the page.
    /// `None` when it did not look (the text does not check or the views would not open): the panes stay as they are.
    pub views: Option<Vec<String>>,
    /// The title each view's tab shows, in the order of `views`: the view's own `///` title, or its name made readable,
    /// told apart by the part's name when two would read the same. Empty when the run names none (the pane shows its name).
    pub view_titles: Vec<String>,
    /// A workbench file's page tree over those views (version 12): the default arrangement of their panes. `None` for a
    /// file that is not a workbench, or when `views` is.
    pub page: Option<PageCell>,
    /// Every Program of the file the page can open (its language has views), in file order: the Run pane's Program picker.
    /// Empty for a workbench file, which runs whole, and when the run did not look.
    pub programs: Vec<String>,
}

pub(crate) fn write_diag(w: &mut Writer, d: &RunDiag) {
    w.word(d.start);
    w.word(d.end);
    w.word(d.severity);
    w.str(&d.code);
    w.str(&d.message);
    w.str(&d.tip);
}

pub(crate) fn read_diag(r: &mut Reader<'_>) -> Result<RunDiag, RunDecodeError> {
    let (start, end, severity) = (r.word()?, r.word()?, r.word()?);
    use schema::severity::{ERROR, NOTE, WARNING};
    if !matches!(severity, ERROR | WARNING | NOTE) {
        return Err(RunDecodeError::Corrupt("severity"));
    }
    Ok(RunDiag {
        start,
        end,
        severity,
        code: r.str()?,
        message: r.str()?,
        tip: r.str()?,
    })
}

impl RunJob {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_JOB);
        w.word(self.job);
        w.str(&self.name);
        w.word(u32::from(self.function.is_some()));
        w.str(self.function.as_deref().unwrap_or(""));
        w.str(&self.text);
        w.word(self.step);
        w.word(self.base_step);
        w.word(self.moves);
        w.word(self.kind);
        w.word(self.files.len() as u32);
        for f in &self.files {
            w.word(f.pkg);
            w.str(&f.path);
            w.bytes(&f.bytes);
        }
        self.log.write(&mut w);
        w.word(u32::from(self.program.is_some()));
        w.str(self.program.as_deref().unwrap_or(""));
        w.word(self.opens);
        w.word(u32::from(self.tally));
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<RunJob, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_JOB)?;
        let job = r.word()?;
        let name = r.str()?;
        let has = match r.word()? {
            0 => false,
            1 => true,
            _ => return Err(RunDecodeError::Corrupt("function flag")),
        };
        let function = r.str()?;
        let text = r.str()?;
        let (step, base_step, moves, kind) = (r.word()?, r.word()?, r.word()?, r.word()?);
        if kind > job_kind::TEXT_AFTER_LOSS {
            return Err(RunDecodeError::Corrupt("job kind"));
        }
        let n = r.count(12)?;
        let mut files = Vec::with_capacity(n);
        for _ in 0..n {
            files.push(RunFile {
                pkg: r.word()?,
                path: r.str()?,
                bytes: r.bytes()?,
            });
        }
        let log = LogTail::read(&mut r)?;
        let chosen = match r.word()? {
            0 => false,
            1 => true,
            _ => return Err(RunDecodeError::Corrupt("program flag")),
        };
        let program = r.str()?;
        let opens = r.word()?;
        let tally = match r.word()? {
            0 => false,
            1 => true,
            _ => return Err(RunDecodeError::Corrupt("tally flag")),
        };
        r.end()?;
        Ok(RunJob {
            job,
            name,
            function: has.then_some(function),
            text,
            step,
            base_step,
            moves,
            kind,
            files,
            log,
            program: chosen.then_some(program),
            opens,
            tally,
        })
    }
}

impl RunReport {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_REPORT);
        w.word(self.job);
        w.word(self.diags.len() as u32);
        for d in &self.diags {
            write_diag(&mut w, d);
        }
        let (tag, text) = match &self.outcome {
            RunOutcome::Idle(s) => (IDLE, s),
            RunOutcome::Value(s) => (VALUE, s),
            RunOutcome::Failed(s) => (FAILED, s),
            RunOutcome::Stopped(s) => (STOPPED, s),
        };
        w.word(tag);
        w.str(text);
        w.word(self.step);
        w.word(self.refusal);
        w.word(u32::from(self.views.is_some()));
        let views = self.views.as_deref().unwrap_or(&[]);
        w.word(views.len() as u32);
        for v in views {
            w.str(v);
        }
        w.word(self.view_titles.len() as u32);
        for t in &self.view_titles {
            w.str(t);
        }
        w.word(u32::from(self.page.is_some()));
        if let Some(c) = &self.page {
            write_cell(&mut w, c);
        }
        w.word(self.programs.len() as u32);
        for p in &self.programs {
            w.str(p);
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<RunReport, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_REPORT)?;
        let job = r.word()?;
        let n = r.count(24)?;
        let mut diags = Vec::with_capacity(n);
        for _ in 0..n {
            diags.push(read_diag(&mut r)?);
        }
        let tag = r.word()?;
        let text = r.str()?;
        let outcome = match tag {
            IDLE => RunOutcome::Idle(text),
            VALUE => RunOutcome::Value(text),
            FAILED => RunOutcome::Failed(text),
            STOPPED => RunOutcome::Stopped(text),
            _ => return Err(RunDecodeError::Corrupt("outcome")),
        };
        let (step, refusal_word) = (r.word()?, r.word()?);
        if refusal_word > refusal::DEFERRED {
            return Err(RunDecodeError::Corrupt("refusal"));
        }
        let has = match r.word()? {
            0 => false,
            1 => true,
            _ => return Err(RunDecodeError::Corrupt("views flag")),
        };
        let n = r.count(4)?;
        let mut names = Vec::with_capacity(n);
        for _ in 0..n {
            names.push(r.str()?);
        }
        if !has && !names.is_empty() {
            return Err(RunDecodeError::Corrupt("views"));
        }
        let n = r.count(4)?;
        if n > names.len() {
            return Err(RunDecodeError::Corrupt("view titles"));
        }
        let mut view_titles = Vec::with_capacity(n);
        for _ in 0..n {
            view_titles.push(r.str()?);
        }
        let page = match r.word()? {
            0 => None,
            1 => Some(read_cell(&mut r, 0)?),
            _ => return Err(RunDecodeError::Corrupt("page flag")),
        };
        let n = r.count(4)?;
        let mut programs = Vec::with_capacity(n);
        for _ in 0..n {
            programs.push(r.str()?);
        }
        r.end()?;
        Ok(RunReport {
            job,
            diags,
            outcome,
            step,
            refusal: refusal_word,
            views: has.then_some(names),
            view_titles,
            page,
            programs,
        })
    }
}
