//! The page that the fetch seam's tests drive: the editor core (the real one), the run worker in force and a
//! performer that keeps a list of what it was given.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Frame, LogTail, Performer, Request, RunJob};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session::Session;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};
use wb_run::{Asked, Outcome};

/// A Program that reads its endpoint at every second, or posts to it once.
pub(crate) const APP: &str = "bench 1
use host { Endpoint, Fetch, Fetched, Method, Started, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: \"https://a.example\")

record State {
  persist sent: int = 0,
  n: int = 0,
  said: String = \"\",
}
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, asks: inout [Fetch max 4], got: [Fetched max 4]) {
    ASK
    for a in got {
      match a {
        .done(request, response) => st.said = st.said + \"|done {request.tag}\"
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed {request.tag} \" + why
      }
    }
  }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(\"{st.n} {st.said}\")]) }
}
";

/// One POST, at the first tick.
pub(crate) const POST: &str = "if st.n == 0 {
      st.n = 1
      st.sent = st.sent + 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }";

/// One GET beside one POST.
pub(crate) const BOTH: &str = "if st.n == 0 {
      st.n = 1
      st.sent = st.sent + 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
      asks.push(api.get(\"/rate\", \"rate\"))
    }";

/// A POST at every tick, told apart by the tick.
pub(crate) const EVERY: &str = "st.n = st.n + 1
    asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\"))";

pub(crate) fn app(ask: &str) -> String {
    APP.replace("ASK", ask)
}

/// `ask` with no `persist` field kept.
pub(crate) fn unkept(ask: &str) -> String {
    app(ask).replace("persist sent: int = 0", "sent: int = 0")
}

pub(crate) fn job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "app.bench".into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        // as the editor core says after the one `load` of `Page`
        opens: 1,
        tally: true,
        ..RunJob::default()
    }
}

/// The page: the editor core, the run worker in force, and the performer.
pub(crate) struct Page {
    pub(crate) core: Session,
    pub(crate) run: SessionRun,
    /// What the performer was given, across workers, with the tag each worker gave it.
    pub(crate) performed: Vec<(u32, Asked)>,
    /// The call of `sample` that came with each request performed, by tag.
    pub(crate) calls: Vec<(u32, String)>,
    /// Whom each request performed was for, by tag.
    pub(crate) by: Vec<(u32, Performer)>,
    /// The listings asked of the page and not answered, by tag and server.
    pub(crate) listings: Vec<(u32, String)>,
    /// The questions for a key, by tag: the file, the origin and the secret's name.
    pub(crate) keys: Vec<(u32, String, String, String)>,
    /// The run worker the page starts.
    pub(crate) make: fn(&[Capability]) -> SessionRun,
    /// The saves that asked to be confirmed.
    pub(crate) confirms: Vec<u32>,
    pub(crate) denied: Vec<Capability>,
    pub(crate) wall: u32,
    /// Whether the frames' log tails reach the editor core.
    pub(crate) log_arrives: bool,
    /// The run workers the page has thrown away (web/runner.js counts them).
    pub(crate) replaced: u32,
    /// The person says *Send* to each write as it is shown (`[host.approval]`), and *Don't send* to one already sent.
    /// The tests of the dialog itself answer by hand.
    pub(crate) sends: bool,
    /// The page's clock as the dialog's events give it.
    clock: f64,
}

pub(crate) fn worker(denied: &[Capability]) -> SessionRun {
    SessionRun::new()
        .with_host(Place::Page, denied.to_vec())
        .with_performer()
}

impl Page {
    pub(crate) fn new() -> Page {
        Page::denying(&[])
    }

    pub(crate) fn denying(denied: &[Capability]) -> Page {
        let mut core = Session::new().with_remote_runs();
        core.init();
        let units: Vec<u16> = "bench 1\n".encode_utf16().collect();
        core.load("app.bench", &units, 0.0);
        Page {
            core,
            run: worker(denied),
            performed: Vec::new(),
            calls: Vec::new(),
            by: Vec::new(),
            listings: Vec::new(),
            keys: Vec::new(),
            make: worker,
            confirms: Vec::new(),
            denied: denied.to_vec(),
            wall: 0,
            log_arrives: true,
            replaced: 0,
            sends: true,
            clock: 1000.0,
        }
    }

    /// A page whose person answers by hand.
    pub(crate) fn asking() -> Page {
        let mut p = Page::new();
        p.sends = false;
        p
    }

    /// An event of the dialog's, as the page sends it.
    pub(crate) fn dialog_event(&mut self, node: u32, kind: u32, value: String) {
        let ev = Event {
            kind,
            value,
            ..super::session_run_host::click(node)
        };
        if let Some(f) = self.run.event_frame(&ev) {
            self.carry(&f);
        }
        self.drain();
    }

    /// The page says the write on the dialog has been painted, at time `at`.
    pub(crate) fn painted(&mut self, at: f64) {
        let (node, serial) = self.run.held_shown().expect("a dialog");
        self.dialog_event(node, event::CHANGE_VALUE, format!("{serial} {at}"));
    }

    /// A press of the dialog's button at time `at`.
    pub(crate) fn press_at(&mut self, act: HeldAct, at: f64) {
        let node = self.run.held_node(act).expect("the button");
        self.dialog_event(node, event::ACTIVATE, format!("{at}"));
    }

    /// The person reads the write on the dialog and presses `act`.
    pub(crate) fn press(&mut self, act: HeldAct) {
        let at = self.clock;
        self.clock += 1000.0;
        self.painted(at);
        self.press_at(act, at + 600.0);
    }

    /// The person who sends everything they have not sent before, and nothing twice.
    fn say_yes(&mut self) {
        while self.sends && self.run.held_shown().is_some() {
            let again = self.run.held_markup().contains("already sent");
            self.press(if again { HeldAct::Decline } else { HeldAct::Send });
        }
    }

    pub(crate) fn carry(&mut self, f: &Frame) {
        // what a tail says to forget is older than what the same frame hands over
        let last_tail = f.requests.iter().rposition(|r| matches!(r, Request::Log { .. }));
        let first_perform = f.requests.iter().position(|r| matches!(r, Request::Perform { .. }));
        if let (Some(tail), Some(perform)) = (last_tail, first_perform) {
            assert!(tail < perform, "a tail after a request handed over");
        }
        for r in &f.requests {
            match r {
                Request::Log { bytes } if self.log_arrives => {
                    self.core.log_tail(LogTail::decode(bytes).expect("a tail"));
                }
                Request::Perform { tag, by, bytes, call } => {
                    if self.core.handed(bytes) {
                        self.calls.push((*tag, call.clone()));
                        let asked = self.run.effect_of(*tag).expect("a request under the tag").clone();
                        self.by.push((*tag, *by));
                        self.performed.push((*tag, asked));
                    }
                }
                Request::ListTools { tag, server } => self.listings.push((*tag, server.clone())),
                Request::AskKey {
                    tag,
                    file,
                    origin,
                    secret,
                } => self.keys.push((*tag, file.clone(), origin.clone(), secret.clone())),
                Request::KeptSave { seq, .. } if *seq != 0 => self.confirms.push(*seq),
                _ => {}
            }
        }
    }

    /// The page says whether it holds the key the run asked about, the `at`th question.
    pub(crate) fn keyed(&mut self, at: usize, held: bool) {
        let tag = self.keys[at].0;
        let f = self.run.keyed_frame(tag, held).expect("a question out");
        self.carry(&f);
        self.drain();
        self.say_yes();
    }

    pub(crate) fn frames(&mut self, seconds: f64) {
        let until = self.wall + (seconds * 1000.0) as u32;
        while self.wall < until {
            self.wall += 100;
            let f = self.run.display_frame(f64::from(self.wall));
            self.carry(&f);
            self.drain();
            self.say_yes();
        }
    }

    pub(crate) fn drain(&mut self) {
        while self.run.has_more() {
            let f = self.run.continue_frame();
            self.carry(&f);
        }
    }

    pub(crate) fn take(&mut self, job: &RunJob) -> Taken {
        let answer = self.run.take(job, None);
        let taken = answer.taken;
        let f = self.run.show_frame(0);
        self.carry(&f);
        self.say_yes();
        taken
    }

    /// The store answers the read: it holds `documents` (`None`: it could not be read).
    pub(crate) fn loaded(&mut self, documents: Option<&str>) {
        let f = self.run.kept_frame_after(documents.map(str::as_bytes));
        self.carry(&f);
        let f = self.run.show_frame(0);
        self.carry(&f);
        self.say_yes();
    }

    /// Takes the text in a new worker, reads an empty store when it asks, and shows it.
    pub(crate) fn open(&mut self, text: &str) {
        let a = self.run.take(&job(1, text), None);
        assert!(a.report.diags.iter().all(|d| d.severity != 0), "{:?}", a.report.diags);
        let f = self.run.show_frame(0);
        self.carry(&f);
        self.loaded(Some("{}"));
    }

    pub(crate) fn confirm(&mut self, outcome: Result<(), &str>) {
        for seq in std::mem::take(&mut self.confirms) {
            let f = self.run.kept_saved_frame(seq, outcome);
            self.carry(&f);
        }
        self.drain();
        self.say_yes();
    }

    pub(crate) fn answer(&mut self, at: usize, outcome: Outcome) {
        let tag = self.performed[at].0;
        let f = self.run.effect_answered(tag, outcome);
        self.carry(&f);
        self.drain();
    }

    /// Presses *Run anyway* on the card.
    pub(crate) fn approve(&mut self) {
        let node = self.run.pane_node(PaneAct::RunAnyway).expect("the card");
        let f = self
            .run
            .event_frame(&super::session_run_host::click(node))
            .expect("the pane");
        self.carry(&f);
        let f = self.run.show_frame(0);
        self.carry(&f);
        self.drain();
    }

    /// The watchdog: a new worker takes the editor core's recovery job, its text `text` if the editor's differs.
    pub(crate) fn lose(&mut self, text: &str) {
        self.recover_with(text, None);
    }

    /// `lose`, with the Program the person chose.
    pub(crate) fn lose_chosen(&mut self, text: &str, program: &str) {
        self.recover_with(text, Some(program.to_owned()));
    }

    fn recover_with(&mut self, text: &str, program: Option<String>) {
        let f = self.core.run_lost(0.0).expect("a recovery");
        let bytes = f
            .requests
            .iter()
            .find_map(|r| match r {
                Request::Run { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .expect("a job");
        let mut recovery = RunJob::decode(&bytes).expect("a job");
        recovery.name = "app.bench".into();
        recovery.text = text.into();
        recovery.step = 9;
        recovery.base_step = 9;
        recovery.program = program.or(recovery.program);
        self.run = (self.make)(&self.denied);
        self.confirms.clear();
        let taken = self.take(&recovery);
        assert_eq!(taken, Taken::Recovered);
        self.drain();
    }

    pub(crate) fn said(&self) -> String {
        let state = self.run.live().expect("a run").state_json();
        state.get("said").and_then(|v| v.as_str()).expect("said").to_owned()
    }

    pub(crate) fn tags(&self) -> Vec<String> {
        self.performed.iter().map(|(_, a)| field(a, "tag")).collect()
    }

    pub(crate) fn origins(&self) -> Vec<String> {
        self.performed
            .iter()
            .map(|(_, a)| {
                let origin = a.request.get("to").and_then(|t| t.get("origin"));
                origin.and_then(|o| o.as_str()).unwrap_or("").to_owned()
            })
            .collect()
    }
}

pub(crate) fn field(a: &Asked, name: &str) -> String {
    a.request.get(name).and_then(|v| v.as_str()).unwrap_or("").to_owned()
}

pub(crate) fn done() -> Outcome {
    Outcome::fetched(200, Vec::new(), Vec::new())
}

pub(crate) fn count(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

/// A POST at the run's start, on a demand clock.
pub(crate) const STARTED: &str = "bench 1
use host { Endpoint, Fetch, Fetched, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: \"https://a.example\")

record State { said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, s: [Started max 1], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for x in s {
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"start\"))
    }
    for a in got {
      match a {
        .done(request, response) => st.said = st.said + \"|done\"
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

/// Every tag was performed once, and the state holds one outcome for each of those lost.
#[track_caller]
pub(crate) fn once_each(p: &Page) {
    let mut tags = p.tags();
    let n = tags.len();
    tags.sort();
    tags.dedup();
    assert_eq!(tags.len(), n, "performed twice: {:?}", p.tags());
}

/// The job the editor core sends once `text` (`None`: what it holds) settles, at `now`.
pub(crate) fn settled(core: &mut Session, text: Option<&str>, now: f64) -> RunJob {
    if let Some(text) = text {
        let units: Vec<u16> = text.encode_utf16().collect();
        core.replace_text(&units, 0, now);
    }
    for step in 1..50 {
        if let Some(f) = core.tick(now + f64::from(step) * 100.0) {
            for r in &f.requests {
                if let Request::Run { bytes, .. } = r {
                    return RunJob::decode(bytes).expect("a job");
                }
            }
        }
    }
    panic!("no job");
}

/// A page whose editor core made the job for `first`, run.
pub(crate) fn opened(first: &str) -> Page {
    let mut p = Page::new();
    let units: Vec<u16> = first.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p
}

impl Page {
    /// The run worker trapped or stopped: thrown away, the editor core told (web/boot.js `runReplaced`).
    pub(crate) fn trap(&mut self) {
        self.replaced += 1;
        self.core.run_replaced();
        self.run = (self.make)(&self.denied);
        self.confirms.clear();
    }

    /// The runner drops `queued`, a job made before the worker was thrown away (web/test/runner.test.mjs has the
    /// runner's side), and tells the editor core, whose job made again the fresh worker takes.
    pub(crate) fn remake(&mut self, queued: &RunJob) -> Taken {
        let f = self
            .core
            .run_dropped(queued.job, self.replaced, 0.0)
            .expect("made again");
        let job = f
            .requests
            .iter()
            .find_map(|r| match r {
                Request::Run { bytes, worker, .. } => {
                    assert_eq!(*worker, self.replaced, "a job for the worker in force");
                    Some(RunJob::decode(bytes).expect("a job"))
                }
                _ => None,
            })
            .expect("a job");
        let taken = self.take(&job);
        self.drain();
        taken
    }

    /// The editor's text becomes `text`, settles and is run.
    pub(crate) fn edit(&mut self, text: &str, now: f64) -> Taken {
        let j = settled(&mut self.core, Some(text), now);
        let taken = self.take(&j);
        self.drain();
        taken
    }
}
