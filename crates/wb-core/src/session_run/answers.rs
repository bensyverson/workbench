//! The answers the run makes itself, with no performer and no person behind them (bench/HOST.md `[host.outcome]`): on a
//! demand clock each one steps the run, so a Program that asks again with each would never settle. They go a bounded run
//! at a time; past it the rest wait, in order, for something from outside.

use super::SessionRun;
use wb_abi::RunDiag;
use wb_abi::schema::severity;

/// The most answers of the run's own given with nothing from outside between them.
pub const MOST_OWN_ANSWERS: usize = 64;

/// The Diagnostics code of the note that answers have waited.
pub const ANSWERS_WAIT: &str = "WB011";

fn words() -> String {
    format!(
        "more than {MOST_OWN_ANSWERS} answers the run made itself (refusals and failures no place gave) came in a row, \
         so the rest wait: they are given after the next input, edit or answer from outside"
    )
}

const TIP: &str = "do not ask again from every `.refused` or `.failed`: wait for an input or a tick of the clock";

/// The run of the run's own answers in progress.
#[derive(Debug, Default)]
pub(super) struct InARow {
    given: usize,
    /// The log's length after the last answer: another says that something else was logged since.
    mark: Option<usize>,
    /// Answers have waited in this run.
    pub waited: bool,
    /// The headless host has yet to say so.
    unsaid: bool,
}

impl InARow {
    /// Whether the next answer, `own` when the run made it, waits. `mark` is the log's length where giving an answer
    /// steps the run, `None` where a clock paces it: there nothing is held.
    pub fn holds(&self, own: bool, mark: Option<usize>) -> bool {
        own && mark.is_some() && mark == self.mark && self.given >= MOST_OWN_ANSWERS
    }

    /// Before answers are given: an input logged since the last one starts a new run of them.
    pub fn resume(&mut self, mark: Option<usize>) {
        if mark != self.mark {
            self.given = 0;
        }
    }

    pub fn gave(&mut self, own: bool, mark: Option<usize>) {
        self.mark = mark;
        self.given += usize::from(own);
    }

    /// Something from outside: an edit, an answer of a performer or the store's.
    pub fn heard(&mut self) {
        self.given = 0;
    }

    pub fn wait(&mut self) {
        if !std::mem::replace(&mut self.waited, true) {
            self.unsaid = true;
        }
    }
}

impl SessionRun {
    /// The log's length, where giving an answer steps the run (`InARow::holds`).
    pub(super) fn answer_mark(&self) -> Option<usize> {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.answers_step().then(|| l.log_len()),
            (None, Some(b)) => b.answers_step().then(|| b.log_len()),
            (None, None) => None,
        }
    }

    /// The row of the run slot, once answers have waited.
    pub(super) fn waiting_row(&self) -> Option<RunDiag> {
        self.effects.in_a_row.waited.then(|| RunDiag {
            // a range in no text
            start: u32::MAX,
            end: u32::MAX,
            severity: severity::WARNING,
            code: ANSWERS_WAIT.into(),
            message: words(),
            tip: TIP.into(),
        })
    }

    /// The note for a headless command, the first time answers waited.
    pub(crate) fn take_waiting_note(&mut self) -> Option<String> {
        std::mem::take(&mut self.effects.in_a_row.unsaid).then(words)
    }
}
