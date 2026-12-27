//! The writes a file's runs handed over to be performed (bench/HOST.md `[host.outcome]`): a run that an edit starts
//! does not repeat by itself a write equal to one an earlier run handed over. A person is asked, told it was already
//! sent; headless it is answered interrupted, once for each time. The run worker decides;
//! the editor core keeps the same tally outside it, adding what it is handed and applying what a log tail notes, and
//! sends it with every job for a worker that has none. It holds only since a person last started a run
//! (`RunJob::opens`). A write is kept as a digest of its canonical request alone, so that renaming a port or a part sends nothing again. The
//! asks handed over are tallied beside them, for the stored answer of one made before (`[host.ask]`).

use super::log::log_kind;
use std::collections::BTreeMap;
use wb_abi::LogEntry;
use wb_base::{Value, canonical, parse, sha256_hex};
use wb_host::Destination;
use wb_run::Seconds;

/// How many hex digits of a write's digest are kept: 128 bits.
const DIGEST_DIGITS: usize = 32;

/// What a write is to the tally. Its destination's limit is no part of it: changing one sends nothing again.
pub(crate) fn key(request: &Value) -> String {
    let mut request = request.clone();
    if let Value::Object(fields) = &mut request
        && let Some(to) = fields.get("to").map(wb_host::without_limit)
    {
        fields.insert("to".to_owned(), to);
    }
    let mut digest = sha256_hex(canonical(&request).as_bytes());
    digest.truncate(DIGEST_DIGITS);
    digest
}

/// One run's dealings with one write.
const ASK: &str = "ask:";

/// What an ask is to the tally. An ask is a read and is never held back: the tally only says whether an earlier run
/// made an equal one, whose stored answer will then do. Its keys cannot meet a write's.
pub(crate) fn ask_key(request: &Value) -> String {
    format!("{ASK}{}", key(request))
}

/// The key a handed request is tallied under: a write's, an ask's or a tool call's. A read of an endpoint is not
/// tallied. A tool that reads is, so that a call shown to a person can be said to be already sent; no read is held back.
pub(crate) fn tallied(request: &Value) -> Option<String> {
    match request.get("to").and_then(Destination::of) {
        Some(Destination::Model) => Some(ask_key(request)),
        Some(Destination::Tool) => Some(key(request)),
        Some(Destination::Endpoint) | None => wb_host::writes(request).then(|| key(request)),
    }
}

/// Which part of which run: the run's number, and how often its state had started over. What was handed over before
/// the latest start is as an earlier run's (`[host.outcome]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Era {
    pub run: u32,
    pub restarts: u32,
}

/// One run's dealings with one write.
#[derive(Clone, Debug, Default)]
struct Tally {
    /// How many times it handed the write over.
    written: u32,
    /// The instants of the pushes it held back. An ask is never held: its tally has the instant it was first handed
    /// over at.
    held: Vec<Seconds>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Writes {
    /// The person's latest start these follow.
    opens: u32,
    /// By file, write and era.
    tallies: BTreeMap<(String, String, Era), Tally>,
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
        runs.map(|(.., era)| era.run).max()
    }

    pub fn forget(&mut self, file: &str) {
        self.tallies.retain(|(f, ..), _| f != file);
    }

    fn tally(&mut self, file: &str, era: Era, key: &str) -> &mut Tally {
        self.tallies.entry((file.to_owned(), key.to_owned(), era)).or_default()
    }

    /// `era` of `file`, started after `opens` starts of a person's, handed over the request pushed at `t`.
    pub fn written(&mut self, file: &str, opens: u32, era: Era, key: &str, t: Seconds) {
        self.start(opens);
        if opens == self.opens {
            let tally = self.tally(file, era, key);
            tally.written += 1;
            if key.starts_with(ASK) && tally.held.is_empty() {
                tally.held.push(t);
            }
        }
    }

    fn of<'a>(&'a self, file: &'a str, key: &'a str) -> impl Iterator<Item = (Era, &'a Tally)> {
        let from = (file.to_owned(), key.to_owned(), Era::default());
        self.tallies
            .range(from..)
            .take_while(move |((f, k, _), _)| f == file && k == key)
            .map(|((.., era), t)| (*era, t))
    }

    /// Whether another era of `file` handed the write over and `era` has not: the person has not said yes to an equal
    /// one in this run and era (`[host.approval]`).
    pub fn sent_before(&self, file: &str, era: Era, key: &str) -> bool {
        let mut other = false;
        for (e, t) in self.of(file, key) {
            if t.written > 0 && e == era {
                return false;
            }
            other |= t.written > 0;
        }
        other
    }

    /// Whether `era` of `file` is still to hold the write back: earlier eras handed it over more times than this one
    /// has held it.
    pub fn owes(&self, file: &str, era: Era, key: &str) -> bool {
        let (mut earlier, mut held) = (0, 0);
        for (e, t) in self.of(file, key) {
            if e == era {
                held += t.held.len();
            } else {
                earlier += t.written as usize;
            }
        }
        earlier > held
    }

    /// Whether the ask pushed at `t` by `era` of `file` takes the stored answer: an earlier era made an equal one, and
    /// this one has not, or first did at this same instant.
    pub fn made_before(&self, file: &str, era: Era, key: &str, t: Seconds) -> bool {
        let (mut earlier, mut later) = (false, false);
        for (e, tally) in self.of(file, key) {
            if e == era {
                later = tally.held.first().is_some_and(|first| *first != t);
            } else {
                earlier = true;
            }
        }
        earlier && !later
    }

    /// The write `era` of `file` handed over never left: it is not counted. The answer is the note of it for a log tail,
    /// which takes it off the editor core's tally.
    pub fn never_left(&mut self, file: &str, era: Era, key: &str) -> LogEntry {
        self.take_back(file, era, key);
        entry(
            log_kind::NEVER_LEFT,
            file,
            [
                ("opens", Value::Number(f64::from(self.opens))),
                ("run", Value::Number(f64::from(era.run))),
                ("restarts", Value::Number(f64::from(era.restarts))),
                ("key", Value::string(key)),
            ],
        )
    }

    /// One fewer of what `era` of `file` handed over. The tally stays, as its run number is one the file has had.
    pub fn take_back(&mut self, file: &str, era: Era, key: &str) {
        if let Some(t) = self.tallies.get_mut(&(file.to_owned(), key.to_owned(), era)) {
            t.written = t.written.saturating_sub(1);
        }
    }

    /// `era` held the write it pushed at `t`; the answer is the note of it for a log tail.
    pub fn hold(&mut self, file: &str, era: Era, key: &str, t: Seconds) -> LogEntry {
        self.tally(file, era, key).held.push(t);
        entry(
            log_kind::HELD_BACK,
            file,
            [
                ("opens", Value::Number(f64::from(self.opens))),
                ("run", Value::Number(f64::from(era.run))),
                ("restarts", Value::Number(f64::from(era.restarts))),
                ("key", Value::string(key)),
                ("T", Value::string(t.text())),
            ],
        )
    }

    /// The writes run `run` of `file` held back, and when, whatever its state has been since.
    pub fn held_by(&self, file: &str, run: u32) -> Vec<(String, Seconds)> {
        self.tallies
            .iter()
            .filter(|((f, k, era), _)| f == file && era.run == run && !k.starts_with(ASK))
            .flat_map(|((_, k, _), t)| t.held.iter().map(move |at| (k.clone(), *at)))
            .collect()
    }

    /// What the editor core sends with a job.
    pub fn entries(&self) -> impl Iterator<Item = LogEntry> {
        self.tallies.iter().map(|((file, key, era), t)| {
            let held = t.held.iter().map(|at| Value::string(at.text())).collect();
            entry(
                log_kind::WRITES,
                file,
                [
                    ("opens", Value::Number(f64::from(self.opens))),
                    ("run", Value::Number(f64::from(era.run))),
                    ("restarts", Value::Number(f64::from(era.restarts))),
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
            let tally = self.tally(&e.name, read.era, &read.key);
            tally.written = written;
            tally.held = held.collect();
            last = last.max(read.era.run);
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
                        self.tally(&e.name, read.era, &read.key).held.push(at);
                    }
                }
                false
            }
            log_kind::NEVER_LEFT => {
                if let Some(read) = Read::of(e) {
                    self.start(read.opens);
                    if read.opens == self.opens {
                        self.take_back(&e.name, read.era, &read.key);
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
    era: Era,
    key: String,
    value: Value,
}

impl Read {
    fn of(e: &LogEntry) -> Option<Read> {
        let value = parse(&e.value).ok()?;
        let number = |name: &str| value.get(name).and_then(Value::as_f64).map(|n| n as u32);
        Some(Read {
            opens: number("opens")?,
            era: Era {
                run: number("run")?,
                restarts: number("restarts")?,
            },
            key: value.get("key")?.as_str()?.to_owned(),
            value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_call_of_a_tool_is_tallied_and_a_read_of_an_endpoint_is_not() {
        let request = |to: &str, rest: &str| parse(&format!(r#"{{"to": {to}{rest}}}"#)).expect("JSON");
        for effect in ["reads", "writes"] {
            let tool = format!(r#"{{"server": "s", "name": "n", "effect": "{effect}"}}"#);
            let r = request(&tool, "");
            assert_eq!(tallied(&r), Some(key(&r)), "{effect}");
        }
        let api = r#"{"origin": "https://a.example"}"#;
        assert!(tallied(&request(api, r#", "method": "get""#)).is_none());
        assert!(tallied(&request(api, r#", "method": "post""#)).is_some());
        assert!(tallied(&request(r#"{"tier": "fast"}"#, "")).is_some_and(|k| k.starts_with(ASK)));
    }
}
