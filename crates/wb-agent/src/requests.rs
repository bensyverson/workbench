//! A request from the person, from its asking to its end, as state a page draws. One at a time, each on its own of the
//! workbench open when it was made; the next replaces what is shown, its undo with it. It makes no call: the page runs
//! `sample`, and tells this what happens.

use crate::failure::{FailureAct, GONE, failure_of};
use crate::ledger::Ledger;

/// Where a request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Running,
    Done,
    Stopped,
    Failed,
}

/// What one tool call did, as a page shows it: `applied` is the history steps the call added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub code: String,
    pub result: String,
    pub error: bool,
    pub applied: u32,
}

/// How `sample` ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Answered {
        text: String,
        truncated: bool,
    },
    /// The page could not send the request at all (no prompt could be made): what went wrong.
    Unsent(String),
    /// A rejection: its `code`, `reason` and `text`, as `sample` gave them.
    Failed {
        code: Option<String>,
        reason: Option<String>,
        text: Option<String>,
    },
}

/// What a request looks like to a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestView {
    pub id: u32,
    pub words: String,
    pub phase: Phase,
    pub steps: Vec<Step>,
    pub answer: String,
    pub truncated: bool,
    pub notice: Option<String>,
    pub applied: u32,
    pub undoing: bool,
    pub undone: bool,
    pub undo_why: Option<String>,
    pub can_undo: bool,
}

/// What a page draws. `shown`: there is to be a panel at all. `gone`: the feature was taken away, so nothing can be
/// asked; the panel is then shown only for a request that changed the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub shown: bool,
    pub gone: bool,
    pub can_ask: bool,
    pub request: Option<RequestView>,
}

/// What `finish` leaves for the caller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finished {
    /// The words of a page bug, for its log.
    pub log: Option<String>,
}

struct Current {
    view: RequestView,
    ledger: Ledger,
    /// A stop was asked: no call is answered once it is.
    stopping: bool,
}

/// The agent's requests.
#[derive(Default)]
pub struct Requests {
    enabled: bool,
    file_open: bool,
    loading: bool,
    /// The platform said this view has no feature: for good.
    hidden: bool,
    asks: u32,
    current: Option<Current>,
}

impl Requests {
    /// `sample` resolved and takes tools: there is something to ask with.
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    /// Whether `sample` takes tools.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// A workbench file is open, which a preset is not.
    pub fn set_file_open(&mut self, open: bool) {
        self.file_open = open;
    }

    /// A workbench is loading.
    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    fn busy(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|c| c.view.phase == Phase::Running || c.view.undoing)
    }

    fn can_undo(v: &RequestView) -> bool {
        v.applied > 0 && !v.undone && !v.undoing && v.phase != Phase::Running
    }

    pub fn state(&self) -> State {
        // what the request changed is not left without its word and its Undo
        let kept = !self.hidden || self.current.as_ref().is_some_and(|c| c.view.applied > 0);
        let shown = self.enabled && kept && self.file_open;
        State {
            shown,
            gone: self.hidden,
            can_ask: shown && !self.hidden && !self.loading && !self.busy(),
            request: self.current.as_ref().filter(|_| kept).map(|c| {
                let mut v = c.view.clone();
                v.can_undo = Self::can_undo(&v);
                v
            }),
        }
    }

    /// Starts a request, or `None` (nothing started) while another runs, a workbench loads, the feature is gone or the
    /// words are empty. The id names it in everything that follows.
    pub fn begin(&mut self, words: &str) -> Option<u32> {
        let words = words.trim();
        if words.is_empty() || !self.state().can_ask {
            return None;
        }
        self.asks += 1;
        self.current = Some(Current {
            view: RequestView {
                id: self.asks,
                words: words.to_string(),
                phase: Phase::Running,
                steps: Vec::new(),
                answer: String::new(),
                truncated: false,
                notice: None,
                applied: 0,
                undoing: false,
                undone: false,
                undo_why: None,
                can_undo: false,
            },
            ledger: Ledger::default(),
            stopping: false,
        });
        Some(self.asks)
    }

    fn live(&mut self, id: u32) -> Option<&mut Current> {
        self.current.as_mut().filter(|c| c.view.id == id)
    }

    /// Whether a tool call of request `id` may be answered: it is the one in front, running, and not stopped.
    pub fn accepts_calls(&self, id: u32) -> bool {
        self.current
            .as_ref()
            .is_some_and(|c| c.view.id == id && c.view.phase == Phase::Running && !c.stopping)
    }

    /// The request's ledger of the history steps its writes made.
    pub fn ledger(&mut self, id: u32) -> Option<&mut Ledger> {
        self.live(id).map(|c| &mut c.ledger)
    }

    /// The answer so far, while the request runs.
    pub fn text(&mut self, id: u32, text: &str) {
        if let Some(c) = self.live(id).filter(|c| c.view.phase == Phase::Running) {
            c.view.answer = text.to_string();
        }
    }

    /// One call ended.
    pub fn step(&mut self, id: u32, step: Step) {
        if let Some(c) = self.live(id) {
            c.view.applied += step.applied;
            c.view.steps.push(step);
        }
    }

    /// Asks the running request to stop: the id whose `sample` call the page aborts. No call is answered after it.
    pub fn stop(&mut self) -> Option<u32> {
        let c = self.current.as_mut().filter(|c| c.view.phase == Phase::Running)?;
        c.stopping = true;
        Some(c.view.id)
    }

    /// Another workbench was opened (or the same again): the request is dropped. The id of one that ran, for the page
    /// to abort.
    pub fn opened(&mut self) -> Option<u32> {
        let running = self
            .current
            .as_ref()
            .filter(|c| c.view.phase == Phase::Running)
            .map(|c| c.view.id);
        self.current = None;
        running
    }

    /// `sample` ended. A request already dropped is not heard.
    pub fn finish(&mut self, id: u32, done: Done) -> Finished {
        let mut finished = Finished::default();
        let mut take_away = false;
        let Some(c) = self.live(id) else { return finished };
        match done {
            Done::Answered { text, truncated } => {
                c.view.phase = Phase::Done;
                c.view.answer = text;
                c.view.truncated = truncated;
            }
            Done::Unsent(why) => {
                c.view.phase = Phase::Failed;
                c.view.notice = Some(format!("The request could not be sent: {why}"));
            }
            Done::Failed { code, reason, text } => {
                let f = failure_of(code.as_deref(), reason.as_deref(), text.as_deref());
                // a Stop the person asked for ends in whatever error the host gives an aborted call; only a `Tell` is
                // read as that, a Hide or a Bug still says what it is
                let f = if c.stopping && f.act == FailureAct::Tell {
                    failure_of(Some("cancelled"), None, text.as_deref())
                } else {
                    f
                };
                take_away = f.act == FailureAct::Hide;
                if f.act == FailureAct::Bug {
                    finished.log = Some(format!("sample: {}", f.code));
                }
                c.view.phase = if f.act == FailureAct::Silent {
                    Phase::Stopped
                } else {
                    Phase::Failed
                };
                c.view.answer = f.text;
                c.view.notice = f.notice;
                if take_away && c.view.applied > 0 {
                    c.view.notice = Some(GONE.to_string());
                }
            }
        }
        if take_away {
            self.hidden = true;
        }
        finished
    }

    /// An undo of the request begins: the id to plan and end it by, or `None` when there is nothing to undo.
    pub fn undo_begin(&mut self) -> Option<u32> {
        let c = self.current.as_mut().filter(|c| Self::can_undo(&c.view))?;
        c.view.undoing = true;
        c.view.undo_why = None;
        Some(c.view.id)
    }

    /// The undo ended: `Ok`, or why it was refused.
    pub fn undo_end(&mut self, id: u32, result: Result<(), String>) {
        if let Some(c) = self.live(id) {
            c.view.undoing = false;
            match result {
                Ok(()) => c.view.undone = true,
                Err(why) => c.view.undo_why = Some(why),
            }
        }
    }
}
