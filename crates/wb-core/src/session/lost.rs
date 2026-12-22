//! What the editor core holds for a run worker that is thrown away (bench/HOST.md `[host.outcome]`): the run's log, what
//! it handed to a performer and each file's destinations, all of it outside the worker. However the worker went (a trap,
//! `onerror`, the watchdog), the next text recovers the run from them. Where that cannot be done, because the recovery
//! was lost too, the page gave up on it or the editor core was itself restarted, a Program that fetches waits for the
//! person before it runs again.

use super::Session;
use crate::page::HELD_HOST;
use crate::session_run::handed::{self, Handed};
use crate::session_run::log::{allowed_entry, allowed_of, start_of};
use crate::session_run::log_kind;
use crate::session_run::writes;
use std::collections::BTreeMap;
use wb_abi::schema::job_kind;
use wb_abi::{Frame, Patch};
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
    /// new to this core. With a Program open the answer is a frame, for the page to apply: it takes away what the
    /// worker drew over the page.
    pub fn run_replaced(&mut self) -> Option<Frame> {
        self.forget_worker();
        self.texts.entry()?;
        Some(self.frame(0.0, None))
    }

    fn forget_worker(&mut self) {
        // a dialog the worker drew would stand over the page with nobody to hear it
        self.nodes.patches.push(Patch::Clear { id: HELD_HOST });
        self.replaced += 1;
        self.fresh_worker();
        self.unran = match self.loss {
            Loss::Recover { sent } => sent,
            _ => None,
        };
        self.loss = match self.loss {
            Loss::Recover { sent: Some(_) } | Loss::Unproved | Loss::Held => Loss::Held,
            _ if self.has_run_to_recover() => Loss::Recover { sent: None },
            other => other,
        };
    }

    /// The page dropped `job` unposted, as made for a run worker since thrown away (`replaced` of them by its count):
    /// the job was never tried, so it is made again from the text in force, with what a fresh worker needs.
    pub fn run_dropped(&mut self, job: u32, replaced: u32, now: f64) -> Option<Frame> {
        // a word of a replacement that never arrived: taken now, or every job after it would be dropped too
        if replaced > self.replaced {
            self.forget_worker();
            self.replaced = replaced;
        }
        // a recovery that never ran did not fail
        if self.unran.take_if(|unran| *unran == job).is_some() && self.loss == Loss::Held {
            self.loss = Loss::Recover { sent: None };
        }
        self.running?;
        self.settle();
        Some(self.frame(now, None))
    }

    /// The page stopped recovering lost runs (its loss cap): no log is replayed again.
    pub fn run_gave_up(&mut self) {
        self.unran = None;
        self.loss = Loss::Held;
    }

    /// The worker in force may have heard nothing: its tags start over, and the tally goes with every job until it
    /// answers one.
    fn fresh_worker(&mut self) {
        self.last_tag = 0;
        self.tally_job = None;
        self.tally_taken = false;
    }

    /// A report for `job`: a worker that took a job carrying the tally has it.
    pub(super) fn tally_heard(&mut self, job: u32) {
        self.tally_taken |= self.tally_job.is_some_and(|first| job >= first);
    }

    /// A recovery job went out.
    pub(super) fn recovery_sent(&mut self, job: u32) {
        self.fresh_worker();
        self.tally_job = Some(job);
        self.loss = Loss::Recover { sent: Some(job) };
    }

    /// Job `job` was answered, or failed: if it carried the log, the texts after it are plain.
    pub(super) fn recovery_answered(&mut self, job: u32) {
        if self.loss == (Loss::Recover { sent: Some(job) }) {
            self.loss = Loss::Unproved;
        }
    }

    /// What a text job carries besides its text: the kept log when its run is to be recovered, and else each file's
    /// destinations, which a worker with no run holds the file to.
    pub(super) fn send_loss(&mut self, job: &mut RunJob) {
        match self.loss {
            Loss::Recover { .. } => {
                job.kind = job_kind::RECOVER_THEN_TEXT;
                job.log = self.kept_log();
                job.tally = true;
                self.tally_job.get_or_insert(self.job + 1);
                // the number `settle` is about to give the job
                self.loss = Loss::Recover {
                    sent: Some(self.job + 1),
                };
                return;
            }
            Loss::Held => job.kind = job_kind::TEXT_AFTER_LOSS,
            Loss::None | Loss::Unproved => {}
        }
        // the destinations go with every job, the tally only until the worker is known to have it
        job.log.entries = self.allowed_entries().collect();
        if !self.tally_taken {
            job.log.entries.extend(self.writes.entries());
            job.log.entries.extend(self.counts.entries());
            job.tally = true;
            self.tally_job.get_or_insert(self.job + 1);
        }
    }

    fn allowed_entries(&self) -> impl Iterator<Item = LogEntry> {
        self.allowed.iter().map(|(name, list)| allowed_entry(name, list))
    }

    /// What a recovery carries beside the log: each file's destinations, the writes handed over and what is counted
    /// against the limits.
    fn side_entries(&self) -> Vec<LogEntry> {
        let tallies = self.writes.entries().chain(self.counts.entries());
        self.allowed_entries().chain(tallies).collect()
    }

    /// The `RunJob::opens` of the jobs made now.
    pub(crate) fn opens(&self) -> u32 {
        self.opens
    }

    /// A person starts a run (opens a file, chooses a Program): what was handed over before is no longer held back.
    pub(super) fn person_starts(&mut self) {
        self.opens += 1;
        self.writes.start(self.opens);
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

    /// What a recovery job carries: the log, what was handed to a performer, then the files' destinations.
    pub(super) fn kept_log(&self) -> LogTail {
        let (mut entries, handed) = self.kept_of_entry();
        entries.extend(handed);
        entries.extend(self.side_entries());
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
        self.writes.take_notes(&mut tail.entries);
        self.counts.take_notes(&mut tail.entries);
        if let Some(key) = new.request.as_ref().and_then(writes::tallied) {
            let era = writes::Era {
                run: new.run,
                restarts: new.restarts,
            };
            self.writes.written(&new.file, new.opens, era, &key, new.t);
        }
        // a branch the run left travels ahead of what it hands over; a cut past 0 keeps a start entry out of it
        handed::apply_tail(&mut self.handed, 1, &mut tail.entries);
        let kept = !new.workbench;
        self.handed
            .extend(tail.entries.into_iter().filter(|e| kept && e.kind == log_kind::HANDED));
        true
    }

    /// A tail of the run worker's log (`LOG`, forwarded by the page): the kept log is cut to `cut_to`, then the entries
    /// follow. A cut past the log's end is refused, with nothing moved. A tail is a run heard from.
    pub fn log_tail(&mut self, mut tail: LogTail) {
        let cut = tail.cut_to as usize;
        if cut > self.run_log.len() {
            return;
        }
        self.writes.take_notes(&mut tail.entries);
        self.counts.take_notes(&mut tail.entries);
        let mut listed = false;
        tail.entries.retain(|e| {
            let list = allowed_of(e);
            let kept = list.is_none();
            if let Some(list) = list {
                self.allowed.insert(e.name.clone(), list);
                listed = true;
            }
            kept
        });
        // only a workbench's run sends its list by itself, and it sends no log: the list says it is up
        if listed {
            self.loss = Loss::None;
        }
        // a tail of those alone says nothing of the log
        if tail.cut_to == 0 && tail.entries.is_empty() {
            return;
        }
        self.loss = Loss::None;
        handed::apply_tail(&mut self.handed, tail.cut_to, &mut tail.entries);
        if let Some((name, start)) = tail.entries.iter().find_map(|e| Some((e.name.clone(), start_of(e)?))) {
            self.allowed.insert(name, start.destinations);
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
