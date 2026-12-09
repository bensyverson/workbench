//! The in-page agent in the session (leaf `KaGZWY`): the Ask view, one request at a time, the tool's calls and the undo of a
//! request. The decisions are `wb-agent`'s; this holds the open workbench the verbs act on and the history the writes land
//! in, and answers the page's calls with frames. The page runs `claude.use("sample")`: it is told by a `Sample` request and
//! answers with `agent_text`, `agent_tool`, `agent_done` and `agent_failed`.

use super::agent_kind::file_kind;
use super::agent_view::AskView;
use super::agent_world::{SessionWorld, Writes, plan};
use super::{Session, net_edit};
use crate::sources::sources_of;
use crate::texts::{Role, Texts};
use wb_abi::schema::event;
use wb_abi::{Event, Frame, Request};
use wb_agent::{Done, PackageText, PromptInput, State, Step, build_prompt, run_input, tool_json};

/// How a workbench file is written: the language and the workbench file's rules, as the page's docs hold them.
const GUIDE: &str = concat!(
    include_str!("../../../../kit/bench/LANGUAGE.md"),
    "\n\n",
    include_str!("../../../../kit/bench/WORKBENCH.md"),
);

/// The agent's state in a session.
#[derive(Default)]
pub struct Agent {
    pub requests: wb_agent::Requests,
    view: AskView,
    /// What the person has typed in the box, and how many requests it has sent (each empties the box).
    draft: String,
    sent: u32,
    /// Words a book's `ask` link put in the box (it does not send them); the box takes them when this changes.
    fill: String,
    writes: Writes,
}

impl Agent {
    pub fn id_of(&self, key: &str) -> Option<u32> {
        self.view.id_of(key)
    }
}

/// The packages' text files a prompt holds: Bench sources and manifests, in the picker's order.
fn package_texts(texts: &Texts) -> Vec<PackageText> {
    let mut out: Vec<PackageText> = Vec::new();
    for i in 0..texts.len() {
        let Some(t) = texts.get(i) else { continue };
        let (Some(label), true) = (&t.package, t.role == Role::Manifest || t.path.ends_with(".bench")) else {
            continue;
        };
        let at = out.iter().position(|p| &p.label == label).unwrap_or_else(|| {
            out.push(PackageText {
                label: label.clone(),
                files: Vec::new(),
            });
            out.len() - 1
        });
        out[at].files.push((t.path.clone(), t.model.text.clone()));
    }
    out
}

impl Session {
    /// `sample` resolved and takes tools (`true`), or is not there (`false`): the Ask view appears, or goes.
    pub fn agent_enable(&mut self, on: bool, now: f64) -> Frame {
        let was = self.agent.requests.enabled();
        self.agent.requests.set_enabled(on);
        if was != on {
            self.place_panes();
        }
        self.frame(now, None)
    }

    /// What the page draws of the agent now.
    pub fn agent_state(&self) -> State {
        self.agent.requests.state()
    }

    /// Brings the agent's state and view up to the session's: whether a workbench file is open, and what the view shows.
    pub(super) fn sync_agent(&mut self) {
        let open = self.texts.entry().is_some_and(|e| e.read_only.is_none());
        self.agent.requests.set_file_open(open);
        let state = self.agent.requests.state();
        let patches = self.agent.view.show(&state, self.agent.sent, &self.agent.fill);
        self.nodes.patches.extend(patches);
    }

    /// A book's `ask` link: `words` go in the Ask box for the person to read, change and send. Nothing is asked.
    pub(super) fn agent_prefill(&mut self, words: &str) {
        self.agent.draft = words.to_owned();
        self.agent.fill = words.to_owned();
    }

    /// Another workbench was opened: a request that ran is dropped, and its `sample` call aborted.
    pub(super) fn agent_opened(&mut self) {
        self.agent.writes = Writes::default();
        if let Some(id) = self.agent.requests.opened() {
            self.requests.push(Request::SampleAbort { id });
        }
    }

    /// The person asks for a change in `words`: the page is told to call `sample` with the prompt and the one tool.
    pub fn agent_ask(&mut self, words: &str, now: f64) -> Frame {
        self.sync_agent_open();
        let Some(id) = self.agent.requests.begin(words) else {
            return self.frame(now, None);
        };
        self.agent.writes = Writes::default();
        self.agent.writes.read = self.texts.entry().map(|e| (e.path.clone(), e.model.text.clone()));
        self.agent.draft.clear();
        self.agent.sent += 1;
        let kind = self
            .texts
            .entry()
            .map(|e| file_kind(&e.path, &e.model.text, &sources_of(&self.texts.run_files())))
            .unwrap_or_default();
        let prompt = self
            .texts
            .entry()
            .map(|e| e.model.text.clone())
            .ok_or_else(|| "no workbench file is open".to_owned())
            .and_then(|text| {
                let diagnostics: Vec<String> = self
                    .diag
                    .list()
                    .iter()
                    .map(|e| format!("{} {} {}", e.file.clone().unwrap_or_default(), e.code, e.message))
                    .collect();
                build_prompt(&PromptInput {
                    guide: GUIDE,
                    packages: &package_texts(&self.texts),
                    text: &text,
                    diagnostics: &diagnostics,
                    request: words,
                    kind: &kind,
                })
            });
        match prompt {
            Ok(prompt) => self.requests.push(Request::Sample {
                id,
                prompt,
                tool: tool_json(),
            }),
            Err(why) => {
                self.agent.requests.finish(id, Done::Unsent(why));
            }
        }
        self.frame(now, None)
    }

    fn sync_agent_open(&mut self) {
        let open = self.texts.entry().is_some_and(|e| e.read_only.is_none());
        self.agent.requests.set_file_open(open);
    }

    /// The answer so far, while request `id` runs.
    pub fn agent_text(&mut self, id: u32, text: &str, now: f64) -> Frame {
        self.agent.requests.text(id, text);
        self.frame(now, None)
    }

    /// The model called the tool: `input` is its `code`. Answers the frame (the edit the box applies, the view) and the
    /// text to hand back as the tool's result. A call of a request that is over, stopped or dropped writes nothing.
    pub fn agent_tool(&mut self, id: u32, input: &str, now: f64) -> (Frame, String) {
        if !self.agent.requests.accepts_calls(id) {
            let why = "Error: the request is over or was stopped, so the code was not run and nothing was written.";
            return (self.frame(now, None), why.to_owned());
        }
        let (was, before) = (self.texts.shown(), self.text_units());
        let mut world = SessionWorld {
            texts: &mut self.texts,
            requests: &mut self.agent.requests,
            writes: &mut self.agent.writes,
            diag: &self.diag,
            compiler: self.compiler.as_ref(),
            id,
            now,
            added: 0,
        };
        let call = run_input(input, &mut world);
        let applied = world.added;
        self.agent.requests.step(
            id,
            Step {
                code: input.to_owned(),
                result: call.result.clone(),
                error: call.error,
                applied,
            },
        );
        self.edited(now);
        // the shown text moved by the sum of the writes: one change to the box is the net of them
        let edit = (self.texts.shown() == was && was == 0)
            .then(|| net_edit(&before, &self.text_units()))
            .flatten();
        (self.frame(now, edit), call.result)
    }

    /// `sample` ended with an answer.
    pub fn agent_done(&mut self, id: u32, done: Done, now: f64) -> Frame {
        self.agent.requests.finish(id, done);
        self.frame(now, None)
    }

    /// `sample` was rejected with `code`, `reason` and the text it had so far.
    pub fn agent_failed(
        &mut self,
        id: u32,
        code: Option<&str>,
        reason: Option<&str>,
        text: Option<&str>,
        now: f64,
    ) -> Frame {
        let done = Done::Failed {
            code: code.map(str::to_owned),
            reason: reason.map(str::to_owned),
            text: text.map(str::to_owned),
        };
        self.agent_done(id, done, now)
    }

    /// The person stopped the request: its `sample` call is aborted and no call is answered after.
    pub fn agent_stop(&mut self, now: f64) -> Frame {
        if let Some(id) = self.agent.requests.stop() {
            self.requests.push(Request::SampleAbort { id });
        }
        self.frame(now, None)
    }

    /// Takes the request's changes back, when its steps are the newest in the history; says why not otherwise.
    pub fn agent_undo(&mut self, now: f64) -> Frame {
        let Some(id) = self.agent.requests.undo_begin() else {
            return self.frame(now, None);
        };
        let planned = match self.agent.requests.ledger(id) {
            Some(l) => plan(l, &self.texts),
            None => Err("this request is no longer held".to_owned()),
        };
        let (was, before) = (self.texts.shown(), self.text_units());
        let outcome = planned.map(|n| {
            for _ in 0..n {
                self.texts.undo(now);
            }
        });
        self.agent.requests.undo_end(id, outcome);
        self.edited(now);
        let edit = (self.texts.shown() == was)
            .then(|| net_edit(&before, &self.text_units()))
            .flatten();
        self.frame(now, edit)
    }

    /// A click on one of the Ask view's buttons. `None` when the node is none of them.
    pub(super) fn agent_click(&mut self, node: u32, now: f64) -> Option<Frame> {
        let key = self.agent.view.key_at(node)?;
        Some(match key.as_str() {
            "ask" => {
                let words = self.agent.draft.clone();
                self.agent_ask(&words, now)
            }
            "ask_stop" => self.agent_stop(now),
            "ask_undo" => self.agent_undo(now),
            _ => self.frame(now, None),
        })
    }

    /// An input in the Ask view's box (the words so far), or Return in it (`ACTIVATE` with the words: they are asked, as the
    /// Ask button asks them, when it is enabled). `None` when the event is not for the box.
    pub(super) fn agent_input(&mut self, ev: &Event, now: f64) -> Option<Frame> {
        if self.agent.view.key_at(ev.node).as_deref() != Some("ask_words") {
            return None;
        }
        match ev.kind {
            event::INPUT => {
                self.agent.draft.clone_from(&ev.value);
                Some(self.frame(now, None))
            }
            event::ACTIVATE => {
                self.agent.draft.clone_from(&ev.value);
                if !self.agent.requests.state().can_ask {
                    return Some(self.frame(now, None));
                }
                let words = self.agent.draft.clone();
                Some(self.agent_ask(&words, now))
            }
            _ => None,
        }
    }
}
