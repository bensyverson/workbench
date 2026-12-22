//! The run worker's session (leaf uE2G9V): one run, its live views and their Controls, kept across settles. A settled
//! text arrives as a job tagged with the editor core's history step. It is checked; a text that does not build keeps the
//! run. Then it is taken in place (`Live::retext`, the run's `rebuild_now`) or, when the run refuses it there, judged
//! whole as a new run: accepted with a note that the timeline restarted, or refused with nothing moved. New package code
//! always starts a new run (the retired JS core module's "One history"). A text that holds a workbench opens its composed run
//! ([`LiveBench`], leaf 4jWnye) in place of the single Program's: its in-place rebuild is `WorkbenchRun::rebuild_now`,
//! and its report carries the workbench's page tree. The packages are the job's files (`crate::sources`).

mod action_run;
pub(crate) mod answers;
mod approval;
pub mod book;
pub(crate) mod counts;
mod debug;
mod effects;
mod files;
mod frames;
mod halts;
pub(crate) mod handed;
mod host_gate;
mod keys;
pub(crate) mod log;
mod package;
mod store;
mod tools;
mod wall;
pub(crate) mod writes;

pub use answers::{ANSWERS_WAIT, MOST_OWN_ANSWERS};
pub use effects::EffectEvent;
pub(crate) use effects::fetched;
pub use frames::MOST_BLOCKS_A_PULL;
pub use log::log_kind;
pub(crate) use tools::Judged;
pub use tools::LiveReads;
pub use wall::WallSource;

use crate::chrome::run_pane::{Ask, PaneAct, PaneState, RunPane};
use crate::chrome::status_run::{RunStatus, StatusRun};
use crate::live::{Commit, Live, OPEN_FAILED, Reply, Timeline};
use crate::live_bench::{LiveBench, UNSETTLED_LOOP, Unsettled, is_workbench_file};
use crate::run::run_job;
use crate::sources::sources_of;
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use wb_abi::schema::{job_kind, refusal, severity};
use wb_abi::{Event, LogEntry, LogTail, MeasureDecodeError, Patch, Request, RunDiag, RunFile, RunJob, RunReport, Seen};
use wb_base::Severity;
use wb_run::{CompilerRef, Seconds};

/// How many log entries one slice of a recovery's replay takes (design61: at most 64 instants a slice). Counted, not
/// timed: the core has no clock, and a counted slice keeps tests exact.
pub const SLICE: usize = 64;

/// How much of T one slice of a seek's replay replays, in seconds.
pub const SEEK_SPAN: f64 = 0.25;

/// The run worker's code for a settled text that started a new run: the timeline restarted.
pub const RESTARTED: &str = "WB003";

/// The run worker's code for a recovered run that plays the text its log ends on, not the text the editor holds.
pub const EARLIER_TEXT: &str = "WB005";

/// Every code the session gives, for the registry.
pub const CODES: &[wb_base::Code] = &[wb_base::Code {
    code: RESTARTED,
    severity: Severity::Warning,
    title: "The settled text could not be taken in place (or brought new package code), so a new run started: the timeline restarted",
}];

/// What a job did to the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// There was no run, and the text opened one.
    Opened,
    /// The run took the text as an edit: its state, timeline and Controls carry across.
    InPlace,
    /// A new run replaced the one there was (the report notes it, `RESTARTED`).
    Restarted,
    /// The text does not build: the run and the text it had are kept.
    Kept,
    /// The text needed a new run and the new run could not start: nothing moved (the report says why, `OPEN_FAILED`).
    Refused,
    /// The text builds but holds no live Program: there is no run (a function still runs).
    NoRun,
    /// A recovery job opened a run on the log's first text; the rest of its log replays in slices (`continue_work`).
    Recovered,
    /// The job was made before a move of the timeline the editor core had not heard of: nothing of it is in force, and the
    /// report says so (`refusal::STALE_TIMELINE`).
    Stale,
    /// The job arrived while a recovery was replaying: its report is answered after one slice, and the run takes the text
    /// when the replay ends.
    Deferred,
}

/// A job's answer: the report for the editor core, and what the session did.
#[derive(Debug)]
pub struct Answer {
    pub report: RunReport,
    pub taken: Taken,
}

/// The run worker's one session.
#[derive(Default)]
pub struct SessionRun {
    /// The C engine the hooks play on (`wb run --engine c`).
    c: Option<&'static dyn bench_lir::session::Backend>,
    live: Option<Live>,
    /// A workbench file's composed run, in place of `live` (never both).
    bench: Option<LiveBench>,
    /// The package files the run was made with: other files take a new run.
    files: Vec<RunFile>,
    /// The history step the run is at.
    step: u32,
    /// A new run whose views the page has not drawn yet.
    fresh: bool,
    /// What an edit taken in place drew, which the page has not had yet: it goes before the next patches the page gets.
    pending: Vec<Patch>,
    /// The page's clock at the last display frame, in ms.
    last_wall: Option<f64>,
    /// The run's file name.
    name: String,
    /// Per file name, the destinations of the first run opened from it: a later run of it, after an edit or a recovery,
    /// may call no others (`[host.destination]`).
    opened_to: BTreeMap<String, Vec<wb_base::Value>>,
    /// The number of the run in force, as its log's start entry and what it hands over name it.
    run_id: u32,
    /// The number of the job being taken: a new run's `run_id`, when no run had it.
    opening: u32,
    /// The highest run number this worker knows of.
    last_run: u32,
    /// The `RunJob::opens` of the job being taken, and of the job that started the run in force.
    opening_opens: u32,
    run_opens: u32,
    /// The worker has the editor core's tally of the writes, from the first job that carried it, or a person has let it
    /// run without one.
    tallied: bool,
    /// The job a person approved on the card after a loss: the run it starts is theirs, and forgets the file's writes.
    after_loss: Option<u32>,
    /// A workbench's endpoint list has yet to be sent to the editor core, which hears a single Program's in its log.
    tell_allowed: bool,
    /// A performer outside this worker performs `Fetch`es (`with_performer`).
    performer: bool,
    /// A performer outside this worker performs `Ask`s (`with_model_performer`).
    asker: bool,
    /// The servers a headless host calls for real (`with_live_reads`).
    live_reads: LiveReads,
    /// Something outside this worker carries tool calls and listings (`with_tool_performer`).
    tool_performer: bool,
    /// A recovered run has yet to offer the store what it holds (`store.rs`).
    offer_all: bool,
    /// A recovery opened no run: the next new run of this worker waits for the person as a lost one does.
    unrecovered: bool,
    /// A recovery's replay is to end with a log tail, though it logged nothing: the editor core hears the run is there.
    say_recovered: bool,
    /// A recovery with no log, whose `Started` waits for the store to be read.
    start_owed: bool,
    /// How many of the run's logged inputs the editor core holds; `None` for a new run whose first entry is not sent.
    log_sent: Option<usize>,
    /// The fewest inputs the run's log has held since the last tail: a `seek` back takes inputs out of it, and a length
    /// that comes back to what was sent proves nothing, so the editor core's copy is only a prefix up to here.
    log_floor: Option<usize>,
    /// The text in force at the end of what was sent: the next rebuild entry is an edit against it.
    log_text: String,
    /// What a recovery has still to replay, and the text in force at its front.
    replay: VecDeque<LogEntry>,
    replay_text: String,
    /// The job that arrived during a recovery's replay: the run takes it when the replay ends.
    waiting: Option<(RunJob, RunReport)>,
    /// The report of the job that waited, made when the replay ended: the page's frame carries it (`take_report`).
    report_out: Option<RunReport>,
    /// A recovery's report said the run is on an earlier text than the editor's: it claims no step.
    earlier: bool,
    /// The run's log length when the recovery opened it, and how many entries of the kept log were replayed since.
    replay_base: usize,
    replayed: usize,
    /// The key table and lock the page was last told of (`take_routing`); the table's bytes are empty until the first.
    keys_told: Vec<u8>,
    locked_told: bool,
    /// The history step of the last job taken, whether or not it built: the next job is made on it (`base_step`).
    editor_step: u32,
    /// How many moves of the timeline the editor core was told of (`STEP`): a job made before one is stale.
    moves: u32,
    /// The text edits on the timeline, in stamp order: the step each put in force at its stamp.
    steps: Vec<(Seconds, u32)>,
    /// The step in force before the first of them: the step the run opened on.
    open_step: u32,
    /// After a recovery the steps of the replayed log are not known: no moment up to here names another step.
    lost_until: Option<Seconds>,
    /// The `STEP` the editor core has not heard: the step in force and the move count.
    announce: Option<(u32, u32)>,
    /// The Timeline pane: the transport and the scrubber.
    pane: RunPane,
    /// The Debugger pane: the calls, the trace of the one picked and the step in force.
    debug: debug::DebugPane,
    /// The run's half of the status line.
    status: StatusRun,
    /// The package half of the Run pane: Presets, Tests and what they send the editor core.
    packages: package::Packages,
    /// The compiled-code engine a run plays its hooks on, a single Program's or a workbench's parts (`with_compiler`);
    /// `None`: the tree walker.
    hooks: Option<CompilerRef<'static>>,
    /// What the page was last told of the run's want of frames and its audio format (`requests`).
    told: frames::Told,
    /// The stops the editor core was last sent (`halts.rs`).
    halts_told: Vec<RunDiag>,
    /// A new run has not had its stops sent: the editor core may have cleared the last one's, however alike.
    halts_unsent: bool,
    /// The loop the editor core was last told of as unsettled: its Diagnostics row is sent when it appears,
    /// changes or goes.
    unsettled_told: Option<Unsettled>,
    /// The editor core was told that answers have waited (`answers.rs`).
    waiting_told: bool,
    /// What a played control still has to send, each with the display seconds until its time (`book.rs`).
    book_pending: Vec<(f64, Event)>,
    /// The files of a pick or drop the page is handing over (`files.rs`).
    staged: Vec<crate::files::GivenFile>,
    /// Where the session runs and what a new run is held or refused for (`host_gate.rs`).
    host: host_gate::HostGate,
    /// Where the wall clock a run reads comes from (`wall.rs`).
    wall: WallSource,
    /// How far the run has fallen behind that clock by being slow (`wall.rs`).
    behind: wall::Behind,
    /// The `persist` values the place keeps (`store.rs`).
    keeper: store::Keeper,
    /// What the Program asked of the host and has not heard of (`effects.rs`).
    effects: effects::Effects,
}

/// Takes `text` in place, and answers its patches with the log length and T it was taken at.
fn retext_noting(live: &mut Live, text: &str) -> Result<(Vec<Patch>, usize, Seconds), String> {
    let (at, was) = (live.log_len(), live.t_exact());
    live.retext(text).map(|p| (p, at, was))
}

fn note(code: &str, message: String) -> RunDiag {
    RunDiag {
        start: 0,
        end: 0,
        severity: severity::WARNING,
        code: code.into(),
        message,
        tip: String::new(),
    }
}

impl SessionRun {
    pub fn new() -> SessionRun {
        SessionRun::default()
    }

    /// Each build of the run in force that is not on the engine asked for, as a line saying which and why.
    pub(crate) fn engine_notes(&self) -> Vec<String> {
        let note = |part: Option<&str>, e: &wb_run::EngineUse| {
            e.reason.as_ref().map(|why| {
                let part = part.map_or(String::new(), |p| format!("part `{p}` "));
                format!(
                    "note: {part}asked for {}, ran on {}: {why}",
                    e.requested.as_str(),
                    e.used.as_str()
                )
            })
        };
        let one = self.live.iter().filter_map(|live| note(None, live.engine()));
        let parts = self.bench.iter().flat_map(|bench| {
            let names = bench.part_names().iter();
            names.filter_map(|n| bench.engine(n).and_then(|e| note(Some(n), e)))
        });
        one.chain(parts).collect()
    }

    /// The destinations of the build the run in force opened with.
    pub(crate) fn destinations(&self) -> Vec<wb_base::Value> {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.destinations(),
            (None, Some(b)) => b.destinations(),
            (None, None) => Vec::new(),
        }
    }

    /// `Live::uses_note` of the run in force; `None` for a workbench's, which `wb check` lists.
    pub fn uses_note(&self) -> Option<String> {
        self.live.as_ref().and_then(Live::uses_note)
    }

    /// A session whose runs play their hooks on `c`, the host's C engine (`wb run --engine c`).
    pub fn with_c_engine(mut self, c: Option<&'static dyn bench_lir::session::Backend>) -> SessionRun {
        self.c = c;
        self
    }

    /// A session whose runs play their hooks on `compiler` (the run worker's compiled-code engine), a single
    /// Program's and a workbench's parts alike; a build it cannot run falls back along the chain with the same record.
    pub fn with_compiler(mut self, compiler: &'static RefCell<Compiler>) -> SessionRun {
        self.hooks = Some(CompilerRef(compiler));
        self
    }

    /// A session in `place` with `denied` taken away from it (`--deny`, the page's `?deny=`): a new run is compared with
    /// them up front (`host_gate.rs`).
    pub fn with_host(mut self, place: wb_host::Place, denied: Vec<wb_host::Capability>) -> SessionRun {
        self.host.set(place, denied);
        self
    }

    /// A run is held for *Run anyway* (`host_gate.rs`): the Timeline pane draws its card though no run exists.
    pub(crate) fn host_held(&self) -> bool {
        self.host.notes().is_some()
    }

    /// Tells a session already made where it runs (the page's host reports its place once it has looked).
    pub fn set_host(&mut self, place: wb_host::Place, denied: Vec<wb_host::Capability>) {
        self.host.set(place, denied);
    }

    /// `set_host` from the words the page's host gives (`page` or `artifact`, and the `?deny=` list): a word that names no
    /// place or capability refuses every run with a finding that says so, until good words come.
    pub fn set_host_words(&mut self, place: &str, deny: &str) {
        self.host.set_words(place, deny);
    }

    /// A session in a place where a performer outside the run worker performs an `Ask` (`Request::Perform`): the page.
    pub fn with_model_performer(mut self) -> SessionRun {
        self.asker = true;
        self
    }

    /// A session in a place where something outside the run worker carries a tool's listing (`Request::ListTools`) and
    /// its call (`Request::Perform`): the page. Which places call tools is `wb_host`'s word.
    pub fn with_tool_performer(mut self) -> SessionRun {
        self.tool_performer = true;
        self
    }

    /// A session in a place where a performer outside the run worker performs a `Fetch` (`Request::Perform`).
    pub fn with_performer(mut self) -> SessionRun {
        self.performer = true;
        self
    }

    /// Whether something outside this worker performs this session's fetches: a performer it was given, on a plain
    /// page. An artifact calls nothing, whatever it was given.
    fn performs_fetches(&self) -> bool {
        self.performer && self.host.place() == wb_host::Place::Page
    }

    /// Takes a settled text (the retired JS core module's commit point): everything that can fail comes first, then the run takes the text
    /// in place or a new run replaces it, all or none. The report carries the checker's findings, the function's
    /// outcome, the render check's findings and the step the run is at.
    pub fn take(&mut self, job: &RunJob, compiler: Option<&RefCell<Compiler>>) -> Answer {
        // a worker that has the file's run lost nothing
        if job.kind == job_kind::TEXT_AFTER_LOSS
            && (self.live.is_some() || self.bench.is_some())
            && job.name == self.name
        {
            let plain = RunJob {
                kind: job_kind::TEXT,
                ..job.clone()
            };
            return self.take(&plain, compiler);
        }
        // a fresh worker in a page that was not told what was handed over cannot tell what a new run would repeat
        let untold = !job.tally && !self.tallied && self.host.place() != wb_host::Place::Headless;
        if job.kind == job_kind::TEXT && (self.unrecovered || untold) && self.live.is_none() && self.bench.is_none() {
            let held = RunJob {
                kind: job_kind::TEXT_AFTER_LOSS,
                ..job.clone()
            };
            return self.take(&held, compiler);
        }
        self.effects.approvals.end_grants();
        self.finish_seek();
        // what the run in force has to keep is asked before a new text can replace it
        self.collect_kept(true);
        self.collect_effects();
        let answer = self.take_text(job, compiler);
        // a job that is in force brings its package files: their tests are planned (a changed package starts again)
        if !matches!(
            answer.taken,
            Taken::Stale | Taken::Deferred | Taken::Kept | Taken::Refused
        ) {
            self.packages.plan(&job.files);
            let list = match (self.live.as_mut(), self.bench.as_mut()) {
                (Some(l), _) => l.actions(),
                (None, Some(b)) => b.actions(),
                (None, None) => Vec::new(),
            };
            self.packages.act.set_list(list);
            if matches!(answer.taken, Taken::InPlace | Taken::Restarted) {
                self.packages.act.mark_stale();
            }
        }
        answer
    }

    fn take_text(&mut self, job: &RunJob, compiler: Option<&RefCell<Compiler>>) -> Answer {
        // A text settled while a recovery was out reaches a worker that already has the run (the recovery got there
        // first): it is a text like any other.
        if job.kind == job_kind::RECOVER_THEN_TEXT && (self.live.is_some() || self.bench.is_some()) {
            let plain = RunJob {
                kind: job_kind::TEXT,
                log: wb_abi::LogTail::default(),
                ..job.clone()
            };
            return self.take_text(&plain, compiler);
        }
        // A write made before the timeline moved (a scrub, a seek, a Resume that played to another text) is not in force
        // and never is: the editor core lists it, and the `STEP` that follows puts its text where the run is.
        if self.live.is_some()
            && job.kind == job_kind::TEXT
            && job.name == self.name
            && (job.base_step != self.editor_step || job.moves != self.moves)
        {
            let report = RunReport {
                job: job.job,
                step: self.step,
                refusal: refusal::STALE_TIMELINE,
                ..RunReport::default()
            };
            return Answer {
                report,
                taken: Taken::Stale,
            };
        }
        self.take_checked(job, compiler)
    }

    /// `take` for a job known to be in force (not stale).
    fn take_checked(&mut self, job: &RunJob, compiler: Option<&RefCell<Compiler>>) -> Answer {
        self.prune();
        self.seed_destinations(job);
        self.effects.start_writes(job.opens);
        self.effects.in_a_row.heard();
        let report = run_job(job, compiler);
        let clean = report.diags.iter().all(|d| d.severity != severity::ERROR);
        // a person started a run after the one the log is of: that run starts, and the old one is not recovered
        let plain;
        let job = if clean && opened_since(job) {
            plain = without_log(job, job_kind::TEXT);
            &plain
        } else {
            job
        };
        // A workbench's run keeps no log to replay: it is opened as after a trap, composed, with a new number and the
        // writes handed over beside it, so that a repeat is said to have been sent.
        let composed;
        let job = if matches!(job.kind, job_kind::RECOVER | job_kind::RECOVER_THEN_TEXT) && is_workbench_file(job) {
            composed = without_log(job, job_kind::TEXT);
            &composed
        } else {
            job
        };
        let recovery = job.kind == job_kind::RECOVER || job.kind == job_kind::RECOVER_THEN_TEXT;
        // A job between a recovery's slices does one slice (a job never waits on a call longer than a slice) and, if the
        // replay is not over, waits for the rest: the latest waiting job wins, as at the runner. Its report is made now
        // and sent when the replay ends.
        if self.replaying() && !recovery {
            let drawn = self.continue_work();
            self.pending = drawn;
            if self.replaying() && clean {
                self.waiting = Some((job.clone(), report));
                self.editor_step = job.step;
                return self.deferred(job.job);
            }
        }
        let answer = self.apply(job, report);
        // a log that cannot be recovered does not keep the editor's text from running, but a Program that fetches
        // does not start over by itself
        if job.kind == job_kind::RECOVER_THEN_TEXT && answer.taken == Taken::NoRun {
            let plain = without_log(job, job_kind::TEXT_AFTER_LOSS);
            return self.take_checked(&plain, compiler);
        }
        // a recovery that is to take a text after its replay: answered when the replay ends (at once, if there is none)
        if answer.taken == Taken::Recovered
            && let Some((text_job, text_report)) = self.waiting.take()
        {
            if self.replaying() {
                self.waiting = Some((text_job, text_report));
                return self.deferred(job.job);
            }
            return self.apply(&text_job, text_report);
        }
        answer
    }

    /// The answer to a job that waits for a recovery's replay or for the store: still out, its report comes later
    /// (`take_report`).
    fn deferred(&self, job: u32) -> Answer {
        let report = RunReport {
            job,
            step: self.step,
            refusal: refusal::DEFERRED,
            ..RunReport::default()
        };
        Answer {
            report,
            taken: Taken::Deferred,
        }
    }

    /// Takes a job whose report (`run_job`) is made: the run takes its text, or a recovery opens.
    fn apply(&mut self, job: &RunJob, mut report: RunReport) -> Answer {
        self.opening = job.job;
        self.opening_opens = job.opens;
        let clean = report.diags.iter().all(|d| d.severity != severity::ERROR);
        let recovery = job.kind == job_kind::RECOVER || job.kind == job_kind::RECOVER_THEN_TEXT;
        // another file is not an edit of this run's text: its run ends, whether or not the new file builds
        if (self.live.is_some() || self.bench.is_some()) && !recovery && job.name != self.name {
            self.live = None;
            self.bench = None;
            self.effects.forget_run();
            self.pending.clear();
            self.files.clear();
            self.fresh = false;
        }
        // this job supersedes one still waiting for the store; `store_verdict` holds it in turn if it must wait
        if !recovery {
            self.keeper.drop_held();
        }
        let noted = self.host.noted();
        let taken = if recovery {
            self.recover(job, &mut report)
        } else if !clean {
            self.host.drop_hold();
            Taken::Kept
        } else if let Some(taken) = self.host_verdict(job, &mut report) {
            taken
        } else if self.store_verdict(job) {
            // still out until the store is read: a report now would close the job, and the held run's own report, with
            // its views, would be dropped as stale
            self.editor_step = job.step;
            // this report is not sent, so what the gate noted in it is noted again by the one that is
            self.host.set_noted(noted);
            return self.deferred(job.job);
        } else {
            let same_code = job.kind == job_kind::TEXT && job.files == self.files;
            // a person opened the file again: a new run, not an edit of this one
            let reopened = job.opens > self.run_opens;
            if reopened && self.bench.is_some() {
                self.judge_whole(job, "the file was opened again", &mut report)
            } else if let Some(bench) = &mut self.bench {
                // a workbench's edit is taken in place by its composed run; its timeline is not the editor's yet
                // other package files are a new version of them under the same timeline: the parts of the edited
                // package are built again, the rest keep their state
                // a text job always names the files the editor holds: a gesture's preview of a package file is in force
                // until its commit, and a job that arrives first takes the run back to the editor's files
                let retexted = if job.kind == job_kind::TEXT {
                    bench.retext_files(&job.text, &job.files)
                } else {
                    Err("new package code takes a new run".to_owned())
                };
                match retexted {
                    Ok(patches) => {
                        self.pending.extend(patches);
                        Taken::InPlace
                    }
                    Err(why) => self.judge_whole(job, &why, &mut report),
                }
            } else {
                match (&mut self.live, same_code) {
                    // another Program of the file was chosen: a new run, which judges it whole
                    (Some(live), true)
                        if job
                            .program
                            .as_deref()
                            .or_else(|| live.programs().first().map(String::as_str))
                            .is_some_and(|want| {
                                want != live.program() && live.programs().iter().any(|p| p == want)
                            }) =>
                    {
                        self.judge_whole(job, "another Program was opened", &mut report)
                    }
                    (Some(_), _) if reopened => self.judge_whole(job, "the file was opened again", &mut report),
                    (Some(live), true) => match retext_noting(live, &job.text) {
                        Ok((patches, at, was)) => {
                            self.pending.extend(patches);
                            let stamps = live.rebuild_stamps_from(at);
                            // the later history the edit discarded took its steps with it
                            self.steps.retain(|(t, _)| *t <= was);
                            match stamps.last() {
                                Some(stamp) => self.steps.push((*stamp, job.step)),
                                None => match self.steps.last_mut() {
                                    Some(last) => last.1 = job.step,
                                    None => self.open_step = job.step,
                                },
                            }
                            Taken::InPlace
                        }
                        Err(why) => self.judge_whole(job, &why, &mut report),
                    },
                    (Some(_), false) => self.judge_whole(job, "new package code takes a new run", &mut report),
                    (None, _) => self.open(job, &mut report),
                }
            }
        };
        if !matches!(taken, Taken::Kept | Taken::Refused) {
            self.step = job.step;
            self.files = job.files.clone();
        }
        self.editor_step = job.step;
        if clean && !matches!(taken, Taken::Kept | Taken::Refused) {
            self.debug_settled(job);
        }
        if matches!(
            taken,
            Taken::Opened | Taken::Restarted | Taken::NoRun | Taken::Recovered
        ) {
            // a new run is a new timeline: it begins on the text of this step, at the move count the editor core holds
            self.steps.clear();
            self.open_step = job.step;
            self.moves = job.moves;
            self.lost_until = (taken == Taken::Recovered).then_some(Seconds::ZERO);
            self.announce = None;
        }
        if let Some(l) = &self.live {
            report.diags.extend(l.findings().iter().cloned());
        }
        if let Some(b) = &self.bench {
            report.diags.extend(b.findings().iter().cloned());
        }
        report.diags.extend(self.kept_notes());
        // a run on an earlier text than the editor's is at no step the editor core knows
        report.step = if taken == Taken::Recovered && std::mem::take(&mut self.earlier) {
            0
        } else {
            self.step
        };
        // The views are the page's panes: a run names its own; a text that builds and holds none says so; a text that
        // does not build, or whose run did not open, says nothing, so the panes the page has stay.
        let open_failed = report
            .diags
            .iter()
            .any(|d| d.code == OPEN_FAILED && d.start == 0 && d.end == 0);
        report.views = match (&self.live, &self.bench, taken) {
            // a kept run the page has not drawn yet (the report of its start was dropped as stale) is named again
            (_, _, Taken::Kept) if !self.fresh => None,
            (Some(l), _, _) => Some(l.views().iter().map(|v| v.name.clone()).collect()),
            (None, Some(b), _) => Some(b.views().to_vec()),
            (None, None, _) if open_failed => None,
            (None, None, _) => Some(Vec::new()),
        };
        // the Programs the page can open, for the Run pane's picker (a workbench runs whole, and lists none)
        report.programs = self.live.as_ref().map(|l| l.programs().to_vec()).unwrap_or_default();
        if let Some(views) = &report.views {
            report.view_titles = match (&self.live, &self.bench) {
                (Some(l), _) => l.view_titles(),
                (None, Some(b)) => b.view_titles(),
                (None, None) => Vec::new(),
            };
            report.view_titles.truncate(views.len());
            report.page = match (&self.live, &self.bench) {
                (Some(l), _) => l.page(),
                (None, Some(b)) => b.page().cloned(),
                (None, None) => None,
            };
        }
        Answer { report, taken }
    }

    /// The host gate's word on a text that checks, for a run going or not (`host_gate.rs`): `Some` when the text does not
    /// go on. Held, a run that is going keeps its last accepted text, as for a text that does not check; refused, the run
    /// ends.
    fn host_verdict(&mut self, job: &RunJob, report: &mut RunReport) -> Option<Taken> {
        match self
            .host
            .judge(job, self.opened_to.get(&job.name).map(Vec::as_slice), report)
        {
            host_gate::Verdict::Go => None,
            host_gate::Verdict::Held if self.live.is_some() || self.bench.is_some() => Some(Taken::Kept),
            host_gate::Verdict::Held => Some(Taken::NoRun),
            host_gate::Verdict::Refused => {
                self.live = None;
                self.bench = None;
                self.effects.forget_run();
                self.pending.clear();
                self.fresh = false;
                Some(Taken::NoRun)
            }
        }
    }

    /// No run: the text opens one if it holds a live Program. One that will not start is listed, and there is no run.
    fn open(&mut self, job: &RunJob, report: &mut RunReport) -> Taken {
        match LiveBench::open_with(
            &job.name,
            &job.text,
            &job.files,
            self.hooks,
            self.c,
            self.wall_at_start(),
            self.kept_for_start(&job.name),
        ) {
            Ok(Some(bench)) => {
                self.replace_bench(bench, &job.name);
                return Taken::Opened;
            }
            Ok(None) => {}
            Err(message) => {
                report
                    .diags
                    .push(note(OPEN_FAILED, format!("the workbench did not open: {message}")));
                return Taken::NoRun;
            }
        }
        match Live::open_program(
            &job.name,
            &job.text,
            sources_of(&job.files),
            self.hooks,
            self.c,
            job.program.as_deref(),
        ) {
            Ok(Some(live)) => {
                self.replace(live, &job.name);
                self.restore_live(report);
                self.sync_wall();
                self.run_start();
                Taken::Opened
            }
            Ok(None) => {
                // a text its language's `check` refuses opens no run: the page says why, at the place
                report.diags.extend(crate::build_findings::refused(
                    &job.name,
                    &job.text,
                    &sources_of(&job.files),
                ));
                Taken::NoRun
            }
            Err(message) => {
                report
                    .diags
                    .push(note(OPEN_FAILED, format!("the live views did not open: {message}")));
                Taken::NoRun
            }
        }
    }

    /// The text goes to a new run, which judges it whole: accepted with the note saying why, or refused with nothing moved.
    fn judge_whole(&mut self, job: &RunJob, why: &str, report: &mut RunReport) -> Taken {
        match LiveBench::open_with(
            &job.name,
            &job.text,
            &job.files,
            self.hooks,
            self.c,
            self.wall_at_start(),
            self.kept_for_start(&job.name),
        ) {
            Ok(Some(bench)) => {
                self.replace_bench(bench, &job.name);
                report.diags.push(note(
                    RESTARTED,
                    format!("A new run started, so the timeline restarted: {why}."),
                ));
                return Taken::Restarted;
            }
            Ok(None) => {}
            Err(message) => {
                report.diags.push(note(
                    OPEN_FAILED,
                    format!("a new run could not start ({message}); nothing moved: the run plays on its last text"),
                ));
                return Taken::Refused;
            }
        }
        match Live::open_program(
            &job.name,
            &job.text,
            sources_of(&job.files),
            self.hooks,
            self.c,
            job.program.as_deref(),
        ) {
            Ok(Some(live)) => {
                self.replace(live, &job.name);
                self.restore_live(report);
                self.sync_wall();
                self.run_start();
                report.diags.push(note(
                    RESTARTED,
                    format!("A new run started, so the timeline restarted: {why}."),
                ));
                Taken::Restarted
            }
            Ok(None) => {
                self.live = None;
                self.bench = None;
                self.effects.forget_run();
                self.pending.clear();
                self.fresh = false;
                report.diags.extend(crate::build_findings::refused(
                    &job.name,
                    &job.text,
                    &sources_of(&job.files),
                ));
                Taken::NoRun
            }
            Err(message) => {
                report.diags.push(note(
                    OPEN_FAILED,
                    format!("a new run could not start ({message}); nothing moved: the run plays on its last text"),
                ));
                Taken::Refused
            }
        }
    }

    fn replace_bench(&mut self, mut bench: LiveBench, name: &str) {
        match self.opened_to.get(name) {
            Some(destinations) => bench.lock_destinations(destinations),
            None => {
                self.opened_to.insert(name.to_owned(), bench.destinations());
            }
        }
        self.halts_unsent = true;
        self.keeper.forget_unwritten();
        self.effects.forget_run();
        self.number_run(name);
        self.tell_allowed = true;
        self.unrecovered = false;
        self.live = None;
        self.bench = Some(bench);
        self.fresh = true;
        self.pending.clear();
        self.book_pending.clear();
        self.last_wall = None;
        self.name = name.to_owned();
        self.log_sent = None;
        self.log_floor = None;
        self.replay.clear();
        self.waiting = None;
    }

    /// A new run whose Program takes `Started` runs its first instant now, the kept values already there: nothing
    /// else would bring one on a demand clock (`[host.started]`).
    fn run_start(&mut self) {
        if let Some(live) = self.live.as_mut()
            && live.run_start()
        {
            self.pending.extend(live.redraw());
        }
    }

    /// A recovered run whose log holds no `Started` gets it once the replay is over, so that none of what it asks
    /// for is taken for the lost worker's. With no log at all, a Program that starts on demand is a new run: the kept
    /// values come first, once the store is read.
    fn start_recovered(&mut self, logged: bool, report: &mut RunReport) {
        // a Program that waits for no `Started` is left as the log has it: it writes nothing over a store it never read
        if !logged && self.live.as_ref().is_some_and(Live::starts_on_demand) {
            let unread = self.host.place() != wb_host::Place::Headless
                && !self.host.denies(wb_host::Capability::Store)
                && self.live.as_ref().is_some_and(Live::keeps_values)
                && !self.keeper.ready();
            if unread {
                self.start_owed = true;
                return;
            }
            self.restore_live(report);
        }
        self.run_start();
    }

    fn replace(&mut self, mut live: Live, name: &str) {
        match self.opened_to.get(name) {
            Some(destinations) => live.lock_destinations(destinations),
            None => {
                self.opened_to.insert(name.to_owned(), live.destinations());
            }
        }
        self.halts_unsent = true;
        self.keeper.forget_unwritten();
        self.effects.forget_run();
        self.offer_all = false;
        self.say_recovered = false;
        self.unrecovered = false;
        self.log_text = live.opened_text().to_owned();
        self.number_run(name);
        self.bench = None;
        self.live = Some(live);
        self.fresh = true;
        self.pending.clear();
        self.book_pending.clear();
        self.last_wall = None;
        self.name = name.to_owned();
        self.log_sent = None;
        self.log_floor = None;
        self.replay.clear();
        self.waiting = None;
    }

    /// The run of file `name` about to be in force gets a number no run had, and the writes a person's start since
    /// the last run forgets.
    fn number_run(&mut self, name: &str) {
        self.run_id = self.opening.max(self.last_run + 1);
        self.last_run = self.run_id;
        self.run_opens = self.opening_opens;
        if self.after_loss.take_if(|job| *job == self.opening).is_some() {
            self.effects.forget_writes(name);
        }
    }

    /// A fresh worker's recovery job (design61, question 2): a run on the text the kept log opened on, its other entries
    /// queued to replay in slices. With no log the job's own text opens a run.
    fn recover(&mut self, job: &RunJob, report: &mut RunReport) -> Taken {
        let (remembered, rest): (Vec<LogEntry>, Vec<LogEntry>) = job
            .log
            .entries
            .iter()
            .filter(|e| !matches!(e.kind, log_kind::ALLOWED | log_kind::WRITES | log_kind::COUNTS))
            .cloned()
            .partition(|e| e.kind == log_kind::HANDED);
        let mut entries = VecDeque::from(rest);
        let logged = !entries.is_empty();
        let start = entries.front().and_then(log::start_of);
        let mut remembered: Vec<handed::Handed> = remembered.iter().filter_map(handed::Handed::read).collect();
        // the list the run may call lives with its log; with no log, with what it handed over
        let (name, text, destinations, run, program) = match start {
            Some(start) => {
                entries.pop_front();
                remembered.retain(|h| h.run == start.run);
                let program = start.program.or_else(|| job.program.clone());
                (
                    start.name,
                    start.text,
                    Some(start.destinations),
                    Some(start.run),
                    program,
                )
            }
            // no log: it is the newest run that handed anything over, or that the tally knows of
            None => {
                let handed = remembered.iter().map(|h| h.run).max();
                let run = handed.max(self.effects.newest_run(&job.name));
                let newest = remembered.iter().rfind(|h| Some(h.run) == handed);
                let destinations = newest.map(|h| h.destinations.clone());
                remembered.retain(|h| Some(h.run) == run);
                (
                    job.name.clone(),
                    job.text.clone(),
                    destinations,
                    run,
                    job.program.clone(),
                )
            }
        };
        match Live::open_program(
            &name,
            &text,
            sources_of(&job.files),
            self.hooks,
            self.c,
            program.as_deref(),
        ) {
            Ok(Some(live)) => {
                self.replace(live, &name);
                // the person has since opened a text that does not check: this is still the run from before, so the
                // text that mends it starts theirs
                if opened_since(job) {
                    self.run_opens = job.opens.saturating_sub(1);
                }
                // a log put there to be played (a book's `play`) is of no run: a new one, with a new number
                let played = run == Some(0) && destinations.as_ref().is_some_and(|e| !e.is_empty());
                self.run_id = run.filter(|r| *r != 0).unwrap_or(self.run_id);
                self.last_run = self.last_run.max(self.run_id);
                self.effects.recover_holds(&name, self.run_id);
                if let (Some(destinations), Some(live)) = (destinations, self.live.as_mut()) {
                    live.lock_destinations(&destinations);
                    self.opened_to.insert(name.clone(), destinations);
                }
                self.effects.remember(remembered, &entries);
                // the editor core holds this log: only what follows it is sent (a played one is sent again, to name its run)
                self.log_sent = (logged && !played).then_some(0);
                self.say_recovered = logged;
                self.offer_all = true;
                self.replay_base = self.live.as_ref().map_or(0, Live::log_len);
                self.replayed = 0;
                // The run plays the text the log ends on: the job the watchdog lost is not in it, and replaying that text
                // would hang again. Say so rather than claim the editor's text.
                // another Program chosen since is taken after the replay, as a text is
                let other = job.kind == job_kind::RECOVER_THEN_TEXT
                    && job.program.as_ref().is_some_and(|want| {
                        self.live
                            .as_ref()
                            .is_some_and(|l| want != l.program() && l.programs().contains(want))
                    });
                if other || log::last_text(&entries, &text) != job.text {
                    if job.kind == job_kind::RECOVER_THEN_TEXT {
                        // a text the editor settled after the loss: untried, so it is taken when the replay ends
                        let text_job = RunJob {
                            kind: job_kind::TEXT,
                            log: wb_abi::LogTail::default(),
                            ..job.clone()
                        };
                        self.waiting = Some((text_job, report.clone()));
                    } else {
                        self.earlier = true;
                        report.diags.push(note(
                            EARLIER_TEXT,
                            "The run was recovered on an earlier text than the editor's: the text the run stopped answering on is not played again. Edit the text to run the current one.".into(),
                        ));
                    }
                }
                self.replay = entries;
                self.replay_text = text;
                // now, since a log with nothing left to replay reaches no end of a replay
                self.ask_for_recovered();
                if !self.replaying() {
                    self.start_recovered(logged, report);
                    self.answer_remembered();
                }
                Taken::Recovered
            }
            Ok(None) => {
                self.unrecovered = true;
                Taken::NoRun
            }
            Err(message) => {
                self.unrecovered = true;
                report
                    .diags
                    .push(note(OPEN_FAILED, format!("the run could not be recovered: {message}")));
                Taken::NoRun
            }
        }
    }

    /// Whether a recovery has entries left to replay.
    fn replaying(&self) -> bool {
        !self.replay.is_empty()
    }

    /// Whether there is work left for a slice: a recovery's replay, or a package case. An answer then asks for `MORE`.
    pub fn has_more(&self) -> bool {
        self.replaying() || self.seeking() || self.packages.pending() || self.has_answers()
    }

    /// Whether a seek has replay still owed.
    fn seeking(&self) -> bool {
        self.live.as_ref().is_some_and(Live::seeking)
    }

    /// Replays what a seek still owes, at once: work that reads or changes the run's state cannot wait for the
    /// slices. The patches it drew wait in `pending`.
    fn finish_seek(&mut self) {
        while self.seeking() {
            let drawn = self.seek_slice();
            self.pending.extend(drawn);
        }
    }

    fn seek_slice(&mut self) -> Vec<Patch> {
        let span = Seconds::from_f64(SEEK_SPAN).unwrap_or(Seconds::MILLI);
        self.live.as_mut().map(|l| l.seek_slice(span)).unwrap_or_default()
    }

    /// One slice of work: a recovery's replay (`SLICE` entries) while there is one, else one package case. Answers the
    /// patches that draw where it got to. An entry that does not read, or that the run refuses, ends the replay there.
    pub fn continue_work(&mut self) -> Vec<Patch> {
        let mut out = if self.seeking() {
            let mut out = self.take_pending();
            out.extend(self.seek_slice());
            out
        } else if self.replaying() {
            let drawn = self.replay_slice();
            if !self.replaying() {
                self.after_recovery();
                self.skip_replayed_requests();
                self.start_recovered(true, &mut RunReport::default());
                self.answer_remembered();
            }
            drawn
        } else if self.has_answers() {
            let mut out = self.take_pending();
            out.extend(self.deliver_answers());
            out
        } else {
            if self.packages.act.is_running() {
                let target = match (self.live.as_mut(), self.bench.as_mut()) {
                    (Some(l), _) => action_run::Target::Live(l),
                    (None, Some(b)) => action_run::Target::Bench(b),
                    (None, None) => action_run::Target::None,
                };
                self.packages.act.slice(target);
            } else {
                self.packages.step();
            }
            self.take_pending()
        };
        // The job that waited for the replay is taken now. It was answered "deferred" when it came, so its own report goes
        // to the editor core now (`take_report`); a new run's views are drawn when the core has them (`show`).
        if !self.replaying()
            && let Some((job, report)) = self.waiting.take()
        {
            self.report_out = Some(self.apply(&job, report).report);
            out.extend(self.take_pending());
        }
        out
    }

    /// The report of the job that waited for a recovery's replay, once it ended and the run took the job: the page hands it
    /// to the editor core (`Request::Report`) as it does any report.
    pub fn take_report(&mut self) -> Option<RunReport> {
        self.report_out.take()
    }

    fn replay_slice(&mut self) -> Vec<Patch> {
        let mut out = self.take_pending();
        let Some(live) = &mut self.live else {
            self.replay.clear();
            return out;
        };
        let mut inputs = Vec::new();
        let mut text = std::mem::take(&mut self.replay_text);
        while inputs.len() < SLICE
            && let Some(e) = self.replay.pop_front()
        {
            match log::input_of(&e, &mut text) {
                Ok(i) => inputs.push(i),
                Err(_) => {
                    self.replay.clear();
                    break;
                }
            }
        }
        if live.replay(&inputs).is_err() {
            self.replay.clear();
        }
        self.replay_text = text.clone();
        self.log_text = text;
        // The run's log is the editor core's while it holds exactly what was replayed; an input made between slices put
        // another entry in it, so the whole log is sent again when the replay ends.
        self.replayed += inputs.len();
        self.log_sent = (live.log_len() == self.replay_base + self.replayed).then(|| live.log_len());
        out.extend(live.redraw());
        out
    }

    /// What the run logged since the last tail, for the editor core to keep (`LOG`): a new run's first tail cuts the log
    /// to nothing and starts with the text it opened on; a log that shrank, or a run that moved along its timeline since (a rewind), is sent again whole. `None` when
    /// nothing is new.
    pub fn take_log_tail(&mut self) -> Option<LogTail> {
        // the editor core holds a log the replay has not reached the end of: a tail now would cut it to the replayed prefix
        if self.replaying() {
            return None;
        }
        if self.live.is_none() {
            return self.side_tail();
        }
        let live = self.live.as_ref()?;
        let len = live.log_len();
        let (cut_to, from, mut entries) = match self.log_sent {
            // what the editor core holds is a prefix of the log up to the floor: cut there, then what is new
            Some(sent) if self.log_floor.unwrap_or(sent).min(sent) <= len => {
                let keep = self.log_floor.unwrap_or(sent).min(sent);
                if keep < sent {
                    self.log_text = text_at(live, keep);
                }
                (keep as u32 + 1, keep, Vec::new())
            }
            _ => {
                self.log_text = live.opened_text().to_owned();
                let start = log::start_entry(
                    &self.name,
                    live.opened_text(),
                    &live.destinations(),
                    self.run_id,
                    live.program(),
                    self.run_opens,
                );
                (0, 0, vec![start])
            }
        };
        let cut = self.log_sent.is_some_and(|sent| from < sent);
        for input in live.log_from(from) {
            let entry = log::entry_of(&input, &mut self.log_text);
            entries.push(entry);
        }
        self.log_sent = Some(len);
        self.log_floor = None;
        entries.extend(self.effects.take_forget());
        let heard = std::mem::take(&mut self.say_recovered);
        (!entries.is_empty() || cut || heard).then_some(LogTail { cut_to, entries })
    }

    /// The tail of a session with no single Program's run: a workbench's endpoint list, and what is noted of the
    /// writes. It touches no log.
    fn side_tail(&mut self) -> Option<LogTail> {
        let mut entries = self.effects.take_forget();
        if self.bench.is_some()
            && std::mem::take(&mut self.tell_allowed)
            && let Some(list) = self.opened_to.get(&self.name)
        {
            entries.push(log::allowed_entry(&self.name, list));
        }
        (!entries.is_empty()).then_some(LogTail { cut_to: 0, entries })
    }

    /// The live views, if the session has a run: for a call that reads or changes the run's state, which replays a
    /// seek still owed first. A call that only takes requests or books the page's numbers uses `self.live.as_mut()`
    /// directly, so no request call replays a seek's rest in one call.
    pub fn live_mut(&mut self) -> Option<&mut Live> {
        self.finish_seek();
        self.live.as_mut()
    }

    pub fn live(&self) -> Option<&Live> {
        self.live.as_ref()
    }

    /// What the page draws after a report: a new run's views afresh (view `index` shown), a kept run's views patched
    /// where the edit changed them, and with no run nothing (the editor core, told by the report, dropped the views' panes).
    pub fn show(&mut self, index: usize) -> Vec<Patch> {
        if let Some(bench) = &mut self.bench {
            if std::mem::take(&mut self.fresh) {
                self.pending.clear();
                return bench.show();
            }
            return std::mem::take(&mut self.pending);
        }
        let Some(live) = &mut self.live else {
            return Vec::new();
        };
        if std::mem::take(&mut self.fresh) {
            self.pending.clear();
            return live.show(index);
        }
        std::mem::take(&mut self.pending)
    }

    /// The requests that keep the page's routing true to the run (CjLTpG): its key table (`KEYS`, the empty one with no
    /// run or no key) and whether its views wait for a first gesture (`LOCKED`), each when it changed since the page was told.
    pub fn take_routing(&mut self) -> Vec<wb_abi::Request> {
        let (table, locked) = match (&self.live, &self.bench) {
            (Some(l), _) => (l.key_table(), l.locked()),
            (None, Some(b)) => (b.key_table(), b.locked()),
            (None, None) => (wb_abi::KeyTable::default(), false),
        };
        let bytes = if table.entries.is_empty() {
            Vec::new()
        } else {
            table.encode()
        };
        let mut out = Vec::new();
        if bytes != self.keys_told {
            out.push(wb_abi::Request::Keys { bytes: table.encode() });
            self.keys_told = bytes;
        }
        if locked != std::mem::replace(&mut self.locked_told, locked) {
            out.push(wb_abi::Request::Locked { on: locked });
        }
        out.extend(self.take_debug_requests());
        out.extend(self.packages.take_asks());
        out
    }

    /// The editor core's slots, when what the run worker holds for them changed: the late findings of the views (WB002),
    /// the failed package cases, the run's stops, a workbench's loop that did not settle (WB010) and answers that waited
    /// (WB011), sent together
    /// because a `SLOTS` message writes the slots whole.
    pub fn take_slots(&mut self) -> Option<wb_abi::Request> {
        let late = self.live.as_mut().and_then(Live::take_late_findings);
        let tests = self.packages.take_failures();
        let halted = self.halts();
        let unsent = std::mem::take(&mut self.halts_unsent) && !halted.is_empty();
        // a workbench's loop that did not settle rides the run slot, sent when it appears, changes or goes,
        // so the Diagnostics pane shows it and drops it when the loop settles
        let unsettled = self.bench.as_ref().and_then(LiveBench::unsettled);
        let waited = self.effects.in_a_row.waited;
        if late.is_none()
            && tests.is_none()
            && !unsent
            && halted == self.halts_told
            && unsettled == self.unsettled_told
            && waited == self.waiting_told
        {
            return None;
        }
        self.waiting_told = waited;
        self.halts_told.clone_from(&halted);
        self.unsettled_told.clone_from(&unsettled);
        let mut run = late.unwrap_or_else(|| {
            self.live
                .as_ref()
                .map(|l| l.late_findings().to_vec())
                .unwrap_or_default()
        });
        if let Some(u) = unsettled {
            run.push(wb_abi::RunDiag {
                // a range in no text: the finding is about wires, not a place in the open file (halts.rs's
                // `NOWHERE`), and the row names its wires in its message
                start: u32::MAX,
                end: u32::MAX,
                severity: severity::WARNING,
                code: UNSETTLED_LOOP.into(),
                message: u.message(),
                tip: u.tip(),
            });
        }
        run.extend(self.waiting_row());
        let tests = tests.unwrap_or_else(|| self.packages.failures().to_vec());
        let slots = wb_abi::RunSlots { run, tests, halted };
        Some(wb_abi::Request::Slots { bytes: slots.encode() })
    }

    /// One warn per crossings run since the last call that ran out of its budget with instants still due:
    /// the delayed loop that did not settle, named for the page to say, on the commands that made them.
    pub(crate) fn take_unsettled(&mut self) -> Vec<String> {
        self.bench.as_mut().map_or_else(Vec::new, |b| b.take_unsettled())
    }

    /// The edits a finished action or a workbench's release made, for the editor core as one undo step (one per file),
    /// with the timeline moves they were made after.
    pub fn take_action_commits(&mut self) -> Vec<Commit> {
        std::mem::take(&mut self.packages.act.commits)
    }

    /// The page's answer to a download this session asked for (an action's file, or a step's `Save`); false when the
    /// tag is not its own.
    pub fn saved(&mut self, tag: u32, outcome: u32, code: &str) -> bool {
        self.packages.act.saved(tag, outcome, code) || self.effect_saved(tag, outcome, code)
    }

    /// What a recovery's replay pushed was performed by the worker it replaces.
    fn skip_replayed_requests(&mut self) {
        let mut lost = Vec::new();
        if let Some(l) = self.live.as_mut() {
            lost.extend(l.skip_requests());
        }
        self.answer_interrupted(lost);
    }

    /// The node of action `i`'s button (or its Cancel), as drawn now (for tests).
    pub fn action_node(&self, i: usize, cancel: bool) -> Option<u32> {
        self.packages.action_node(i, cancel)
    }

    /// The package half of the Run pane as markup, and the node of a Preset's button (for tests).
    pub fn package_markup(&self) -> String {
        self.packages.markup()
    }

    pub fn package_preset_node(&self, label: &str, pkg: u32, path: &str) -> Option<u32> {
        self.packages.preset_node(label, pkg, path)
    }

    /// What an edit taken in place drew and the page has not had: every answer to the page starts with it.
    pub fn take_pending(&mut self) -> Vec<Patch> {
        std::mem::take(&mut self.pending)
    }

    /// A display frame at the page's clock `wall_ms`: the run advances by the time since the last one (the first, or a
    /// clock that went back, only sets it).
    pub fn frame(&mut self, wall_ms: f64) -> Reply {
        if self.seeking() {
            // a seek still owed is replayed a slice at a time, display frames as well as `continue_work`: a frame
            // that replayed it all in one call would be the long call the slices avoid. The wall time passes unspent.
            self.last_wall = Some(wall_ms);
            let mut patches = self.take_pending();
            patches.extend(self.seek_slice());
            return Reply {
                patches,
                ..Reply::default()
            };
        }
        let since = self.last_wall.map_or(0.0, |w| wall_ms - w);
        self.last_wall = Some(wall_ms);
        let mut pending = self.take_pending();
        let replaying = self.replaying();
        if let Some(bench) = &mut self.bench {
            pending.extend(bench.frame(if since > 0.0 { since / 1000.0 } else { 0.0 }));
            return Reply {
                patches: pending,
                ..Reply::default()
            };
        }
        let Some(live) = &mut self.live else {
            return Reply::default();
        };
        // a run still being recovered takes no display time: its replay moves it
        let wall = if since > 0.0 && !replaying { since / 1000.0 } else { 0.0 };
        let mut reply = live.frame(wall);
        pending.append(&mut reply.patches);
        reply.patches = pending;
        self.settle_step();
        reply
    }

    /// What the run plays, a Program's or a workbench's; `None` with no sound.
    pub fn audio_format(&self) -> Option<crate::live::AudioFormat> {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.audio_format(),
            (None, Some(b)) => b.audio_format(),
            (None, None) => None,
        }
    }

    /// The device asks for `blocks` blocks (`web/audio.js`, when its ring runs low): the run makes the next ones on its
    /// grid. None when paused, stopped, or with no sound, and none while a seek replays: the pull is not a call that
    /// reads or changes the run's state, so it gives nothing rather than replay the seek's rest in one call.
    pub fn pull_audio(&mut self, blocks: usize) -> Vec<crate::live::AudioBlock> {
        if self.seeking() {
            return Vec::new();
        }
        if self.live.is_some() {
            return self.live.as_mut().map(|l| l.pull_audio(blocks)).unwrap_or_default();
        }
        self.bench.as_mut().map(|b| b.pull_audio(blocks)).unwrap_or_default()
    }

    /// The page's count of underruns so far (`[audio.underrun]`): the page's number, booked, not a call that replays.
    pub fn set_audio_underruns(&mut self, total: u64) {
        if let Some(l) = self.live.as_mut() {
            l.set_audio_underruns(total);
        }
        if let Some(b) = &mut self.bench {
            b.set_audio_underruns(total);
        }
    }

    /// Whether the page should send display frames.
    pub fn wants_frames(&self) -> bool {
        !self.book_pending.is_empty()
            || self.live.as_ref().is_some_and(Live::wants_frames)
            || self.bench.as_ref().is_some_and(LiveBench::wants_frames)
    }

    pub fn pause(&mut self) {
        if let Some(l) = &mut self.live {
            l.pause();
        }
        if let Some(b) = &mut self.bench {
            b.pause();
        }
    }

    pub fn resume(&mut self) {
        self.finish_seek();
        if let Some(l) = &mut self.live {
            l.resume();
            self.last_wall = None;
        }
        if let Some(b) = &mut self.bench {
            b.resume();
            self.last_wall = None;
        }
    }

    /// Runs the next instant; the patches that draw it.
    pub fn step_once(&mut self) -> Vec<Patch> {
        self.finish_seek();
        let mut out = self.take_pending();
        if let Some(l) = &mut self.live {
            out.extend(l.step());
        }
        if let Some(b) = &mut self.bench {
            out.extend(b.step());
        }
        self.settle_step();
        out
    }

    /// The run's timeline, if it has one (a clocked run): T, the scrubber's top and whether it is paused.
    pub fn timeline(&self) -> Option<Timeline> {
        self.live.as_ref()?.timeline()
    }

    /// Moves the run to T = `t` seconds (not past the later history's end): back, with the later history kept, or forward
    /// through it; either way the replay is owed and run in slices (`has_more`, `continue_work`, a display frame), so no
    /// one call replays a long stretch. Every write asked for before it is stale from now on, and the editor core is
    /// told where the run is (`take_step`). The patches that draw the moment, once the run stands there; none for a run
    /// with no timeline.
    pub fn seek(&mut self, t: f64) -> Vec<Patch> {
        if self.timeline().is_none() {
            return Vec::new();
        }
        let mut out = self.take_pending();
        let to = Seconds::from_f64(t.max(0.0)).unwrap_or(Seconds::ZERO);
        let logged = self.live.as_ref().map_or(0, |l| l.log_len());
        if let Some(l) = &mut self.live {
            out.extend(l.seek_to(to));
        }
        self.moves += 1;
        // a seek back takes inputs out of the log: the editor core's copy is cut to what is left, not sent again
        let kept = self.live.as_ref().map_or(0, |l| l.log_len());
        if kept < logged {
            self.log_floor = Some(self.log_floor.map_or(kept, |f| f.min(kept)));
        }
        // the text in force may be another one: an action begun before it may not write
        self.packages.act.mark_stale();
        self.step = self.step_in_force();
        self.editor_step = self.step;
        self.announce = Some((self.step, self.moves));
        out
    }

    /// How many moves of the timeline the run has made: a Grip's commit carries it, and the editor core drops one made
    /// before a move it has heard of.
    pub fn moves(&self) -> u32 {
        self.moves
    }

    /// The `STEP` the editor core has not heard, once: the history step in force at T and the number of moves.
    pub fn take_step(&mut self) -> Option<(u32, u32)> {
        self.announce.take()
    }

    /// The step of the text in force at T: the last text edit at or before it, else the one the run opened on.
    fn step_in_force(&self) -> u32 {
        let Some(live) = &self.live else { return self.step };
        let t = live.t_shown();
        if self.lost_until.is_some_and(|until| t <= until) {
            return self.step;
        }
        self.steps
            .iter()
            .rev()
            .find(|(at, _)| *at <= t)
            .map_or(self.open_step, |(_, step)| *step)
    }

    /// After the run moved on its own (a frame, a step): when it has reached a moment with another text, the editor core
    /// is told, and the move counts.
    fn settle_step(&mut self) {
        if self.timeline().is_none() {
            return;
        }
        self.prune();
        let at = self.step_in_force();
        if at != self.step {
            self.step = at;
            self.editor_step = at;
            self.moves += 1;
            self.packages.act.mark_stale();
            self.announce = Some((at, self.moves));
        }
    }

    /// Forgets the steps of a later history that is gone (an edit, a Control or a Grip made from an earlier point took it).
    fn prune(&mut self) {
        let Some(live) = &self.live else { return };
        if !live.holds_later() {
            let t = live.t_exact();
            self.steps.retain(|(at, _)| *at <= t);
        }
    }

    /// What the Timeline pane and the status line's run half show now, drawn in their hosts (`page::TIMELINE_HOST`, `page::STATUS_RUN`): the patches since they were last drawn.
    pub fn pane_patches(&mut self) -> Vec<Patch> {
        // a held text's card comes first: a run that is going keeps its last text, and the card is for the new one
        let state = match (self.host.notes(), self.timeline()) {
            (Some(notes), _) => PaneState::Held(notes.to_vec()),
            (None, Some(tl)) => PaneState::Timeline {
                t_ms: (tl.t * 1000.0).round() as i64,
                top_ms: (tl.top * 1000.0).round() as i64,
                paused: tl.paused,
            },
            (None, None) if self.live.is_some() => PaneState::NoTimeline,
            (None, None) => PaneState::Idle,
        };
        let mut out = self.pane.draw(state);
        out.extend(self.packages.draw());
        out.extend(self.debug_patches());
        out.extend(self.status_patches());
        out
    }

    /// What the run's half of the status line says now, drawn in `page::STATUS_RUN`: the patches since it was last drawn.
    pub fn status_patches(&mut self) -> Vec<Patch> {
        let status = match (&self.live, &self.bench) {
            (Some(l), _) => l.status(),
            (None, Some(b)) => b.status(),
            (None, None) => RunStatus::Idle,
        };
        self.status.draw(status)
    }

    pub fn status_markup(&self) -> String {
        self.status.markup()
    }

    /// An event on a node the Timeline pane made: a button or the scrubber. `None` when the node is not the pane's. A
    /// move of the scrubber pauses the run where it lands (scrubbing is looking); Resume plays it on.
    pub fn pane_event(&mut self, ev: &Event) -> Option<Vec<Patch>> {
        if self.held_event(ev) {
            return Some(self.pane_patches());
        }
        if let Some(patches) = self.debug_event(ev) {
            return Some(patches);
        }
        if self.packages.event(ev) {
            return Some(self.pane_patches());
        }
        if !self.pane.owns(ev.node) {
            return None;
        }
        let mut out = Vec::new();
        match self.pane.ask(ev) {
            Some(Ask::Pause) => self.pause(),
            Some(Ask::Resume) => self.resume(),
            Some(Ask::RunAnyway) => self.run_anyway(),
            Some(Ask::Step) => out = self.step_once(),
            Some(Ask::Seek(t)) => {
                self.pause();
                out = self.seek(t);
            }
            None => {}
        }
        out.extend(self.pane_patches());
        Some(out)
    }

    /// *Run anyway*: the held text is taken. Where it names destinations the run may not call, its list becomes the run's,
    /// which its log's start entry then says.
    fn run_anyway(&mut self) {
        let Some((mut job, destinations, lost)) = self.host.accept() else {
            return;
        };
        // the press on the card after a loss starts the run: the person's own, unlike an approved edit
        self.after_loss = lost.then_some(job.job);
        // and it lets go of a recovery that failed: the text is not turned back into the held one
        if lost {
            self.unrecovered = false;
            self.tallied = true;
        }
        // the held text is the one the editor holds (a text with errors drops the hold), so it is in force; a move of
        // the timeline since it was judged took the editor to another text, and it follows the run back
        let followed = self.editor_step != job.step;
        job.base_step = self.editor_step;
        job.moves = self.moves;
        let was = destinations.map(|new| self.allow(&job.name, Some(new)));
        let answer = self.take(&job, None);
        if let Some(was) = was
            && matches!(answer.taken, Taken::Kept | Taken::Refused | Taken::Stale)
        {
            self.allow(&job.name, was);
        }
        if followed && matches!(answer.taken, Taken::InPlace | Taken::Restarted) {
            self.moves += 1;
            self.announce = Some((job.step, self.moves));
        }
        self.report_out = Some(answer.report);
    }

    /// Makes `destinations` the list of the file `name` and of its run, and answers the list it had.
    fn allow(&mut self, name: &str, destinations: Option<Vec<wb_base::Value>>) -> Option<Vec<wb_base::Value>> {
        let was = match destinations.clone() {
            Some(list) => self.opened_to.insert(name.to_owned(), list),
            None => self.opened_to.remove(name),
        };
        if name == self.name
            && let Some(list) = destinations
        {
            if let Some(live) = self.live.as_mut() {
                live.lock_destinations(&list);
                // the start entry names the list: the whole log goes again
                self.log_sent = None;
            }
            if let Some(bench) = self.bench.as_mut() {
                bench.lock_destinations(&list);
                self.tell_allowed = true;
            }
        }
        was
    }

    /// A job's log says which destinations each file's run may call, as the editor core keeps them: a worker that knows
    /// no list for a file takes that one, so an endpoint the person never saw is held here as it is by the worker it
    /// replaced.
    fn seed_destinations(&mut self, job: &RunJob) {
        if job.tally && !self.tallied {
            self.tallied = true;
            self.last_run = self.last_run.max(self.effects.seed_writes(&job.log.entries));
            self.effects.counts.seed(&job.log.entries);
        }
        for e in &job.log.entries {
            if let Some(list) = log::allowed_of(e) {
                self.opened_to.entry(e.name.clone()).or_insert(list);
            }
        }
    }

    /// The node a control of the pane is drawn as, and the pane's markup (for tests).
    pub fn pane_node(&self, act: PaneAct) -> Option<u32> {
        self.pane.node_of(act)
    }

    pub fn pane_markup(&self) -> String {
        self.pane.markup()
    }

    /// A workbench's own edits of its texts (a release) join the list the editor core's one step is taken from
    /// (`take_action_commits`).
    fn bench_commit(&mut self) {
        if let Some(b) = self.bench.as_mut() {
            self.packages.act.commits.extend(b.take_commits());
        }
    }

    /// The workbench's composed run, if the session's text is a workbench file.
    pub fn bench(&self) -> Option<&LiveBench> {
        self.bench.as_ref()
    }

    /// The workbench's composed run, to read what needs it mutably (a part's `text` hook, its actions).
    pub fn bench_mut(&mut self) -> Option<&mut LiveBench> {
        self.bench.as_mut()
    }

    /// An event on a node a workbench's pane made, and the patches that draw what it did (what an edit taken in place drew
    /// first). `None` when the session holds no workbench.
    pub fn bench_event(&mut self, ev: &Event) -> Option<Vec<Patch>> {
        self.sync_wall();
        let mut out = std::mem::take(&mut self.pending);
        out.extend(self.bench.as_mut()?.event(ev));
        self.bench_commit();
        Some(out)
    }

    /// A pointer-up on a workbench's pane with the page's viewport: a release off the page cancels a Grip's drag.
    pub fn bench_event_seen(&mut self, ev: &Event, seen: &Seen) -> Option<Vec<Patch>> {
        self.sync_wall();
        let mut out = std::mem::take(&mut self.pending);
        out.extend(self.bench.as_mut()?.event_seen(ev, seen));
        self.bench_commit();
        Some(out)
    }

    /// The one request to measure strings a workbench's panels made this frame.
    pub fn bench_request(&mut self) -> Option<Request> {
        self.bench.as_mut()?.take_request()
    }

    /// The page's answer to a measure request of a workbench's panels: the patches that draw them. `None` when the
    /// session holds no workbench.
    pub fn bench_measured(&mut self, bytes: &[u8]) -> Option<Result<Vec<Patch>, MeasureDecodeError>> {
        Some(self.bench.as_mut()?.measured(bytes))
    }
}

/// `job` as a text of the kind `kind`: of its log only what goes with any job.
fn without_log(job: &RunJob, kind: u32) -> RunJob {
    let mut log = job.log.clone();
    log.entries
        .retain(|e| matches!(e.kind, log_kind::ALLOWED | log_kind::WRITES | log_kind::COUNTS));
    RunJob {
        kind,
        log,
        ..job.clone()
    }
}

/// Whether a recovery job's kept run is one a person has since started another in place of: its log's start, or with
/// no log what it handed over, is from before their latest start.
fn opened_since(job: &RunJob) -> bool {
    if !matches!(job.kind, job_kind::RECOVER | job_kind::RECOVER_THEN_TEXT) {
        return false;
    }
    if let Some(start) = job.log.entries.iter().find_map(log::start_of) {
        // an entry that says none cannot be told from an old one
        return start.opens > 0 && start.opens < job.opens;
    }
    let mut handed = job.log.entries.iter().filter_map(handed::Handed::read).peekable();
    handed.peek().is_some() && handed.all(|h| h.opens < job.opens)
}

/// The text in force after the run's first `n` logged inputs: the last rebuild's among them, else the one it opened on.
fn text_at(live: &Live, n: usize) -> String {
    let mut text = live.opened_text().to_owned();
    for input in live.log_from(0).into_iter().take(n) {
        if let Some(new) = input.rebuild_source() {
            text = new.into_owned();
        }
    }
    text
}
