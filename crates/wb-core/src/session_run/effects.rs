//! The requests of the run's Program as the run worker performs them (bench/HOST.md `[host.effect]`): each is read from
//! the run after its instant, given to the page (a `Save` is a download, a `Decode` or `Encode` its codecs), and its
//! answer goes back to the run as the outcome. An answer waits here while the run is scrubbed back, and one for a run that was replaced is dropped. A
//! recovery's replay is performed by nobody.

use super::SessionRun;
use super::answers::InARow;
use super::approval::Approvals;
use super::counts::Counts;
use super::frames::patches_frame;
use super::handed::{self, Handed};
use super::keys::Keys;
use super::store::Stored;
use super::tools::{Judged, Tools, refusal};
use super::writes::{self, Writes};
use crate::downloads::Downloads;
use crate::live::Live;
use crate::live_bench::LiveBench;
use std::collections::VecDeque;
use wb_abi::schema::{picture_format, picture_outcome, save_outcome};
use wb_abi::{Frame, LogEntry, LogTail, Patch, Performer, Request};
use wb_base::Value;
use wb_host::asker::{ModelAsker, Reply, model_asker};
use wb_host::page_fetch::{self, Came};
use wb_host::{Capability, MOST_PIXELS, PictureFormat, Place, auth_header, header_size, response_headers};
use wb_run::{Answered, Asked, Outcome, Refusal, Seconds, blobs::MAX_BLOB_BYTES};

/// The tags of the files a step saves start here, apart from the tags of an action's files.
const FIRST_TAG: u32 = 1 << 24;

/// The tags of the pictures a step asks for, apart from both.
const FIRST_PICTURE_TAG: u32 = 2 << 24;

/// The tags of the fetches, the asks and the tool calls, apart from all three.
const FIRST_FETCH_TAG: u32 = 3 << 24;

/// A request or an answer, for a host that lists them (`wb run`'s `effect` and `input` rows).
#[derive(Clone, Debug)]
pub enum EffectEvent {
    Asked(Asked),
    Answered(Asked, Outcome),
}

pub(super) struct Effects {
    downloads: Downloads,
    /// The files offered to the page and the pictures asked of it, not answered.
    pending: Vec<(u32, Asked)>,
    last_picture: u32,
    last_fetch: u32,
    /// The fetches a headless host has yet to answer, by tag.
    fetches: Vec<u32>,
    /// Writes the store has not confirmed the values for yet, in push order, each with the save it waits on (`None`:
    /// the store is not read yet).
    waiting: Vec<(Option<u32>, Asked, Judged)>,
    /// The questions for a key that are out, and what the person would not give (`keys.rs`).
    pub(super) keys: Keys,
    /// The listings out, the tools proven to only read and how each call's reply is read (`tools.rs`).
    pub(super) tools: Tools,
    /// The writes the file's runs handed over (`writes.rs`): kept from run to run.
    writes: Writes,
    /// The requests counted against each destination's limit: the file's, as the writes are.
    pub(super) counts: Counts,
    /// What this recovered run held before its worker was lost, to hold again as it pushes it again.
    held_before: Vec<(String, Seconds)>,
    /// What the editor core has yet to hear of the writes, in order.
    pub(super) notes: Vec<LogEntry>,
    /// What workers before this one handed to the performer and no outcome is logged for.
    remembered: Vec<Handed>,
    /// Nothing pushed up to here is performed: a worker before this one may have.
    performed_to: Option<Seconds>,
    /// A performer may hold requests of this run: a branch is told to the editor core.
    any_handed: bool,
    /// The earliest branch the editor core has yet to hear of (`Some(None)`: from before the first instant).
    forget: Option<Option<Seconds>>,
    /// Answers the run has not taken yet, oldest first; true where the run made it itself.
    due: VecDeque<(Asked, Outcome, bool)>,
    pub(super) in_a_row: InARow,
    /// The requests a limit refused that a headless host has yet to hear of.
    pub(super) limit_refused: Vec<wb_base::Value>,
    /// What the next frame asks of the page.
    pub(super) out: Vec<Request>,
    journal: Vec<EffectEvent>,
    /// The writes that wait for the person, and what they have answered (`approval.rs`).
    pub(super) approvals: Approvals,
}

impl Default for Effects {
    fn default() -> Self {
        Effects {
            downloads: Downloads::starting_after(FIRST_TAG),
            pending: Vec::new(),
            last_picture: FIRST_PICTURE_TAG,
            last_fetch: FIRST_FETCH_TAG,
            fetches: Vec::new(),
            waiting: Vec::new(),
            keys: Keys::default(),
            tools: Tools::default(),
            writes: Writes::default(),
            counts: Counts::default(),
            held_before: Vec::new(),
            notes: Vec::new(),
            remembered: Vec::new(),
            performed_to: None,
            any_handed: false,
            forget: None,
            due: VecDeque::new(),
            in_a_row: InARow::default(),
            limit_refused: Vec::new(),
            out: Vec::new(),
            journal: Vec::new(),
            approvals: Approvals::default(),
        }
    }
}

impl Effects {
    /// The run is gone: nobody waits for its answers.
    pub(super) fn forget_run(&mut self) {
        self.pending.clear();
        self.due.clear();
        self.in_a_row = InARow::default();
        self.limit_refused.clear();
        self.out.clear();
        self.fetches.clear();
        self.waiting.clear();
        self.tools.forget_run();
        self.keys.forget_run();
        self.held_before.clear();
        self.remembered.clear();
        self.performed_to = None;
        self.any_handed = false;
        self.forget = None;
        self.approvals.forget_run();
    }

    /// What the editor core is to forget or note, to go ahead of whatever is handed over next.
    pub(super) fn take_forget(&mut self) -> Vec<LogEntry> {
        let branch = self.forget.take().map(handed::forget_entry);
        branch.into_iter().chain(std::mem::take(&mut self.notes)).collect()
    }

    /// A job says a person has started a run `opens` times: what was handed over before the latest is forgotten.
    pub(super) fn start_writes(&mut self, opens: u32) {
        self.writes.start(opens);
    }

    /// A job's kept writes, for a worker that has heard none.
    pub(super) fn seed_writes(&mut self, entries: &[LogEntry]) -> u32 {
        self.writes.seed(entries)
    }

    pub(super) fn newest_run(&self, file: &str) -> Option<u32> {
        self.writes.newest_run(file)
    }

    /// A person started the run of `file` afresh: its writes are forgotten, here and in the editor core.
    pub(super) fn forget_writes(&mut self, file: &str) {
        self.writes.forget(file);
        self.notes.push(writes::forget_entry(file));
    }

    /// The recovered run `run` of `file` holds again what it had held.
    pub(super) fn recover_holds(&mut self, file: &str, run: u32) {
        self.held_before = self.writes.held_by(file, run);
    }

    /// The page says `asked`, a write of run `run` of `file` that was tallied as handed over, never left it. With
    /// `recorded`, the editor core tallied it too and is told.
    fn never_left(&mut self, asked: &Asked, file: &str, run: u32, recorded: bool) {
        let Some(key) = writes::tallied(&asked.request) else {
            return;
        };
        let era = writes::Era {
            run,
            restarts: asked.restarts,
        };
        if recorded {
            let note = self.writes.never_left(file, era, &key);
            self.notes.push(note);
        } else {
            self.writes.take_back(file, era, &key);
        }
    }

    /// Whether an earlier run or era of `file` handed over a write equal to `asked`, and run `run` in its era has not.
    pub(super) fn sent_before(&self, asked: &Asked, file: &str, run: u32) -> bool {
        let era = writes::Era {
            run,
            restarts: asked.restarts,
        };
        self.writes.sent_before(file, era, &writes::key(&asked.request))
    }

    /// Whether `asked`, a write of run `run` of `file`, is one an earlier run handed over and is so held back.
    fn holds_back(&mut self, asked: &Asked, file: &str, run: u32) -> bool {
        let era = writes::Era {
            run,
            restarts: asked.restarts,
        };
        let key = writes::key(&asked.request);
        let again = self.held_before.iter().position(|(k, t)| *k == key && asked.t <= *t);
        if let Some(at) = again {
            self.held_before.remove(at);
            return true;
        }
        if !self.writes.owes(file, era, &key) {
            return false;
        }
        let note = self.writes.hold(file, era, &key, asked.t);
        self.notes.push(note);
        true
    }

    /// A recovery: `remembered` was handed over by the workers before, and `log` holds what came of some of it.
    pub(super) fn remember(&mut self, remembered: Vec<Handed>, log: &VecDeque<LogEntry>) {
        self.performed_to = remembered.iter().map(|h| h.t).max();
        self.any_handed = !remembered.is_empty();
        self.remembered = handed::unanswered(remembered, log.iter());
    }

    /// The remembered request equal to `asked`, which the run has made again, is this one. With `exact`, only one
    /// pushed at the same instant. False when there is none.
    fn recall(&mut self, asked: &Asked, exact: bool) -> bool {
        // a lowered limit leaves it the same request
        let request = writes::key(&asked.request);
        let at = self
            .remembered
            .iter()
            .position(|h| h.port == asked.port && (!exact || h.t == asked.t) && h.key == request);
        at.map(|at| self.remembered.remove(at)).is_some()
    }

    /// An answer the run makes itself. One `interrupted` is not held: there are no more of those than were asked
    /// before (`[host.outcome]`).
    pub(super) fn answer(&mut self, mut asked: Asked, outcome: Outcome) {
        // one `interrupted` may have been handed over; every other answer of the run's own is to one that was not
        let own = outcome != interrupted();
        asked.unsent = own && may_have_left(&asked);
        self.due.push_back((asked, outcome, own));
    }

    /// A no from outside to a write that was never handed over: the person's, or the store's failure.
    pub(super) fn never_sent(&mut self, mut asked: Asked, outcome: Outcome) {
        asked.unsent = may_have_left(&asked);
        self.heard(asked, outcome);
    }

    /// The answer of a performer or the store.
    pub(super) fn heard(&mut self, asked: Asked, outcome: Outcome) {
        self.in_a_row.heard();
        self.due.push_back((asked, outcome, false));
    }
}

/// Whether anybody still waits for `asked`: its outcome is awaited (no branch has left it behind) and the state that
/// asked is the one in force, not one an edit has since started over.
pub(super) fn wanted(live: Option<&Live>, bench: Option<&LiveBench>, asked: &Asked) -> bool {
    match (live, bench) {
        (Some(l), _) => l.awaits(asked) && !l.started_over(asked),
        (None, Some(b)) => b.awaits(asked) && !b.started_over(asked),
        (None, None) => false,
    }
}

/// The outcome of `asked` for a response: the headers kept are those `[host.response-headers]` names.
pub(crate) fn fetched(asked: &Asked, status: u16, headers: &[(String, String)], body: Vec<u8>) -> Outcome {
    let want: Vec<String> = asked
        .request
        .get("want")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|w| w.as_str().map(str::to_string))
        .collect();
    let auth = asked.request.get("to").and_then(auth_header);
    Outcome::fetched(status, response_headers(headers, &want, auth.as_deref()), body)
}

/// The bytes of a `Fetch`'s body; `None` when they are not held.
fn body_of(asked: &Asked) -> Option<Vec<u8>> {
    match asked.bytes(&["body"]) {
        Some(bytes) => Some(bytes.to_vec()),
        None => {
            let none = asked
                .request
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty();
            none.then(Vec::new)
        }
    }
}

/// Whether a host remembers handing `asked` over, and so must be told when it did not. Every call of a tool is: a read
/// may be put to a person, whose no must not be taken for the outcome of an equal call that did leave.
fn may_have_left(asked: &Asked) -> bool {
    may_have_left_of(asked.effect.request, &asked.request)
}

fn may_have_left_of(kind: &str, request: &Value) -> bool {
    kind == "Invoke" || (kind == "Fetch" && wb_host::writes(request))
}

fn interrupted() -> Outcome {
    Outcome::Failed("interrupted".to_string())
}

fn unstored(why: &str) -> Outcome {
    Outcome::Failed(format!(
        "not performed: the values it may depend on were not stored ({why})"
    ))
}

fn not_held() -> Outcome {
    Outcome::Failed("the bytes are not held".to_string())
}

/// A name a file can have everywhere: no folder, no control character, and an extension (`[host.save]`).
fn name_problem(name: &str) -> Option<String> {
    let extension = name
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty());
    (name.contains(['/', '\\']) || name.chars().any(char::is_control) || !extension)
        .then(|| format!("the file name {name:?} needs an extension and no `/`, `\\` or control character"))
}

/// The page's refusal code as an outcome. The platform's own words for a person saying no and for a size limit are
/// those; anything else is the attempt going wrong.
fn outcome_of(outcome: u32, code: &str) -> Outcome {
    match outcome {
        save_outcome::SAVED | save_outcome::DOWNLOADED => Outcome::Done,
        _ => match code {
            "declined" => Outcome::Refused(Refusal::Declined),
            "too_large" => Outcome::Refused(Refusal::TooLarge),
            code => Outcome::Failed(code.to_string()),
        },
    }
}

impl SessionRun {
    /// Reads what the run's steps asked of the host since the last time and starts on it.
    pub(super) fn collect_effects(&mut self) {
        if self.replaying() {
            return;
        }
        self.note_branch();
        let asked = match (self.live.as_mut(), self.bench.as_mut()) {
            (Some(l), _) => l.take_requests(),
            (None, Some(b)) => b.take_requests(),
            (None, None) => return,
        };
        for asked in asked {
            self.effects.journal.push(EffectEvent::Asked(asked.clone()));
            self.perform(asked);
        }
        if self.waiting_answers() > 0 {
            self.effects.in_a_row.wait();
        }
    }

    /// Performs one request: a row of `bench_check::EFFECTS` is an arm here.
    fn perform(&mut self, asked: Asked) {
        let cap = match asked.effect.request {
            "Save" => Capability::FileSave,
            "Fetch" => Capability::NetCall,
            "Ask" => Capability::Model,
            "Invoke" => Capability::Tool,
            _ => Capability::Image,
        };
        // a worker before this one may have performed it: it is never performed again (`[host.outcome]`)
        let outside = matches!(cap, Capability::NetCall | Capability::Model | Capability::Tool);
        if outside && self.effects.performed_to.is_some_and(|to| asked.t <= to) {
            let remembered = self.effects.recall(&asked, true) || self.effects.recall(&asked, false);
            return self.answer_lost(asked, remembered);
        }
        if self.host.denies(cap) {
            return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
        }
        // an earlier run of the file handed it over, and nobody asked for it again: with no person to ask, it is
        // held back here; a person is told so as it is shown (`approval.rs`)
        if matches!(cap, Capability::NetCall | Capability::Tool)
            && self.host.place() == Place::Headless
            && self.judged(&asked.request) != Judged::Passes
            && self.effects.holds_back(&asked, &self.name, self.run_id)
        {
            return self.effects.answer(asked, interrupted());
        }
        match asked.effect.request {
            "Save" => self.save(asked),
            "Decode" => self.decode(asked),
            "Encode" => self.encode(asked),
            "Fetch" => self.fetch(asked),
            "Ask" => self.ask(asked),
            "Invoke" => self.invoke(asked),
            other => {
                let why = format!("this place performs no `{other}`");
                self.effects.answer(asked, Outcome::Failed(why));
            }
        }
    }

    fn save(&mut self, asked: Asked) {
        let field = |name: &str| asked.request.get(name).and_then(Value::as_str).unwrap_or("");
        let name = field("name").to_owned();
        if let Some(why) = name_problem(&name) {
            return self.effects.answer(asked, Outcome::Failed(why));
        }
        let kind = super::action_run::media_class(field("media"));
        let Some(bytes) = asked.bytes(&["bytes"]) else {
            return self.effects.answer(asked, not_held());
        };
        let ask = self.effects.downloads.offer(&name, kind, bytes.to_vec());
        if let Request::Download { tag, .. } = &ask {
            self.effects.pending.push((*tag, asked));
        }
        self.effects.out.push(ask);
    }

    /// A `Fetch` the run judged (`Asked::problem`). The headless host answers it, or a performer outside the worker
    /// takes it, asked first for a key where the endpoint has an `auth`; a write goes only once the store holds the
    /// values it may depend on (`[host.effect-when]`).
    fn fetch(&mut self, asked: Asked) {
        if let Some(why) = asked.problem() {
            let why = why.to_owned();
            return self.effects.answer(asked, Outcome::Failed(why));
        }
        if self.host.place() != Place::Headless {
            if !self.performs_fetches() {
                return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
            }
            if let Some((origin, secret)) = page_fetch::key_of(&asked.request) {
                let (origin, secret) = (origin.to_owned(), secret.to_owned());
                return self.with_key(asked, origin, secret);
            }
        }
        let (judged, t) = (Judged::of(&asked.request), asked.t);
        self.once_stored(asked, judged, t);
    }

    /// Passes on a request a place may perform: one that is held, only once the store holds the values it may depend on.
    /// `t` is when it counts against its limit, if it goes now.
    pub(super) fn once_stored(&mut self, asked: Asked, judged: Judged, t: Seconds) {
        if judged == Judged::Passes {
            return self.pass_on(asked, judged, t);
        }
        match self.stored() {
            Stored::Yes => self.pass_on(asked, judged, t),
            Stored::After(save) => self.effects.waiting.push((save, asked, judged)),
            Stored::Never(why) => self.effects.answer(asked, unstored(&why)),
        }
    }

    /// Who answers this session's asks: the place's asker, where something outside carries for it.
    fn model_asker(&self) -> Option<&'static dyn ModelAsker> {
        self.asker.then(|| model_asker(self.host.place())).flatten()
    }

    /// An `Ask` the run judged. It is a read, so it waits for no store. The headless host answers it, or else a
    /// performer outside the worker does, as the place's asker says.
    fn ask(&mut self, asked: Asked) {
        if let Some(why) = asked.problem() {
            let why = why.to_owned();
            return self.effects.answer(asked, Outcome::Failed(why));
        }
        if asked.too_large() {
            return self.effects.answer(asked, Outcome::Refused(Refusal::TooLarge));
        }
        if self.host.place() != Place::Headless {
            let Some(asker) = self.model_asker() else {
                return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
            };
            if let Some(why) = asker.refused(&asked.request) {
                return self.effects.answer(asked, refusal(why));
            }
        }
        let t = asked.t;
        self.pass_on(asked, Judged::Passes, t);
    }

    /// The last of a request a place may perform, once nothing else keeps it: its limit, at the run's `t`, then whoever
    /// performs it.
    fn pass_on(&mut self, asked: Asked, judged: Judged, t: Seconds) {
        let Some(asked) = self.within_limit(asked, t) else {
            return;
        };
        match judged {
            Judged::Passes if !self.effects.approvals.said_none(&asked) => self.hand(asked, judged),
            _ => self.put_to_person(asked, judged),
        }
    }

    /// Gives the request to whoever performs it: a headless host by tag, or the page's performer, which has the editor
    /// core remember it first.
    pub(super) fn hand(&mut self, asked: Asked, judged: Judged) {
        // what a branch forgets is older than this: it travels ahead of it
        self.note_branch();
        let tool = asked.effect.request == "Invoke" && self.host.place() != Place::Headless;
        let mut call = String::new();
        if asked.effect.request == "Fetch" && self.host.place() != Place::Headless {
            let Some(body) = body_of(&asked) else {
                return self.effects.answer(asked, not_held());
            };
            let Some(written) = page_fetch::call(&asked.request, &self.name, &body, MAX_BLOB_BYTES) else {
                return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
            };
            call = written;
        }
        if tool {
            // written before anything is remembered or counted: what cannot be written is not handed over
            let Some(written) = self.caller().and_then(|c| c.call(&asked.request)) else {
                return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
            };
            call = written;
        }
        self.effects.last_fetch += 1;
        let tag = self.effects.last_fetch;
        // tallied at the person's latest start heard of, which may be past the run's own
        let opens = self.effects.writes.opens();
        if tool {
            self.effects.tools.read_as.insert(tag, judged.effect());
        }
        if let Some(key) = writes::tallied(&asked.request) {
            let era = writes::Era {
                run: self.run_id,
                restarts: asked.restarts,
            };
            if asked.effect.request == "Ask"
                && let Some(asker) = self.model_asker()
            {
                let stored = self.effects.writes.made_before(&self.name, era, &key, asked.t);
                call = asker.call(&asked.request, stored);
            }
            self.effects.writes.written(&self.name, opens, era, &key, asked.t);
        }
        // a workbench's requests are performed as a Program's are, and its run is not recovered
        let of = match (&self.live, &self.bench) {
            (Some(l), _) => Some((l.destinations(), false)),
            (None, Some(b)) => Some((b.destinations(), true)),
            (None, None) => None,
        };
        if self.host.place() == Place::Headless {
            self.effects.tools.handed_as.insert(tag, judged);
            self.effects.fetches.push(tag);
        } else if let Some((destinations, workbench)) = of {
            let mut handed = Handed::of(&asked, self.run_id, opens, &self.name, tag, destinations);
            handed.workbench = workbench;
            let tail = LogTail {
                cut_to: 0,
                entries: self.effects.take_forget().into_iter().chain([handed.entry()]).collect(),
            };
            self.effects.any_handed |= !workbench;
            self.effects.out.push(Request::Perform {
                tag,
                by: match asked.effect.request {
                    "Ask" => Performer::Ask,
                    "Invoke" => Performer::Tool,
                    _ => Performer::Fetch,
                },
                bytes: tail.encode(),
                call,
            });
        }
        self.effects.pending.push((tag, asked));
    }

    /// The writes that waited for save `seq` (and, when it is `None`, for the store to be read).
    pub(super) fn release_writes(&mut self, seq: Option<u32>, outcome: Result<(), &str>) {
        let (ready, waiting): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.effects.waiting)
                .into_iter()
                .partition(|(save, ..)| match seq {
                    Some(seq) => save.is_some_and(|s| s <= seq),
                    None => save.is_none(),
                });
        self.effects.waiting = waiting;
        if !ready.is_empty() {
            self.effects.in_a_row.heard();
        }
        for (_, asked, judged) in ready {
            if !self.wanted(&asked) {
                continue;
            }
            match outcome {
                Err(why) => self.effects.never_sent(asked, unstored(why)),
                Ok(()) if seq.is_some() => self.pass_on(asked, judged, self.run_t()),
                // the store is read now: what is to be written for it is asked afresh
                Ok(()) => {
                    let t = asked.t;
                    self.once_stored(asked, judged, t);
                }
            }
        }
    }

    /// Whether `asked`, not handed over yet, is still to be performed (`wanted`).
    pub(super) fn wanted(&self, asked: &Asked) -> bool {
        wanted(self.live.as_ref(), self.bench.as_ref(), asked)
    }

    /// A branch leaves what was asked after it behind, here and in the editor core's memory of what was handed over.
    pub(super) fn note_branch(&mut self) {
        let Some(at) = self.live.as_mut().and_then(crate::live::Live::take_branch) else {
            return;
        };
        self.effects.held_before.retain(|(_, t)| at.is_some_and(|at| *t <= at));
        self.drop_gone_writes();
        if !self.effects.any_handed {
            return;
        }
        self.effects.performed_to = self.effects.performed_to.min(at);
        self.effects.remembered.retain(|h| at.is_some_and(|at| h.t <= at));
        self.effects.forget = Some(self.effects.forget.map_or(at, |was| was.min(at)));
    }

    /// After a recovery: the run goes on to the last instant a request was handed over at, so that every push a worker
    /// before may have made is made now, and answered interrupted; what it does not make again is answered from the
    /// memory of it.
    pub(super) fn answer_remembered(&mut self) {
        let Some(to) = self.effects.performed_to else {
            return;
        };
        // the store's read may come between a recovery's slices: it is answered when the replay ends
        if self.start_owed || self.replaying() {
            return;
        }
        if let Some(live) = self.live.as_mut() {
            let patches = live.run_past(to);
            self.pending.extend(patches);
        }
        self.collect_effects();
        for h in std::mem::take(&mut self.effects.remembered) {
            // one already answered has no request left to answer with: the replay is what pushes it again
            let asked = self
                .live
                .as_mut()
                .zip(h.request)
                .and_then(|(l, request)| l.adopt(h.t, h.port, h.answers, request));
            if let Some(asked) = asked {
                self.effects.answer(asked, interrupted());
            }
        }
    }

    /// The fetches asked since the last call, by tag (`effect_of`, `effect_answered`).
    pub fn take_fetches(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.effects.fetches)
    }

    /// Answers a recovered run's lost requests: interrupted (`[host.outcome]`).
    pub(super) fn answer_interrupted(&mut self, lost: Vec<Asked>) {
        // those pushed at the instant remembered are matched first: an equal one of another instant takes what is left
        let lost: Vec<(bool, Asked)> = lost.into_iter().map(|a| (self.effects.recall(&a, true), a)).collect();
        for (found, asked) in lost {
            let remembered = found || self.effects.recall(&asked, false);
            self.answer_lost(asked, remembered);
        }
    }

    /// The outcome of a request a lost worker had pushed. A write is remembered before it is performed, so one a page
    /// does not remember never left (`[host.outcome]`).
    fn answer_lost(&mut self, asked: Asked, remembered: bool) {
        if !remembered && self.host.place() != Place::Headless && wb_host::writes(&asked.request) {
            return self.effects.answer(asked, Outcome::Refused(Refusal::Declined));
        }
        self.effects.answer(asked, interrupted());
    }

    fn decode(&mut self, asked: Asked) {
        let Some(bytes) = asked.bytes(&["blob", "hash"]) else {
            return self.effects.answer(asked, not_held());
        };
        // a `fit` below 0 asks for no scaling, as 0 does
        let fit = asked.request.get("fit").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u32;
        // judged from the header, so a picture that is too large is never given to a decoder that would allocate it
        if header_size(&bytes).is_some_and(|(w, h)| wb_run::blobs::decode_too_large(w, h, fit)) {
            return self.effects.answer(asked, Outcome::Refused(Refusal::TooLarge));
        }
        self.picture(asked, |tag| Request::Decode {
            bytes: bytes.to_vec(),
            fit,
            tag,
        });
    }

    fn encode(&mut self, asked: Asked) {
        let of_picture = |name: &str| asked.request.get("picture").and_then(|p| p.get(name));
        let side = |name: &str| of_picture(name).and_then(Value::as_f64).unwrap_or(0.0);
        let (width, height) = (side("width"), side("height"));
        let Some(rgba) = asked.bytes(&["picture", "rgba"]) else {
            return self.effects.answer(asked, not_held());
        };
        if width < 1.0 || height < 1.0 || width * height * 4.0 != rgba.len() as f64 {
            let why = format!(
                "`rgba` has {} bytes, and a picture of {width} by {height} has width * height * 4",
                rgba.len()
            );
            return self.effects.answer(asked, Outcome::Failed(why));
        }
        if width * height > MOST_PIXELS as f64 {
            return self.effects.answer(asked, Outcome::Refused(Refusal::TooLarge));
        }
        let format = match asked
            .request
            .get("format")
            .and_then(Value::as_str)
            .and_then(PictureFormat::parse)
        {
            Some(PictureFormat::Jpeg) => picture_format::JPEG,
            _ => picture_format::PNG,
        };
        let quality = asked.request.get("quality").and_then(Value::as_f64).unwrap_or(90.0) as u32;
        self.picture(asked, |tag| Request::Encode {
            rgba: rgba.to_vec(),
            width: width as u32,
            height: height as u32,
            format,
            quality,
            tag,
        });
    }

    /// Asks the page for a picture, under a tag of its own.
    fn picture(&mut self, asked: Asked, ask: impl FnOnce(u32) -> Request) {
        self.effects.last_picture += 1;
        let tag = self.effects.last_picture;
        self.effects.pending.push((tag, asked));
        self.effects.out.push(ask(tag));
    }

    /// The page's answer to a picture a step asked for (`data` the pixels, the file's bytes, or why not, by `outcome`, a
    /// `schema::picture_outcome`); false when the tag is no picture's.
    pub(super) fn effect_pictured(&mut self, tag: u32, outcome: u32, width: u32, height: u32, data: &[u8]) -> bool {
        let Some(at) = self
            .effects
            .pending
            .iter()
            .position(|(t, _)| *t == tag && tag > FIRST_PICTURE_TAG)
        else {
            return false;
        };
        let (_, asked) = self.effects.pending.remove(at);
        let outcome = match outcome {
            picture_outcome::TOO_LARGE => Outcome::Refused(Refusal::TooLarge),
            picture_outcome::DONE if asked.effect.request == "Encode" => Outcome::encoded(data.to_vec()),
            picture_outcome::DONE if u64::from(width) * u64::from(height) > MOST_PIXELS => {
                Outcome::Refused(Refusal::TooLarge)
            }
            picture_outcome::DONE if u64::from(width) * u64::from(height) * 4 == data.len() as u64 => {
                Outcome::decoded(width, height, data.to_vec())
            }
            picture_outcome::DONE => Outcome::Failed("the picture's pixels did not match its size".to_string()),
            _ => Outcome::Failed(String::from_utf8_lossy(data).into_owned()),
        };
        self.effects.heard(asked, outcome);
        true
    }

    /// The page's answer to a file a step saved; false when the tag is no such file's.
    pub(super) fn effect_saved(&mut self, tag: u32, outcome: u32, code: &str) -> bool {
        let Some(at) = self.effects.pending.iter().position(|(t, _)| *t == tag) else {
            return false;
        };
        let (_, asked) = self.effects.pending.remove(at);
        match self.effects.downloads.answer(tag, outcome, code).again {
            // the platform refused the extension: the same file goes zipped, and its answer is the request's
            Some(again) => {
                if let Request::Download { tag, .. } = &again {
                    self.effects.pending.push((*tag, asked));
                }
                self.effects.out.push(again);
            }
            None => self.effects.heard(asked, outcome_of(outcome, code)),
        }
        true
    }

    /// The request the file or picture under `tag` is for (`wb run`, which performs it itself).
    pub fn effect_of(&self, tag: u32) -> Option<&Asked> {
        self.effects.pending.iter().find(|(t, _)| *t == tag).map(|(_, a)| a)
    }

    /// What came of the file or picture under `tag`, as a host that performs it itself says (a codec, `respond`).
    pub fn effect_answered(&mut self, tag: u32, outcome: Outcome) -> Frame {
        if let Some(at) = self.effects.pending.iter().position(|(t, _)| *t == tag) {
            let (_, asked) = self.effects.pending.remove(at);
            self.effects.downloads.answer(tag, save_outcome::SAVED, "");
            self.effects.heard(asked, outcome);
        }
        self.effects_frame()
    }

    /// A no to the request under `tag` that a host that performs requests gives with nobody behind it (`wb run`'s most
    /// live requests): one of the run's own answers, and nothing of the request left.
    pub(crate) fn effect_refused(&mut self, tag: u32, why: Refusal) -> Frame {
        if let Some(at) = self.effects.pending.iter().position(|(t, _)| *t == tag) {
            let (_, asked) = self.effects.pending.remove(at);
            self.effects.answer(asked, Outcome::Refused(why));
        }
        self.effects_frame()
    }

    /// What the page's performer said of the fetch under `tag`: `reply` as `wb_host::page_fetch` reads it, `body` the
    /// response's. `None` when the tag is no fetch this run waits on. An outcome that says nothing was sent is logged
    /// as any other, as the editor core was told of the request before the page had it and waits for its one outcome;
    /// a note beside it takes the request off the tally of what was handed over.
    pub fn fetched_frame(&mut self, tag: u32, reply: &str, body: Vec<u8>) -> Option<Frame> {
        let asked = self
            .effect_of(tag)
            .filter(|a| tag > FIRST_FETCH_TAG && a.effect.request == "Fetch")?
            .clone();
        let came = page_fetch::came(&asked.request, reply, body.len() as u64, MAX_BLOB_BYTES);
        // whether it never left, and if so whether the editor core tallied it
        let never_left = match came {
            Came::Unsent(_) | Came::NoKey => Some(true),
            Came::Unrecorded(_) => Some(false),
            _ => None,
        };
        if let Some(recorded) = never_left {
            self.effects.never_left(&asked, &self.name, self.run_id, recorded);
        }
        let outcome = match came {
            Came::Done { status, headers } => fetched(&asked, status, &headers, body),
            Came::Unsent(why) | Came::Unrecorded(why) | Came::Failed(why) => Outcome::Failed(why),
            Came::NoKey => Outcome::Refused(Refusal::Declined),
            Came::TooLarge => Outcome::Refused(Refusal::TooLarge),
        };
        Some(self.effect_answered(tag, outcome))
    }

    /// What the page's performer got for the ask or the tool call under `tag`, as text, read as the place's asker or
    /// caller does. `None` when the tag is neither's.
    pub fn performed_frame(&mut self, tag: u32, reply: &str) -> Option<Frame> {
        let asked = self
            .effect_of(tag)
            .filter(|a| tag > FIRST_FETCH_TAG && matches!(a.effect.request, "Ask" | "Invoke"))?
            .clone();
        let outcome = if asked.effect.request == "Invoke" {
            self.called(tag, &asked, reply)
        } else {
            match self.model_asker()?.read(&asked.request, reply) {
                Reply::Answered(answer) => Outcome::Answered(answer),
                Reply::Refused(why) => refusal(why),
                Reply::Failed(why) => Outcome::Failed(why),
            }
        };
        Some(self.effect_answered(tag, outcome))
    }

    /// The requests and answers since the last call.
    pub fn take_effect_events(&mut self) -> Vec<EffectEvent> {
        std::mem::take(&mut self.effects.journal)
    }

    fn holds_history(&self) -> bool {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.holds_later(),
            (None, Some(b)) => b.holds_later(),
            (None, None) => false,
        }
    }

    /// Whether answers wait that the run can take now.
    pub(super) fn has_answers(&self) -> bool {
        let next = self.effects.due.front();
        next.is_some_and(|(.., own)| !self.effects.in_a_row.holds(*own, self.answer_mark()))
            && !self.replaying()
            && !self.holds_history()
    }

    /// How many answers wait for something from outside (`answers.rs`).
    pub fn waiting_answers(&self) -> usize {
        let next = self.effects.due.front();
        let held = next.is_some_and(|(.., own)| self.effects.in_a_row.holds(*own, self.answer_mark()));
        if held { self.effects.due.len() } else { 0 }
    }

    /// The end of a headless script lets a further run of the waiting answers go; false when none waits.
    pub(crate) fn release_answers(&mut self) -> bool {
        let waiting = self.waiting_answers() > 0;
        if waiting {
            self.effects.in_a_row.heard();
        }
        waiting
    }

    /// The requests a limit refused since the last call (`wb run`'s response file).
    pub(crate) fn take_limit_refused(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.effects.limit_refused)
    }

    /// Gives the run the answers that wait, and draws what came of them.
    pub(super) fn deliver_answers(&mut self) -> Vec<Patch> {
        let mut out = Vec::new();
        let mark = self.answer_mark();
        self.effects.in_a_row.resume(mark);
        while self.has_answers() {
            let Some((asked, outcome, own)) = self.effects.due.pop_front() else {
                break;
            };
            let (answered, patches) = match (self.live.as_mut(), self.bench.as_mut()) {
                (Some(l), _) => l.deliver_outcome(&asked, &outcome),
                (None, Some(b)) => b.deliver_outcome(&asked, &outcome),
                (None, None) => (Answered::Gone, Vec::new()),
            };
            out.extend(patches);
            match answered {
                Answered::Logged(_) => {
                    let mark = self.answer_mark();
                    self.effects.in_a_row.gave(own, mark);
                    self.effects.journal.push(EffectEvent::Answered(asked, outcome));
                }
                Answered::Later => {
                    self.effects.due.push_front((asked, outcome, own));
                    break;
                }
                Answered::Gone => {}
            }
        }
        out
    }

    /// The frame after an answer: the views it changed, and what it asks of the page.
    pub(super) fn effects_frame(&mut self) -> Frame {
        let mut patches = self.take_pending();
        patches.extend(self.deliver_answers());
        patches.extend(self.pane_patches());
        let mut f = patches_frame(patches);
        // the views' requests only: an answer waits while a seek replays, it is not this frame's to replay
        if let Some(l) = self.live.as_mut() {
            f.requests.extend(l.take_request());
            f.requests.extend(l.take_gpu());
        }
        f.requests.extend(self.bench_request());
        self.close_frame(&mut f);
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_abi::RunJob;
    use wb_base::parse;

    #[test]
    fn every_call_of_a_tool_may_have_left_and_a_fetch_only_where_it_writes() {
        let request = |to: &str, rest: &str| parse(&format!(r#"{{"to": {to}{rest}}}"#)).expect("JSON");
        for effect in ["reads", "writes"] {
            let tool = format!(r#"{{"server": "s", "name": "n", "effect": "{effect}"}}"#);
            assert!(may_have_left_of("Invoke", &request(&tool, "")), "{effect}");
        }
        let api = r#"{"origin": "https://a.example"}"#;
        assert!(may_have_left_of("Fetch", &request(api, r#", "method": "post""#)));
        assert!(!may_have_left_of("Fetch", &request(api, r#", "method": "get""#)));
        assert!(!may_have_left_of("Ask", &request(r#"{"tier": "fast"}"#, "")));
    }

    /// `effects_frame` only collects the views' requests; it must not finish a seek it finds owed, which would
    /// replay the whole rest in that one call (as `tests/it/sliced_seek.rs` holds for the page's public calls).
    #[test]
    fn effects_frame_does_not_finish_an_owed_seek() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/headless_counter.bench"))
            .expect("the counter fixture");
        let mut s = SessionRun::new();
        let job = RunJob {
            job: 1,
            name: "counter.bench".into(),
            text,
            step: 1,
            base_step: 0,
            ..RunJob::default()
        };
        s.take(&job, None);
        for ms in (0..=2000).step_by(100) {
            s.display_frame(f64::from(ms));
            while s.has_more() {
                s.continue_frame();
            }
        }
        s.seek(0.75);
        assert!(s.has_more(), "the replay is owed before the call");
        s.effects_frame();
        let live = s.live().expect("a run");
        assert!(
            live.seeking(),
            "effects_frame books requests, it does not replay the rest"
        );
        assert!(live.t_exact() < wb_run::Seconds::from_f64(0.75).unwrap());
        let target = wb_run::Seconds::from_f64(0.75).unwrap();
        while s.has_more() {
            s.continue_frame();
        }
        assert_eq!(s.live().unwrap().t_exact(), target);
    }
}
