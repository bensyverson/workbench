//! The writes a file's runs handed over to be performed (bench/HOST.md `[host.outcome]`): a run that an edit starts is
//! answered interrupted, once each time, for a write equal to one an earlier run handed over. The run worker decides;
//! the editor core keeps the same tally outside it, adding what it is handed and applying what a log tail notes, and
//! sends it with every job for a worker that has none. It holds only since a person last started a run
//! (`RunJob::opens`). A write is kept as a digest of its canonical request alone, so that renaming a port or a part sends nothing again.

use super::log::log_kind;
use std::collections::BTreeMap;
use wb_abi::LogEntry;
use wb_base::{Value, canonical, parse, sha256_hex};
use wb_run::Seconds;

/// How many hex digits of a write's digest are kept: 128 bits.
const DIGEST_DIGITS: usize = 32;

/// What a write is to the tally.
pub(crate) fn key(request: &Value) -> String {
    let mut digest = sha256_hex(canonical(request).as_bytes());
    digest.truncate(DIGEST_DIGITS);
    digest
}

/// One run's dealings with one write.
#[derive(Clone, Debug, Default)]
struct Tally {
    /// How many times it handed the write over.
    written: u32,
    /// The instants of the pushes it held back.
    held: Vec<Seconds>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Writes {
    /// The person's latest start these follow.
    opens: u32,
    /// By file, write and run.
    tallies: BTreeMap<(String, String, u32), Tally>,
}

impl Writes {
    /// A person has started a run `opens` times: what came before the latest is forgotten.
    pub fn start(&mut self, opens: u32) {
        if opens > self.opens {
            self.opens = opens;
            self.tallies.clear();
        }
    }

    pub fn opens(&self) -> u32 {
        self.opens
    }

    /// The newest run of `file` the tally knows of.
    pub fn newest_run(&self, file: &str) -> Option<u32> {
        let runs = self.tallies.keys().filter(|(f, ..)| f == file);
        runs.map(|(.., run)| *run).max()
    }

    pub fn forget(&mut self, file: &str) {
        self.tallies.retain(|(f, ..), _| f != file);
    }

    fn tally(&mut self, file: &str, run: u32, key: &str) -> &mut Tally {
        self.tallies.entry((file.to_owned(), key.to_owned(), run)).or_default()
    }

    /// Run `run` of `file`, started after `opens` starts of a person's, handed the write over.
    pub fn written(&mut self, file: &str, opens: u32, run: u32, key: &str) {
        self.start(opens);
        if opens == self.opens {
            self.tally(file, run, key).written += 1;
        }
    }

    fn of<'a>(&'a self, file: &'a str, key: &'a str) -> impl Iterator<Item = (u32, &'a Tally)> {
        let from = (file.to_owned(), key.to_owned(), 0);
        self.tallies
            .range(from..)
            .take_while(move |((f, k, _), _)| f == file && k == key)
            .map(|((.., run), t)| (*run, t))
    }

    /// Whether run `run` of `file` is still to hold the write back: earlier runs handed it over more times than this
    /// one has held it.
    pub fn owes(&self, file: &str, run: u32, key: &str) -> bool {
        let (mut earlier, mut held) = (0, 0);
        for (r, t) in self.of(file, key) {
            if r == run {
                held += t.held.len();
            } else {
                earlier += t.written as usize;
            }
        }
        earlier > held
    }

    /// Run `run` held the write it pushed at `t`; the answer is the note of it for a log tail.
    pub fn hold(&mut self, file: &str, run: u32, key: &str, t: Seconds) -> LogEntry {
        self.tally(file, run, key).held.push(t);
        entry(
            log_kind::HELD_BACK,
            file,
            [
                ("opens", Value::Number(f64::from(self.opens))),
                ("run", Value::Number(f64::from(run))),
                ("key", Value::string(key)),
                ("T", Value::string(t.text())),
            ],
        )
    }

    /// The writes run `run` of `file` held back, and when.
    pub fn held_by(&self, file: &str, run: u32) -> Vec<(String, Seconds)> {
        self.tallies
            .iter()
            .filter(|((f, _, r), _)| f == file && *r == run)
            .flat_map(|((_, k, _), t)| t.held.iter().map(move |at| (k.clone(), *at)))
            .collect()
    }

    /// What the editor core sends with a job.
    pub fn entries(&self) -> impl Iterator<Item = LogEntry> {
        self.tallies.iter().map(|((file, key, run), t)| {
            let held = t.held.iter().map(|at| Value::string(at.text())).collect();
            entry(
                log_kind::WRITES,
                file,
                [
                    ("opens", Value::Number(f64::from(self.opens))),
                    ("run", Value::Number(f64::from(*run))),
                    ("key", Value::string(key.clone())),
                    ("written", Value::Number(f64::from(t.written))),
                    ("held", Value::Array(held)),
                ],
            )
        })
    }

    /// Takes a job's `WRITES` entries, and answers the highest run number among them.
    pub fn seed(&mut self, entries: &[LogEntry]) -> u32 {
        let mut last = 0;
        for e in entries.iter().filter(|e| e.kind == log_kind::WRITES) {
            let Some(read) = Read::of(e) else {
                continue;
            };
            self.start(read.opens);
            let written = read.value.get("written").and_then(Value::as_f64).unwrap_or(0.0) as u32;
            let held = read.value.get("held").and_then(Value::as_array);
            let held = held.into_iter().flatten().filter_map(|t| Seconds::parse(t.as_str()?));
            let tally = self.tally(&e.name, read.run, &read.key);
            tally.written = written;
            tally.held = held.collect();
            last = last.max(read.run);
        }
        last
    }

    /// Takes what a log tail notes of the writes out of its entries.
    pub fn take_notes(&mut self, entries: &mut Vec<LogEntry>) {
        entries.retain(|e| match e.kind {
            log_kind::FORGET_WRITES => {
                self.forget(&e.name);
                false
            }
            log_kind::HELD_BACK => {
                if let Some(read) = Read::of(e) {
                    self.start(read.opens);
                    let at = read.value.get("T").and_then(Value::as_str).and_then(Seconds::parse);
                    if let Some(at) = at.filter(|_| read.opens == self.opens) {
                        self.tally(&e.name, read.run, &read.key).held.push(at);
                    }
                }
                false
            }
            _ => true,
        });
    }
}

/// The note that a person started `file` afresh.
pub(crate) fn forget_entry(file: &str) -> LogEntry {
    entry(log_kind::FORGET_WRITES, file, [])
}

fn entry<const N: usize>(kind: u32, file: &str, fields: [(&str, Value); N]) -> LogEntry {
    LogEntry {
        stamp: 0,
        kind,
        name: file.to_owned(),
        value: canonical(&Value::object(fields)),
    }
}

/// What a `WRITES` entry and a note of a held write share.
struct Read {
    opens: u32,
    run: u32,
    key: String,
    value: Value,
}

impl Read {
    fn of(e: &LogEntry) -> Option<Read> {
        let value = parse(&e.value).ok()?;
        let number = |name: &str| value.get(name).and_then(Value::as_f64).map(|n| n as u32);
        Some(Read {
            opens: number("opens")?,
            run: number("run")?,
            key: value.get("key")?.as_str()?.to_owned(),
            value,
        })
    }
}
