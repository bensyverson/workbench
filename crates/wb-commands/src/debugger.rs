//! The debugger's library: one call run on the IR interpreter with a recording tracer, its steps kept (the function,
//! the span and the source it covers, line and column, kind, the value shown, the call depth), up to a stated cap.
//! `wb bench trace` prints them; the page's Debugger pane (wb-core) steps through them. The pixel entry is
//! `bench_gpu::trace_pixel`, the same tracer over a lifted shader function.
//!
//! The interpreter is the reference engine every other engine is held to, so stepping it explains a run on any engine
//! (a hook the session runs compiled is re-run here from the same state and gives the same values; a `step` is the run's
//! next instant: the state in force with the ports that instant would pass, built on copies, so the run is untouched). Only branches
//! that ran have steps.

use bench_check::Checked;
use bench_ir::Program;
use bench_ir::interp::{Event, Interp, NodeRef, Tracer};
use bench_rt::{Budget, Engine, Outcome, RunError, Val};
use wb_base::OffsetMap;

/// How many steps a trace keeps before it is cut: a loop could run for the whole budget.
pub const MAX_STEPS: usize = 20_000;

/// The most steps and cells a stepped call may use. A run worker traces a pick on every settle, and the trace keeps
/// only `MAX_STEPS`, so a loop that never ends is cut here (about 0.1 s native release) rather than at the default
/// 10M steps (1 s native, near the watchdog in a page).
pub const DEBUG_BUDGET: Budget = Budget {
    steps: 1_000_000,
    depth: 372,
    cells: 1_000_000,
};

/// The budget a stepped call runs with: [`DEBUG_BUDGET`], and no larger than the run's own where the call is a hook of a
/// run (so the Debugger never runs a hook longer than the run allows it).
pub fn debug_budget(run: Option<Budget>) -> Budget {
    match run {
        None => DEBUG_BUDGET,
        Some(b) => Budget {
            steps: b.steps.min(DEBUG_BUDGET.steps),
            depth: b.depth.min(DEBUG_BUDGET.depth),
            cells: b.cells.min(DEBUG_BUDGET.cells),
        },
    }
}

/// A node's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Expr,
    Stmt,
}

impl StepKind {
    pub fn word(self) -> &'static str {
        match self {
            StepKind::Expr => "expr",
            StepKind::Stmt => "stmt",
        }
    }
}

/// One node the interpreter ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The function it ran in, by name.
    pub func: String,
    /// The file the span names (an index of the checked program's file table) and its byte range there.
    pub file: u32,
    pub start: usize,
    pub end: usize,
    /// The source the span covers; empty when the file's text is not at hand.
    pub text: String,
    /// One-based line and column of the span's start; 0 when the file's text is not at hand.
    pub line: usize,
    pub column: usize,
    pub kind: StepKind,
    /// What an expression computed or a `return` gave, shown by its type; none for other statements.
    pub value: Option<String>,
    /// The locals it read or wrote, by name, with their values then.
    pub locals: Vec<(String, String)>,
    /// Calls deep: 1 for the traced call's own body.
    pub depth: usize,
}

/// How a traced call ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// The value, shown.
    Value(String),
    /// A declared failure's payload, shown.
    Failed(String),
    /// A trap.
    Trap(bench_rt::Trap),
}

/// One traced call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    pub steps: Vec<Step>,
    /// The count the trace keeps at most.
    pub cap: usize,
    /// How many nodes ran in all (a count past the cap is still counted).
    pub total: usize,
    pub end: End,
    /// The budget the call ran with: a trap of a budget kind says which one cut it.
    pub budget: Budget,
}

impl Trace {
    /// Whether steps were dropped for the cap.
    pub fn truncated(&self) -> bool {
        self.total > self.steps.len()
    }
}

struct Recorder<'p> {
    prog: &'p Program,
    cap: usize,
    total: usize,
    steps: Vec<Step>,
}

impl Tracer for Recorder<'_> {
    fn node(&mut self, e: &Event<'_>) {
        // a core library body or a helper lowering made has no source of its own: its steps would all name the call site
        let Some(f) = self.prog.funcs.get(e.func.index()).filter(|f| f.counted) else {
            return;
        };
        self.total += 1;
        if self.steps.len() >= self.cap {
            return;
        }
        self.steps.push(Step {
            func: f.name.clone(),
            file: e.span.file.0,
            start: e.span.range.start,
            end: e.span.range.end,
            text: String::new(),
            line: 0,
            column: 0,
            kind: match e.node {
                NodeRef::Expr(_) => StepKind::Expr,
                NodeRef::Stmt(_) => StepKind::Stmt,
            },
            value: e.value.map(Val::show),
            locals: e
                .touched
                .iter()
                .map(|(l, v)| (f.local(*l).map_or("?".to_string(), |l| l.name.clone()), v.show()))
                .collect(),
            depth: e.depth,
        });
    }
}

/// Runs `entry` of `prog` on the IR interpreter with `args`, keeping at most `cap` steps. `text_of` gives the source of
/// a file by its table index, for each step's text, line and column.
pub fn trace_ir(
    prog: &Program,
    checked: Option<&Checked>,
    entry: &str,
    args: Vec<Val>,
    budget: Budget,
    cap: usize,
    text_of: &dyn Fn(u32) -> Option<String>,
) -> Result<Trace, String> {
    let rec = Recorder {
        prog,
        cap,
        total: 0,
        steps: Vec::new(),
    };
    let mut it = Interp::with_tracer(prog, rec).map_err(|e| format!("the IR interpreter could not start: {e:?}"))?;
    if let Some(c) = checked {
        it = it.with_checked(c);
    }
    let ran = it.execute(entry, args, budget).result;
    let rec = it.into_tracer();
    let end = match ran {
        Ok(Outcome::Value(v)) => End::Value(v.show()),
        Ok(Outcome::Failed(v)) => End::Failed(v.show()),
        Err(RunError::Trap(t)) => End::Trap(t),
        Err(e) => return Err(format!("the run did not finish: {e:?}")),
    };
    let mut steps = rec.steps;
    place(&mut steps, text_of);
    Ok(Trace {
        steps,
        cap,
        total: rec.total,
        end,
        budget,
    })
}

/// One call of a checked program's function: lowers it and what it reaches, then [`trace_ir`]. A form the lowering
/// does not lower yet is the error.
pub fn trace_call(
    c: &Checked,
    func: &str,
    args: Vec<Val>,
    budget: Budget,
    cap: usize,
    text_of: &dyn Fn(u32) -> Option<String>,
) -> Result<Trace, String> {
    let prog = bench_ir::lower(c, &[func]).map_err(|e| e.to_string())?;
    if let Some(f) = bench_ir::verify(&prog).first() {
        return Err(format!("the lowered program fails its own verifier ({f})"));
    }
    trace_ir(&prog, Some(c), func, args, budget, cap, text_of)
}

/// Fills each step's source text, line and column from its file's text.
fn place(steps: &mut [Step], text_of: &dyn Fn(u32) -> Option<String>) {
    let mut files: Vec<(u32, Option<(String, OffsetMap)>)> = Vec::new();
    for s in steps {
        let at = match files.iter().position(|(f, _)| *f == s.file) {
            Some(i) => i,
            None => {
                let t = text_of(s.file).map(|t| {
                    let m = OffsetMap::new(&t);
                    (t, m)
                });
                files.push((s.file, t));
                files.len() - 1
            }
        };
        let Some((text, map)) = &files[at].1 else { continue };
        s.text = text.get(s.start..s.end).unwrap_or("").to_string();
        if let Some(p) = map.position(s.start) {
            s.line = p.line as usize;
            s.column = p.column as usize + 1;
        }
    }
}
