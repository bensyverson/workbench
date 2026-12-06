//! What crosses between the editor core and the run worker: a [`RunJob`] (the text to check and
//! run) and the [`RunReport`] that answers it. The page forwards both as opaque bytes and never
//! reads them, so they live only here, and the core's `Request::Run` frames carry the job.
//!
//! Layout: little-endian `u32` words and length-prefixed UTF-8 strings. The first word is
//! `schema::VERSION`, the second names the message (`job` or `report`), so one cannot be read as
//! the other.

use crate::schema::{self, VERSION};

const KIND_JOB: u32 = 1;
const KIND_REPORT: u32 = 2;

/// Outcome tags of a report.
const IDLE: u32 = 0;
const VALUE: u32 = 1;
const FAILED: u32 = 2;
const STOPPED: u32 = 3;

/// Why bytes are not a job or a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunDecodeError {
    Short,
    Version(u32),
    Corrupt(&'static str),
}

/// The text of one settle, to check and run. `job` is the editor core's tag: the report names it
/// again, so the core can tell an answer to the current text from a stale one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunJob {
    pub job: u32,
    pub name: String,
    /// The function to run; `None` when the file has none to run.
    pub function: Option<String>,
    pub text: String,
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

/// The answer to a [`RunJob`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunReport {
    pub job: u32,
    pub diags: Vec<RunDiag>,
    pub outcome: RunOutcome,
}

struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u32) -> Writer {
        let mut w = Writer(Vec::new());
        w.word(VERSION);
        w.word(kind);
        w
    }
    fn word(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.word(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], kind: u32) -> Result<Reader<'a>, RunDecodeError> {
        let mut r = Reader { bytes, at: 0 };
        let v = r.word()?;
        if v != VERSION {
            return Err(RunDecodeError::Version(v));
        }
        if r.word()? != kind {
            return Err(RunDecodeError::Corrupt("kind"));
        }
        Ok(r)
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], RunDecodeError> {
        let end = self.at.checked_add(n).ok_or(RunDecodeError::Short)?;
        let b = self.bytes.get(self.at..end).ok_or(RunDecodeError::Short)?;
        self.at = end;
        Ok(b)
    }
    fn word(&mut self) -> Result<u32, RunDecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn str(&mut self) -> Result<String, RunDecodeError> {
        let n = self.word()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| RunDecodeError::Corrupt("utf-8"))
    }
    /// A message ends where its last field does: more bytes mean it is not the message.
    fn end(&self) -> Result<(), RunDecodeError> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(RunDecodeError::Corrupt("trailing bytes"))
        }
    }
}

impl RunJob {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_JOB);
        w.word(self.job);
        w.str(&self.name);
        w.word(u32::from(self.function.is_some()));
        w.str(self.function.as_deref().unwrap_or(""));
        w.str(&self.text);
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
        r.end()?;
        Ok(RunJob {
            job,
            name,
            function: has.then_some(function),
            text,
        })
    }
}

impl RunReport {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_REPORT);
        w.word(self.job);
        w.word(self.diags.len() as u32);
        for d in &self.diags {
            w.word(d.start);
            w.word(d.end);
            w.word(d.severity);
            w.str(&d.code);
            w.str(&d.message);
            w.str(&d.tip);
        }
        let (tag, text) = match &self.outcome {
            RunOutcome::Idle(s) => (IDLE, s),
            RunOutcome::Value(s) => (VALUE, s),
            RunOutcome::Failed(s) => (FAILED, s),
            RunOutcome::Stopped(s) => (STOPPED, s),
        };
        w.word(tag);
        w.str(text);
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<RunReport, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_REPORT)?;
        let job = r.word()?;
        let n = r.word()?;
        let mut diags = Vec::new();
        for _ in 0..n {
            let (start, end, severity) = (r.word()?, r.word()?, r.word()?);
            if severity != schema::severity::ERROR && severity != schema::severity::WARNING {
                return Err(RunDecodeError::Corrupt("severity"));
            }
            diags.push(RunDiag {
                start,
                end,
                severity,
                code: r.str()?,
                message: r.str()?,
                tip: r.str()?,
            });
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
        r.end()?;
        Ok(RunReport { job, diags, outcome })
    }
}
