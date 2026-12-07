//! The Debugger pane's model: one traced call (the steps [`wb_commands::debugger`] records), the step in force, and what
//! moves it (Prev, Next, the slider, the arrow keys, a click on a row or a line group). The trace never crosses the
//! boundary: the page gets this pane's patches ([`Debugger::render`], `debugger_view.rs`) and the mark request of the
//! current step's span, which the editor core ignores when its text no longer hashes to `hash`.
//!
//! The pane holds a trace, not a run: the run worker makes the trace (a function with no parameters through
//! [`Debugger::trace_function`]; a hook at the current instant or a view's render the same way from the state in force,
//! through [`wb_commands::debugger::trace_ir`]) and hands it to [`Debugger::set_trace`].

use wb_abi::Request;
use wb_base::OffsetMap;
use wb_commands::debugger::{MAX_STEPS, Step, Trace, debug_budget, trace_call, trace_call_from};

/// The dock pane's id: in the run worker's range with the view panes (`1 << 30` and up), below the ones a view's name
/// hashes to.
pub const PANE_ID: u32 = (1 << 30) - 1;

/// The text of one file a trace's spans name, by its table index.
#[derive(Clone, Debug)]
pub struct FileText {
    pub index: u32,
    pub path: String,
    pub text: String,
}

/// The texts a checked program's spans name: each file by its table index, as it was checked.
pub fn file_texts(c: &bench_check::Checked) -> Vec<FileText> {
    c.files
        .iter()
        .enumerate()
        .map(|(i, f)| FileText {
            index: i as u32,
            path: f.path.clone(),
            text: f.text.clone(),
        })
        .collect()
}

/// What the person picked to step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// A function with no parameters, as the picker lists them.
    Function(String),
    /// A hook of the Program re-run at the current instant from the state in force.
    Hook(String),
    /// A view's render.
    View(String),
}

impl Call {
    pub fn label(&self) -> String {
        match self {
            Call::Function(n) => n.clone(),
            Call::Hook(n) => format!("hook {n}"),
            Call::View(n) => format!("view {n}"),
        }
    }
}

/// What the next [`Debugger::draw`] has to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Draw {
    #[default]
    Nothing,
    /// The step moved: the body and the controls' state.
    Body,
    /// The calls, the trace or the failure changed: the whole pane.
    Whole,
}

impl Draw {
    fn and(self, other: Draw) -> Draw {
        match (self, other) {
            (Draw::Whole, _) | (_, Draw::Whole) => Draw::Whole,
            (Draw::Body, _) | (_, Draw::Body) => Draw::Body,
            _ => Draw::Nothing,
        }
    }
}

/// The pane's state.
pub struct Debugger {
    pub(crate) calls: Vec<Call>,
    pub(crate) chosen: Option<usize>,
    pub(crate) trace: Option<Trace>,
    pub(crate) failure: Option<String>,
    /// Zero-based index of the step in force.
    pub(crate) at: usize,
    pub(crate) files: Vec<FileText>,
    /// The function (an index of the trace's `funcs`) the call jumps walk, when one was chosen; else the step in force's.
    pub(crate) jump: Option<usize>,
    pub(crate) ids: crate::debugger_view::Ids,
    pub(crate) pending: Draw,
    /// Nothing has been drawn yet: the first settled text's calls draw the pane even when they are none.
    pub(crate) undrawn: bool,
}

impl Default for Debugger {
    fn default() -> Debugger {
        Debugger {
            calls: Vec::new(),
            chosen: None,
            trace: None,
            failure: None,
            at: 0,
            files: Vec::new(),
            jump: None,
            ids: crate::debugger_view::Ids::default(),
            pending: Draw::Nothing,
            undrawn: true,
        }
    }
}

/// What an input asks the run worker to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reaction {
    /// Nothing moved.
    None,
    /// The pane changed: draw it again, and send the mark.
    Moved,
    /// Another call was picked: the run worker traces it and calls `set_trace`.
    Trace(Call),
    /// The step asked for is outside the window the trace holds: the run worker traces `call` again from there
    /// ([`Debugger::window_start`], then `trace_function_at` or the hook's) and the pane lands on step `at`.
    Window { call: Call, at: usize },
}

/// Steps of a window kept before the step it was made for, a quarter of the window: stepping on is the common way, and
/// the steps just before the one in force stay at hand for Prev.
const WINDOW_BEFORE: usize = MAX_STEPS / 4;

impl Debugger {
    pub fn new() -> Debugger {
        Debugger::default()
    }

    /// The calls the picker offers, in order; the choice stays when the call is still there.
    pub fn set_calls(&mut self, calls: Vec<Call>) {
        let was = self.chosen.and_then(|i| self.calls.get(i)).cloned();
        self.chosen = was.and_then(|w| calls.iter().position(|c| *c == w));
        if self.calls != calls || self.undrawn {
            self.calls = calls;
            self.pending = Draw::Whole;
        }
    }

    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    pub fn chosen(&self) -> Option<&Call> {
        self.chosen.and_then(|i| self.calls.get(i))
    }

    /// Shows `trace` of the chosen call, at its first step; `files` are the texts its spans name.
    pub fn set_trace(&mut self, trace: Trace, files: Vec<FileText>) {
        self.trace = Some(trace);
        self.files = files;
        self.failure = None;
        self.at = 0;
        self.jump = None;
        self.pending = Draw::Whole;
    }

    /// Shows `trace`, a window of the chosen call made for step `at`, and lands on `at`. The same call run again gives
    /// the same steps, so a trace of the same length leaves the picker and the slider standing (only the body is drawn);
    /// one that is not the same (a hook whose instant moved on) is shown from its first step, as a pick is.
    pub fn set_window(&mut self, trace: Trace, files: Vec<FileText>, at: usize) {
        let same = self
            .trace
            .as_ref()
            .is_some_and(|t| t.total == trace.total && t.funcs == trace.funcs && t.end == trace.end);
        if !same || !trace.holds(at) {
            // the window may begin after step 0, so "the first step" is the first one it holds
            let first = trace.first;
            self.set_trace(trace, files);
            self.at = first;
            return;
        }
        self.trace = Some(trace);
        self.files = files;
        self.at = at;
        self.pending = self.pending.and(Draw::Body);
    }

    /// The first step of the window to trace for step `at`.
    pub fn window_start(at: usize) -> usize {
        at.saturating_sub(WINDOW_BEFORE)
    }

    /// Says the call could not be traced.
    pub fn set_failure(&mut self, why: String) {
        self.trace = None;
        self.failure = Some(why);
        self.at = 0;
        self.pending = Draw::Whole;
    }

    /// Traces a function of `checked` that takes no parameters (the picker's) and shows it.
    pub fn trace_function(&mut self, checked: &bench_check::Checked, func: &str, files: Vec<FileText>) {
        let text_of = |f: u32| files.iter().find(|t| t.index == f).map(|t| t.text.clone());
        match trace_call(checked, func, Vec::new(), debug_budget(None), MAX_STEPS, &text_of) {
            Ok(t) => self.set_trace(t, files),
            Err(why) => self.set_failure(why),
        }
    }

    /// [`Self::trace_function`] again, as a window made for step `at` (the interpreter runs the call from its start).
    pub fn trace_function_at(&mut self, checked: &bench_check::Checked, func: &str, files: Vec<FileText>, at: usize) {
        let text_of = |f: u32| files.iter().find(|t| t.index == f).map(|t| t.text.clone());
        let from = Debugger::window_start(at);
        match trace_call_from(checked, func, Vec::new(), debug_budget(None), from, MAX_STEPS, &text_of) {
            Ok(t) => self.set_window(t, files, at),
            Err(why) => self.set_failure(why),
        }
    }

    pub fn trace(&self) -> Option<&Trace> {
        self.trace.as_ref()
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// The step in force.
    pub fn current(&self) -> Option<&Step> {
        self.trace.as_ref().and_then(|t| t.step(self.at))
    }

    /// Its zero-based index.
    pub fn position(&self) -> usize {
        self.at
    }

    /// How many steps the call ran, held or not: what the slider spans.
    pub(crate) fn len(&self) -> usize {
        self.trace.as_ref().map_or(0, |t| t.total)
    }

    pub fn back(&mut self) -> Reaction {
        self.go(self.at.saturating_sub(1))
    }

    pub fn forward(&mut self) -> Reaction {
        self.go(self.at + 1)
    }

    /// Moves to step `i` (clamped to the last); `None` when there is no trace or it is already there. A step the window
    /// held does not have is [`Reaction::Window`]: the pane stays where it was until the trace from there lands.
    pub fn go(&mut self, i: usize) -> Reaction {
        let to = i.min(self.len().saturating_sub(1));
        if self.len() == 0 || to == self.at {
            return Reaction::None;
        }
        if !self.trace.as_ref().is_some_and(|t| t.holds(to)) {
            return match self.chosen() {
                Some(call) => Reaction::Window {
                    call: call.clone(),
                    at: to,
                },
                None => Reaction::None,
            };
        }
        self.at = to;
        self.pending = self.pending.and(Draw::Body);
        Reaction::Moved
    }

    /// The function the call jumps walk: the one chosen from the jump picker, else the one the step in force is in.
    fn jump_func(&self) -> Option<usize> {
        let t = self.trace.as_ref()?;
        self.jump.filter(|&f| f < t.funcs.len()).or_else(|| {
            let name = &t.step(self.at)?.func;
            t.funcs.iter().position(|f| f.name == *name)
        })
    }

    /// The next call of the function after the step in force (it begins on a later step).
    pub fn next_call(&mut self) -> Reaction {
        let to = self.jump_func().and_then(|f| {
            let at = &self.trace.as_ref()?.funcs[f].at;
            at.iter().copied().find(|&s| s > self.at)
        });
        to.map_or(Reaction::None, |s| self.go(s))
    }

    /// The last call of the function that began before the step in force: its own call's start when inside one.
    pub fn prev_call(&mut self) -> Reaction {
        let to = self.jump_func().and_then(|f| {
            let at = &self.trace.as_ref()?.funcs[f].at;
            at.iter().copied().rev().find(|&s| s < self.at)
        });
        to.map_or(Reaction::None, |s| self.go(s))
    }

    /// A pick from the jump picker: function `f` of the trace's `funcs` becomes the one the jumps walk, and the step moves
    /// to its first call at or after the step in force, or its first when it has none after.
    pub fn jump_to(&mut self, f: usize) -> Reaction {
        let Some(calls) = self.trace.as_ref().and_then(|t| t.funcs.get(f)).map(|c| c.at.clone()) else {
            return Reaction::None;
        };
        self.jump = Some(f);
        let to = calls
            .iter()
            .copied()
            .find(|&s| s >= self.at)
            .or_else(|| calls.first().copied());
        to.map_or(Reaction::None, |s| self.go(s))
    }

    /// An arrow key: left and up step back, right and down step on, Home and End go to the ends. The names are
    /// `KeyboardEvent.code`'s.
    pub fn key(&mut self, code: &str) -> Reaction {
        match code {
            "ArrowLeft" | "ArrowUp" => self.back(),
            "ArrowRight" | "ArrowDown" => self.forward(),
            "Home" => self.go(0),
            "End" => self.go(usize::MAX),
            _ => Reaction::None,
        }
    }

    /// A pick from the call picker.
    pub fn pick(&mut self, index: usize) -> Reaction {
        match self.calls.get(index) {
            Some(c) => {
                self.chosen = Some(index);
                Reaction::Trace(c.clone())
            }
            None => Reaction::None,
        }
    }

    /// The editor's mark for the current step: the span's range in UTF-16 units of its file's text, and the hash of that
    /// text. The editor core drops it when its own text hashes to something else. `None` with no step, or a span whose
    /// file's text is not held.
    pub fn mark(&self) -> Option<Request> {
        let s = self.current()?;
        let f = self.files.iter().find(|f| f.index == s.file)?;
        let map = OffsetMap::new(&f.text);
        Some(Request::Mark {
            file: f.path.clone(),
            start: map.utf16(s.start)? as u32,
            end: map.utf16(s.end)? as u32,
            hash: wb_abi::text_hash(f.text.encode_utf16()),
        })
    }
}
