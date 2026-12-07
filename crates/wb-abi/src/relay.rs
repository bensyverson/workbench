//! What one instance tells the other, and the page only carries (version 9): the tail of the run's
//! log, the run's findings slots, and a table of keys. Each is the bytes of a `LOG`, `SLOTS` or
//! `KEYS` request; the page forwards the first two unread, and reads the third only to match keys.

use crate::run::{RunDiag, read_diag, write_diag};
use crate::wire::{KIND_KEYS, KIND_LOG, KIND_SLOTS, Reader, RunDecodeError, Writer};

/// One input the run logged. The editor core keeps the log, not the record, to replay after a loss.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogEntry {
    /// When it happened, in the run's own units.
    pub stamp: u64,
    /// What kind of entry; the session's to define.
    pub kind: u32,
    pub name: String,
    /// The value as canonical JSON. A rebuild's is the edit `{ start, del, insert }` against the text in force before it.
    pub value: String,
}

/// The log's cut and its new entries: the index the log is cut to first (a rewind that drops cuts it), then what follows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogTail {
    pub cut_to: u32,
    pub entries: Vec<LogEntry>,
}

impl LogTail {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_LOG);
        self.write(&mut w);
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<LogTail, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_LOG)?;
        let t = LogTail::read(&mut r)?;
        r.end()?;
        Ok(t)
    }

    /// The tail as a field of a larger message (a recovery job carries the log).
    pub(crate) fn write(&self, w: &mut Writer) {
        w.word(self.cut_to);
        w.word(self.entries.len() as u32);
        for e in &self.entries {
            w.long(e.stamp);
            w.word(e.kind);
            w.str(&e.name);
            w.str(&e.value);
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<LogTail, RunDecodeError> {
        let cut_to = r.word()?;
        let n = r.count(20)?;
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            entries.push(LogEntry {
                stamp: r.long()?,
                kind: r.word()?,
                name: r.str()?,
                value: r.str()?,
            });
        }
        Ok(LogTail { cut_to, entries })
    }
}

/// The run's findings, by slot: what the run itself said, what halted it, and the package tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunSlots {
    pub run: Vec<RunDiag>,
    pub halted: Vec<RunDiag>,
    pub tests: Vec<RunDiag>,
}

impl RunSlots {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_SLOTS);
        for list in [&self.run, &self.halted, &self.tests] {
            w.word(list.len() as u32);
            for d in list {
                write_diag(&mut w, d);
            }
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<RunSlots, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_SLOTS)?;
        let mut lists: [Vec<RunDiag>; 3] = Default::default();
        for list in &mut lists {
            let n = r.count(24)?;
            for _ in 0..n {
                list.push(read_diag(&mut r)?);
            }
        }
        r.end()?;
        let [run, halted, tests] = lists;
        Ok(RunSlots { run, halted, tests })
    }
}

/// A key the page routes to an instance: the physical key (`KeyboardEvent.code`), an optional letter
/// (matched first, so a layout that moves the letter still finds it) and the modifiers it needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyEntry {
    pub code: String,
    /// The `KeyboardEvent.key` letter; empty to match by `code` alone.
    pub key: String,
    /// `schema::mods` bits that must be held exactly, or `schema::key_mods::ANY`.
    pub mods: u32,
}

/// An instance's keys: the page keeps the last table each instance sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyTable {
    pub entries: Vec<KeyEntry>,
}

impl KeyTable {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_KEYS);
        w.word(self.entries.len() as u32);
        for e in &self.entries {
            w.str(&e.code);
            w.str(&e.key);
            w.word(e.mods);
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<KeyTable, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_KEYS)?;
        let n = r.count(12)?;
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            entries.push(KeyEntry {
                code: r.str()?,
                key: r.str()?,
                mods: r.word()?,
            });
        }
        r.end()?;
        Ok(KeyTable { entries })
    }
}
