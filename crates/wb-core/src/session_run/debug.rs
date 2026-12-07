//! The Debugger pane in the run worker's session: the calls it offers (the functions with no parameters, the hooks of the
//! run), the trace of the one picked (on the IR interpreter, whatever engine the run plays on), the pane's patches in its
//! host, its events and keys, and the mark of the current step's span for the editor core. The trace never leaves the
//! worker: the page gets the pane's patches and the mark request.

use super::SessionRun;
use crate::debugger::{Call, Debugger, Reaction, file_texts};
use crate::page::DEBUGGER_HOST;
use crate::sources::sources_of;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event};
use wb_abi::{Event, Patch, Request, RunFile, RunJob};
use wb_run::HookName;

/// The run worker's range slot for this pane (the slots below `live::FIRST_VIEW_SLOT` are the page core's).
pub const SLOT: u32 = 7;

/// What a view's render says when asked to be stepped: the IR lowering has no `ui` entries yet.
pub const VIEW_NOT_STEPPABLE: &str = "A view's render cannot be stepped yet: the IR lowering has no `ui` entries.";

/// The settled text the calls are of.
struct Source {
    name: String,
    text: String,
    files: Vec<RunFile>,
}

/// The pane's state in the session.
#[derive(Default)]
pub(super) struct DebugPane {
    debugger: Debugger,
    source: Option<Source>,
    /// The step in force, or the trace, changed since the editor core was told where to mark.
    mark_due: bool,
    /// The mark last asked of the editor core, so a move that lands on the same step asks nothing more.
    marked: Option<Request>,
}

fn hook_named(word: &str) -> Option<HookName> {
    [HookName::Clock, HookName::Init, HookName::Step, HookName::Text]
        .into_iter()
        .find(|h| h.word() == word)
}

/// The functions of `text` that take no parameters, in the order written (the Run pane's picker lists the same).
fn functions_of(text: &str) -> Vec<String> {
    bench_syntax::parse(text)
        .file
        .decls
        .iter()
        .filter_map(|d| match d {
            bench_syntax::ast::Decl::Fn(f) if f.params.is_empty() => Some(f.head.name.clone()),
            _ => None,
        })
        .collect()
}

impl SessionRun {
    /// The text a settle put in force is what the pane's calls are of: the call list follows it, and a call picked is
    /// traced again on the new text (a trace of an older one would mark spans that moved).
    pub(super) fn debug_settled(&mut self, job: &RunJob) {
        self.debug.source = Some(Source {
            name: job.name.clone(),
            text: job.text.clone(),
            files: job.files.clone(),
        });
        let mut calls: Vec<Call> = functions_of(&job.text).into_iter().map(Call::Function).collect();
        if let Some(live) = &self.live {
            calls.extend(live.hooks().into_iter().map(|h| Call::Hook(h.word().to_string())));
        }
        self.debug.debugger.set_calls(calls);
        if let Some(call) = self.debug.debugger.chosen().cloned() {
            self.debug_trace(&call);
        }
    }

    /// Traces `call` on the text in force and shows it from its first step.
    fn debug_trace(&mut self, call: &Call) {
        self.debug_trace_at(call, None);
    }

    /// Traces `call` on the text in force: from its first step, or as the window made for step `at` (a step the window
    /// held did not reach; the call runs again from its start and keeps the steps around `at`).
    fn debug_trace_at(&mut self, call: &Call, at: Option<usize>) {
        self.debug.mark_due = true;
        // The editor core drops a mark with the first edit and this side is not told, so a trace made again (a settle that
        // undid the edit, a pick again) asks for its mark whether or not it equals the last one asked for.
        self.debug.marked = None;
        let Some(src) = &self.debug.source else {
            self.debug.debugger.set_failure("There is no text to step yet.".into());
            return;
        };
        match call {
            Call::Function(f) => {
                let sources = sources_of(&src.files);
                let c = bench_check::check(&src.name, &src.text, &sources);
                if c.ok() {
                    let files = file_texts(&c);
                    match at {
                        Some(at) => self.debug.debugger.trace_function_at(&c, f, files, at),
                        None => self.debug.debugger.trace_function(&c, f, files),
                    }
                } else {
                    self.debug
                        .debugger
                        .set_failure("The text does not check, so it cannot be stepped.".into());
                }
            }
            Call::Hook(h) => {
                let traced = match (&self.live, hook_named(h)) {
                    (Some(live), Some(hook)) => live.trace_hook_from(hook, at.map_or(0, Debugger::window_start)),
                    (None, _) => Err("There is no run to step a hook of.".to_string()),
                    (_, None) => Err(format!("`{h}` is not a hook.")),
                };
                match traced {
                    Ok((trace, files)) => match at {
                        Some(at) => self.debug.debugger.set_window(trace, files, at),
                        None => self.debug.debugger.set_trace(trace, files),
                    },
                    Err(why) => self.debug.debugger.set_failure(why),
                }
            }
            Call::View(_) => self.debug.debugger.set_failure(VIEW_NOT_STEPPABLE.into()),
        }
    }

    /// What the Debugger pane shows now, drawn in its host (`page::DEBUGGER_HOST`): the patches since it was last drawn.
    pub fn debug_patches(&mut self) -> Vec<Patch> {
        self.debug
            .debugger
            .draw(VIEW_NODE_BASE + SLOT * VIEW_NODE_SPAN, DEBUGGER_HOST)
    }

    /// An event on a node the Debugger pane made, or a key down while it had the focus. `None` when the node is not the pane's.
    pub(super) fn debug_event(&mut self, ev: &Event) -> Option<Vec<Patch>> {
        if !self.debug.debugger.owns(ev.node) {
            return None;
        }
        let reaction = if ev.kind == event::KEY_DOWN {
            self.debug.debugger.key(&ev.value)
        } else {
            self.debug.debugger.event(ev.node, ev.kind, &ev.value)
        };
        match reaction {
            Reaction::None => {}
            Reaction::Moved => self.debug.mark_due = true,
            Reaction::Trace(call) => self.debug_trace(&call),
            Reaction::Window { call, at } => self.debug_trace_at(&call, Some(at)),
        }
        Some(self.debug_patches())
    }

    /// The mark request for the editor core when the step in force changed since it was last sent.
    pub(super) fn take_debug_requests(&mut self) -> Vec<Request> {
        if !std::mem::take(&mut self.debug.mark_due) {
            return Vec::new();
        }
        match self.debug.debugger.mark() {
            Some(m) if self.debug.marked.as_ref() != Some(&m) => {
                self.debug.marked = Some(m.clone());
                vec![m]
            }
            _ => Vec::new(),
        }
    }

    /// The Debugger pane's model, for a test to read.
    pub fn debugger(&self) -> &Debugger {
        &self.debug.debugger
    }

    /// Picks the call at `index` of the picker and traces it, as a person's pick does; the patches that draw it.
    pub fn debug_pick(&mut self, index: usize) -> Vec<Patch> {
        if let Reaction::Trace(call) = self.debug.debugger.pick(index) {
            self.debug_trace(&call);
        }
        self.debug_patches()
    }
}
