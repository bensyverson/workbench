//! The requests a file's runs made of each destination, by the minute of the run's wall clock, which a destination's
//! limit is held against (bench/HOST.md `[host.limit]`). The run worker decides; the editor core keeps the same count
//! outside it, applying what a log tail notes, and sends it with every job for a worker that has none. Unlike the tally
//! of writes (`writes.rs`), nothing but closing the page forgets it.

use super::SessionRun;
use super::log::log_kind;
use std::collections::BTreeMap;
use wb_abi::LogEntry;
use wb_base::{Value, canonical, parse, sha256_hex};
use wb_host::{DEFAULT_NOW_EPOCH_MS, Limit, Place, without_limit};
use wb_run::{Asked, Outcome, Refusal, Seconds};

const MINUTE_MS: i64 = 60_000;

/// A window in whole minutes before the present one. A request is counted until this many whole minutes follow its
/// own, so no span of an hour or a day ever holds more than the limit.
const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;

/// How many hex digits of a destination's digest are kept: 128 bits.
const DIGEST_DIGITS: usize = 32;

/// How many requests each minute saw; minutes since 1970.
type Minutes = BTreeMap<i64, u32>;

/// What a destination is counted as: itself without its limit.
fn key(to: &Value) -> String {
    let mut digest = sha256_hex(canonical(&without_limit(to)).as_bytes());
    digest.truncate(DIGEST_DIGITS);
    digest
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Counts {
    /// By file and destination; no minute older than a day before the latest.
    destinations: BTreeMap<(String, String), Minutes>,
}

/// Moves what is counted after `now` to `now` (the clock was set back), and drops what no window holds. True when
/// something was moved.
fn settle(minutes: &mut Minutes, now: i64) -> bool {
    let later = minutes.split_off(&(now + 1));
    let moved = !later.is_empty();
    if moved {
        *minutes.entry(now).or_default() += later.values().sum::<u32>();
    }
    *minutes = minutes.split_off(&(now - DAY));
    moved
}

fn made(minutes: &Minutes, now: i64, window: i64) -> i64 {
    minutes.range(now - window..).map(|(_, n)| i64::from(*n)).sum()
}

impl Counts {
    fn add(&mut self, file: &str, key: &str, minute: i64, n: u32) {
        let minutes = self.destinations.entry((file.to_owned(), key.to_owned())).or_default();
        settle(minutes, minute);
        if n > 0 {
            *minutes.entry(minute).or_default() += n;
        }
    }

    /// Checks and counts one request in one act: false when it is past `limit`, and then it is not counted. The
    /// entry is the note of what changed, for a log tail.
    fn take(&mut self, file: &str, key: &str, limit: Limit, now: i64) -> (bool, Option<LogEntry>) {
        let minutes = self.destinations.entry((file.to_owned(), key.to_owned())).or_default();
        let moved = settle(minutes, now);
        let room = [(limit.per_hour, HOUR), (limit.per_day, DAY)]
            .into_iter()
            .all(|(most, window)| most.is_none_or(|most| made(minutes, now, window) < most));
        if room {
            *minutes.entry(now).or_default() += 1;
        }
        let note = (room || moved).then(|| {
            let fields = [("minute", number(now)), ("n", number(i64::from(room)))];
            entry(log_kind::COUNTED, file, key, fields)
        });
        (room, note)
    }

    /// What the editor core sends with a job.
    pub fn entries(&self) -> impl Iterator<Item = LogEntry> {
        self.destinations.iter().map(|((file, key), minutes)| {
            let minutes = minutes
                .iter()
                .map(|(at, n)| Value::Array(vec![number(*at), number(i64::from(*n))]));
            let fields = [("minutes", Value::Array(minutes.collect()))];
            entry(log_kind::COUNTS, file, key, fields)
        })
    }

    /// Takes a job's `COUNTS` entries.
    pub fn seed(&mut self, entries: &[LogEntry]) {
        for e in entries.iter().filter(|e| e.kind == log_kind::COUNTS) {
            let Some((value, key)) = read(e) else {
                continue;
            };
            let pairs = value.get("minutes").and_then(Value::as_array).unwrap_or_default();
            let minutes = pairs.iter().filter_map(|p| match p.as_array()? {
                [at, n] => Some((at.as_f64()? as i64, n.as_f64()? as u32)),
                _ => None,
            });
            self.destinations.insert((e.name.clone(), key), minutes.collect());
        }
    }

    /// Takes what a log tail notes of the counts out of its entries.
    pub fn take_notes(&mut self, entries: &mut Vec<LogEntry>) {
        entries.retain(|e| {
            if e.kind != log_kind::COUNTED {
                return true;
            }
            if let Some((value, key)) = read(e) {
                let at = |name: &str| value.get(name).and_then(Value::as_f64);
                if let (Some(minute), Some(n)) = (at("minute"), at("n")) {
                    self.add(&e.name, &key, minute as i64, n as u32);
                }
            }
            false
        });
    }
}

fn number(n: i64) -> Value {
    Value::Number(n as f64)
}

fn entry<const N: usize>(kind: u32, file: &str, key: &str, fields: [(&str, Value); N]) -> LogEntry {
    let fields = [("key", Value::string(key))].into_iter().chain(fields);
    LogEntry {
        stamp: 0,
        kind,
        name: file.to_owned(),
        value: canonical(&Value::object(fields)),
    }
}

fn read(e: &LogEntry) -> Option<(Value, String)> {
    let value = parse(&e.value).ok()?;
    let key = value.get("key")?.as_str()?.to_owned();
    Some((value, key))
}

impl SessionRun {
    /// Counts `asked` against its destination's limit, and gives it back where it is within it; past it, it is refused.
    pub(super) fn within_limit(&mut self, asked: Asked, t: Seconds) -> Option<Asked> {
        let Some(to) = asked.request.get("to") else {
            return Some(asked);
        };
        let (key, limit) = (key(to), Limit::of(to));
        let now = self.minute(t);
        let (room, note) = self.effects.counts.take(&self.name, &key, limit, now);
        self.effects.notes.extend(note);
        if room {
            return Some(asked);
        }
        if self.host.place() == Place::Headless {
            self.effects.limit_refused.push(asked.request.clone());
        }
        self.effects.answer(asked, Outcome::Refused(Refusal::Limited));
        None
    }

    /// The minute the wall clock reads at `t`. The clock a place denies the Program still counts, and a session told of
    /// none counts by the fixed date plus `t`.
    fn minute(&self, t: Seconds) -> i64 {
        let fixed = || DEFAULT_NOW_EPOCH_MS + t.floor_div(Seconds::MILLI);
        let epoch_ms = self.wall.reading(t).map_or_else(fixed, |r| r.epoch_ms);
        epoch_ms.div_euclid(MINUTE_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_abi::{LogTail, RunJob};

    /// A worker is seeded before its job is filtered, so nothing outside can see this; the filtered job is also the one
    /// a hold keeps, and it must say all that its worker was told.
    #[test]
    fn a_job_filtered_for_a_fresh_start_keeps_the_counts() {
        let counted = entry(log_kind::COUNTS, "app.bench", "k", []);
        let note = entry(log_kind::COUNTED, "app.bench", "k", []);
        let job = RunJob {
            log: LogTail {
                cut_to: 0,
                entries: vec![counted, note],
            },
            ..RunJob::default()
        };
        let kept = crate::session_run::without_log(&job, 0).log.entries;
        assert_eq!(kept.iter().map(|e| e.kind).collect::<Vec<_>>(), [log_kind::COUNTS]);
    }
}
