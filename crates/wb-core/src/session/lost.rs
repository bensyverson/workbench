//! What the editor core holds for a run worker that is thrown away (bench/HOST.md `[host.outcome]`): the run's log, what
//! it handed to a performer and each file's endpoints, all of it outside the worker. However the worker went (a trap,
//! `onerror`, the watchdog), the next text recovers the run from them. Where that cannot be done, because the recovery
//! was lost too, the page gave up on it or the editor core was itself restarted, a Program that fetches waits for the
//! person before it runs again.

use super::Session;
use crate::session_run::handed::{self, Handed};
use crate::session_run::log::{allowed_entry, start_of};
use crate::session_run::log_kind;
use std::collections::BTreeMap;
use wb_abi::schema::job_kind;
use wb_abi::{LogEntry, LogTail, RunJob};

/// What a run worker thrown away left to make good, until a log tail says a run is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Loss {
    #[default]
    None,
    /// The kept log goes with the next text; `sent` is the last job that carried it, so that a loss from here on
    /// is the recovery's own.
    Recover { sent: Option<u32> },
    /// The recovery was answered and no tail has said its replay ended: texts are plain, and a loss is still its own.
    Unproved,
    /// The log is not replayed: a new run of a Program that fetches waits for the person (`job_kind::TEXT_AFTER_LOSS`).
    Held,
}

impl Session {
    /// The page's run worker was thrown away, for whatever reason. A worker's tags start over, so the next one's are
    /// new to this core.
    pub fn run_replaced(&mut self) {
        self.last_tag = 0;
        self.loss = match self.loss {
            Loss::Recover { sent: Some(_) } | Loss::Unproved | Loss::Held => Loss::Held,
            _ if self.has_run_to_recover() => Loss::Recover { sent: None },
            other => other,
        };
    }

    /// The page stopped recovering lost runs (its loss cap): no log is replayed again.
    pub fn run_gave_up(&mut self) {
        self.loss = Loss::Held;
    }

    /// A recovery job went out.
    pub(super) fn recovery_sent(&mut self, job: u32) {
        self.last_tag = 0;
        self.loss = Loss::Recover { sent: Some(job) };
    }

    /// Job `job` was answered, or failed: if it carried the log, the texts after it are plain.
    pub(super) fn recovery_answered(&mut self, job: u32) {
        if self.loss == (Loss::Recover { sent: Some(job) }) {
            self.loss = Loss::Unproved;
        }
    }

    /// What a text job carries besides its text: the kept log when its run is to be recovered, and else each file's
    /// endpoints, which a worker with no run holds the file to.
    pub(super) fn send_loss(&mut self, job: &mut RunJob) {
        match self.loss {
            Loss::Recover { .. } => {
                job.kind = job_kind::RECOVER_THEN_TEXT;
                job.log = self.kept_log();
                // the number `settle` is about to give the job
                self.loss = Loss::Recover {
                    sent: Some(self.job + 1),
                };
                return;
            }
            Loss::Held => job.kind = job_kind::TEXT_AFTER_LOSS,
            Loss::None | Loss::Unproved => {}
        }
        job.log.entries = self.allowed_entries().collect();
    }

    fn allowed_entries(&self) -> impl Iterator<Item = LogEntry> {
        self.allowed.iter().map(|(name, list)| allowed_entry(name, list))
    }

    /// What the editor core holds of the open Program's run: its log and what it handed over. Another file's are
    /// left out, as that run ended when this file was opened. A run newer than the log, whose tail never arrived,
    /// stands on what it handed over alone.
    fn kept_of_entry(&self) -> (Vec<LogEntry>, Vec<LogEntry>) {
        let Some(file) = self.texts.entry().map(|e| e.path.clone()) else {
            return (Vec::new(), Vec::new());
        };
        let handed: Vec<(LogEntry, u32)> = self
            .handed
            .iter()
            .filter_map(|e| {
                let h = Handed::read(e)?;
                (h.file == file).then(|| (e.clone(), h.run))
            })
            .collect();
        let newest = handed.last().map(|(_, run)| *run);
        let current = self
            .run_log
            .first()
            .and_then(start_of)
            .is_none_or(|s| s.name == file && newest.is_none_or(|n| n == s.run));
        let log = if current { self.run_log.clone() } else { Vec::new() };
        (log, handed.into_iter().map(|(e, _)| e).collect())
    }

    fn has_run_to_recover(&self) -> bool {
        let (log, handed) = self.kept_of_entry();
        !log.is_empty() || !handed.is_empty()
    }

    /// What a recovery job carries: the log, what was handed to a performer, then the files' endpoints.
    pub(super) fn kept_log(&self) -> LogTail {
        let (mut entries, handed) = self.kept_of_entry();
        entries.extend(handed);
        entries.extend(self.allowed_entries());
        LogTail { cut_to: 0, entries }
    }

    /// What the run worker handed over for performing: remembered here, outside the worker, before it is performed.
    /// True when the performer may perform it now, which it may once: a message that comes again is refused.
    pub fn handed(&mut self, bytes: &[u8]) -> bool {
        let Ok(mut tail) = LogTail::decode(bytes) else {
            return false;
        };
        let Some(new) = tail.entries.iter().find_map(Handed::read) else {
            return false;
        };
        if new.tag <= self.last_tag {
            return false;
        }
        self.last_tag = new.tag;
        // a branch the run left travels ahead of what it hands over; a cut past 0 keeps a start entry out of it
        handed::apply_tail(&mut self.handed, 1, &mut tail.entries);
        self.handed
            .extend(tail.entries.into_iter().filter(|e| e.kind == log_kind::HANDED));
        true
    }

    /// A tail of the run worker's log (`LOG`, forwarded by the page): the kept log is cut to `cut_to`, then the entries
    /// follow. A cut past the log's end is refused, with nothing moved. A tail is a run heard from.
    pub fn log_tail(&mut self, mut tail: LogTail) {
        let cut = tail.cut_to as usize;
        if cut > self.run_log.len() {
            return;
        }
        self.loss = Loss::None;
        handed::apply_tail(&mut self.handed, tail.cut_to, &mut tail.entries);
        if let Some((name, start)) = tail.entries.iter().find_map(|e| Some((e.name.clone(), start_of(e)?))) {
            self.allowed.insert(name, start.endpoints);
        }
        let was = self.run_log.split_off(cut);
        if !self.handed.is_empty() {
            handed::drop_answered(&mut self.handed, unseen(&tail.entries, &was).into_iter());
        }
        self.run_log.extend(tail.entries);
    }
}

/// The entries of `new` that `was`, what they replace, did not hold: a log sent again whole answers nothing twice.
fn unseen<'e>(new: &'e [LogEntry], was: &[LogEntry]) -> Vec<&'e LogEntry> {
    let mut held: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for e in was {
        *held.entry((&e.name, &e.value)).or_default() += 1;
    }
    new.iter()
        .filter(|e| match held.get_mut(&(e.name.as_str(), e.value.as_str())) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .collect()
}
