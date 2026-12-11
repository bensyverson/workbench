//! Traps and budgets: the only ways a checked program stops (`[guarantee.runs]`), the counters
//! that enforce the budgets, and the `Engine` contract every interpreter meets.

use crate::value::Val;
use bench_check::FileId;
use wb_base::Span;

/// The named traps. `code()` is the stable name a host shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapKind {
    /// An index out of range, or an item taken from an empty list.
    Index,
    /// An integer result that does not fit its type.
    Overflow,
    /// An integer `/` or `%` by zero.
    DivisionByZero,
    /// `int(<x>)` and the like of a value that does not fit or is not whole.
    Conversion,
    /// A push or `+` past a list's `max`.
    Capacity,
    /// An integer `**` with a negative exponent.
    NegativeExponent,
    /// The step budget (loop passes and calls).
    Steps,
    /// The call-depth budget.
    Depth,
    /// The cell budget (list items made).
    Cells,
    /// A `<Name>.Value` written under a name whose type is not the value's (`[decide.value-write]`).
    NameType,
    /// A required field of a builder read before its step was called (`[decide.partial-builder]`).
    Unset,
    /// The run's linear memory ran out: an allocation past the host's memory limit. Raised only by
    /// the engines that run the LIR (its interpreter, compiled wasm, wasmi, C); the tree walker and
    /// the IR interpreter have no memory model.
    Memory,
}

impl TrapKind {
    pub fn code(self) -> &'static str {
        match self {
            TrapKind::Index => "index",
            TrapKind::Overflow => "overflow",
            TrapKind::DivisionByZero => "division-by-zero",
            TrapKind::Conversion => "conversion",
            TrapKind::Capacity => "capacity",
            TrapKind::NegativeExponent => "negative-exponent",
            TrapKind::Steps => "steps",
            TrapKind::Depth => "depth",
            TrapKind::Cells => "cells",
            TrapKind::NameType => "name-type",
            TrapKind::Unset => "unset",
            TrapKind::Memory => "memory",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            TrapKind::Index => "an index is out of range",
            TrapKind::Overflow => "an integer result does not fit its type",
            TrapKind::DivisionByZero => "an integer division by zero",
            TrapKind::Conversion => "a conversion of a value that is not whole or does not fit",
            TrapKind::Capacity => "a list or map grew past its max",
            TrapKind::NegativeExponent => "an integer `**` with a negative exponent",
            TrapKind::Steps => "the step budget ran out",
            TrapKind::Depth => "calls nested past the depth budget",
            TrapKind::Cells => "the cell budget ran out",
            TrapKind::NameType => "a value written under a name of another type",
            TrapKind::Unset => "a required field was read before its step was called",
            TrapKind::Memory => "the run's memory ran out: it reached the host's memory limit",
        }
    }
}

/// A trap: its kind, the span of the expression or statement that stopped, in `file`, and the
/// display name of the source function that span is in (`""` outside any function).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trap {
    pub kind: TrapKind,
    pub file: FileId,
    pub span: Span,
    pub function: String,
}

impl Trap {
    /// A trap with no function name yet: an engine names the function once, where the trap
    /// leaves the run (`name_function`), so no hot path looks it up.
    pub fn new(kind: TrapKind, file: FileId, span: Span) -> Trap {
        Trap {
            kind,
            file,
            span,
            function: String::new(),
        }
    }

    /// Fills in `function`: the name of the function or constant whose declaration holds
    /// `span` (the last declaration that starts at or before it); empty if a type declaration
    /// holds it, as a field default does.
    pub fn name_function(mut self, ck: &bench_check::Checked) -> Trap {
        use bench_syntax::ast::Decl;
        let decls = &ck.file(self.file).parsed.file.decls;
        let holder = decls.iter().rfind(|d| d.head().span.start <= self.span.start);
        self.function = match holder {
            Some(d @ (Decl::Fn(_) | Decl::Const { .. })) => d.head().name.clone(),
            _ => String::new(),
        };
        self
    }
}

/// The host's budgets. The defaults are `the retired JS ir module`'s `DEFAULT_BUDGET`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub steps: u64,
    pub depth: u32,
    pub cells: u64,
}

/// What the interpreter's stack must hold per level of call depth: the fattest shape tried (a
/// call nested seventy deep inside every level) took 81 KB a level in the optimized builds
/// the workspace ships; this leaves half again as much. See the README's "The native stack".
pub const STACK_PER_CALL: usize = 128 << 10;

/// Stack kept apart from the depth: the frames of the host, the constants, defaults and the
/// out-of-line helpers between two guarded frames.
pub const STACK_BASE: usize = 1 << 20;

/// The linear-memory stack a wasm build is linked with (`.cargo/config.toml`; a test keeps the
/// two equal). The fattest shape tried took 18 MB of shadow stack at the default depth, 48 KB
/// a call; this leaves a third more.
pub const WASM_STACK_BYTES: usize = 24 << 20;

/// The most stack a native engine reserves for one call, whatever the depth budget asks: a host
/// that sets a depth budget of a billion must not reserve a stack for it. A program nested
/// deeper than this holds ends in a `depth` trap, as one past its budget does. The pages are
/// reserved, not touched, so a run uses only what it recurses into.
pub const NATIVE_STACK_CAP: usize = 256 << 20;

/// The stack a call runs on unless the host declares one: the budget's own on native hosts
/// (the engine runs the call on a thread of that size, up to `NATIVE_STACK_CAP`), the
/// link-time stack in wasm.
pub fn default_stack_bytes(budget: &Budget) -> usize {
    if cfg!(target_family = "wasm") {
        WASM_STACK_BYTES.min(budget.stack_bytes())
    } else {
        budget.stack_bytes().min(NATIVE_STACK_CAP)
    }
}

/// How many steps pass between two heartbeats. The count is the thread's running total of steps across calls, not one
/// call's (a run of many short calls must beat too): the interpreters add each step to it in [`Meter::tick`], compiled
/// code beats on its own count inside a call (its `rt_beat` import) and adds the call's steps when the call ends
/// ([`credit_steps`]). A power of two, so the in-call test is a mask; about 10 ms of the wasm interpreter's tightest
/// loop, so the call costs nothing measurable.
pub const BEAT_STEPS: u64 = 1 << 16;

thread_local! {
    /// The steps this thread has run since it started, all engines and calls together: what a beat counts.
    static RUN_STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Adds `n` steps a compiled call made to the thread's running total, and beats once if that passed a multiple of
/// [`BEAT_STEPS`]: a compiled call's own ticks count down from its budget, so a call too short to reach its own
/// beat would otherwise never be heard.
pub fn credit_steps(n: u64) {
    let before = RUN_STEPS.get();
    let after = before.wrapping_add(n);
    RUN_STEPS.set(after);
    if before / BEAT_STEPS != after / BEAT_STEPS {
        beat();
    }
}

/// The host's heartbeat, if it installed one. Process-wide, as a panic hook is: a beat says the process is working,
/// whichever program ran the step.
static BEAT: std::sync::Mutex<Option<fn()>> = std::sync::Mutex::new(None);

/// Installs `f` as the heartbeat (`None` removes it). The page's core installs one that tells the page the run is
/// alive, so a long healthy call is not taken for a hang (project/2026-12-07-slow-workbench-design.md).
pub fn set_beat(f: Option<fn()>) {
    *BEAT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = f;
}

/// Calls the heartbeat the host installed; nothing when there is none.
pub fn beat() {
    let f = *BEAT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(f) = f {
        f();
    }
}

impl Budget {
    /// The stack, in bytes, that holds this budget's whole call depth: run the interpreter on a
    /// thread of this size (`run_on_stack`), or link a wasm build with at least this stack.
    pub fn stack_bytes(&self) -> usize {
        STACK_BASE.saturating_add(STACK_PER_CALL.saturating_mul(self.depth as usize))
    }
}

impl Default for Budget {
    fn default() -> Budget {
        Budget {
            steps: 10_000_000,
            depth: 372,
            cells: 10_000_000,
        }
    }
}

/// The counters that enforce a `Budget`, charged by the rules of `[decide.budgets]`. Each charge
/// says which budget ran out; the engine adds where. Counts never go down, except `depth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meter {
    pub budget: Budget,
    pub steps: u64,
    pub depth: u32,
    /// The deepest `depth` reached since the last `reset`.
    pub peak_depth: u32,
    pub cells: u64,
}

/// What a run counted: steps, peak call depth and cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Counts {
    pub steps: u64,
    pub depth: u32,
    pub cells: u64,
}

impl Meter {
    pub fn new(budget: Budget) -> Meter {
        Meter {
            budget,
            steps: 0,
            depth: 0,
            peak_depth: 0,
            cells: 0,
        }
    }

    /// Starts the counts over, under `budget`.
    pub fn reset(&mut self, budget: Budget) {
        *self = Meter::new(budget);
    }

    pub fn counts(&self) -> Counts {
        Counts {
            steps: self.steps,
            depth: self.peak_depth,
            cells: self.cells,
        }
    }

    /// One step: a loop pass or a call. Every [`BEAT_STEPS`] steps of the thread's running total it beats.
    #[inline]
    pub fn tick(&mut self) -> Result<(), TrapKind> {
        self.steps += 1;
        if self.steps > self.budget.steps {
            return Err(TrapKind::Steps);
        }
        let total = RUN_STEPS.get().wrapping_add(1);
        RUN_STEPS.set(total);
        if total & (BEAT_STEPS - 1) == 0 {
            beat();
        }
        Ok(())
    }

    /// `n` cells made.
    #[inline]
    pub fn charge(&mut self, n: usize) -> Result<(), TrapKind> {
        self.cells = self.cells.saturating_add(n as u64);
        if self.cells > self.budget.cells {
            return Err(TrapKind::Cells);
        }
        Ok(())
    }

    /// Traps `Cells` if `n` more cells would pass the budget, without counting them.
    #[inline]
    pub fn guard(&self, n: usize) -> Result<(), TrapKind> {
        if self.cells.saturating_add(n as u64) > self.budget.cells {
            return Err(TrapKind::Cells);
        }
        Ok(())
    }

    /// A counted function is entered (its step is charged first, by `tick`).
    #[inline]
    pub fn enter(&mut self) -> Result<(), TrapKind> {
        if self.depth + 1 > self.budget.depth {
            return Err(TrapKind::Depth);
        }
        self.depth += 1;
        self.peak_depth = self.peak_depth.max(self.depth);
        Ok(())
    }

    #[inline]
    pub fn leave(&mut self) {
        self.depth -= 1;
    }
}

/// What a call to a function gives: its value, or the failure it ended in.
#[derive(Clone, Debug)]
pub enum Outcome {
    Value(Val),
    Failed(Val),
}

/// Why a run did not produce an outcome.
#[derive(Clone, Debug)]
pub enum RunError {
    /// The program has findings: only a program that checks may run.
    NotChecked,
    /// A shape of the checked tree the interpreter does not run: a bug in the interpreter or a
    /// new checker form, never a Bench trap.
    Internal(Internal),
    Trap(Trap),
    NoSuchFunction(String),
    /// A `file` declaration's data the build cannot read: the host served no such file, or its
    /// contents do not fit the declared type (`[file.missing]`). `name` is the constant,
    /// `path` the file as the declaration wrote it; the build refuses to run.
    DataFile {
        name: String,
        path: String,
        message: String,
    },
    /// The wrong number of arguments.
    Arity {
        expected: usize,
        got: usize,
    },
}

/// What an engine hands back from one call: the outcome or why there is none, and what it
/// counted (also when it trapped, so a parity test compares where a run stopped).
#[derive(Clone, Debug)]
pub struct Execution {
    pub result: Result<Outcome, RunError>,
    pub counts: Counts,
}

/// An interpreter of checked Bench: the tree walker today, the IR interpreter later. A parity
/// test runs the same case through both and compares the whole `Execution`.
///
/// A call owns its stack: a native engine runs it on a thread sized from `budget`, so no caller
/// can overflow it with a default thread (`Budget::stack_bytes`).
pub trait Engine {
    /// Calls the entry function `entry` with `args` (trailing parameters with a default may be
    /// left off) under `budget`, with the counts starting at zero.
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution;

    /// Sets the top-level param `id`'s live value (`[param.id]`) for every later call: a read of
    /// its `.value`, and of a reference to it held anywhere (`Val::Param`), gives `value`. `value`
    /// is a plain `Param` record of the param's own declaration; `false`, and nothing changes,
    /// for one of another kind or an id that names no param.
    fn set_param(&mut self, id: crate::value::ParamId, value: Val) -> bool;
}

/// An internal error: where in the program the interpreter met a tree shape it does not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Internal {
    pub file: FileId,
    pub span: Span,
}

/// The interpreter's internal control flow. A value is `Ok`; everything else leaves through
/// `Err`, so `?` carries a trap, a failure, a `return`, a `break` and a `continue` alike.
pub enum Flow {
    Trap(Box<Trap>),
    Internal(Internal),
    /// A call failed (its callee ended in `fail`): the caller decides what to do.
    Fail(Val),
    /// `fail(<e>)` or `try`: the current function ends in this failure.
    Raise(Val),
    Return(Val),
    Break,
    Continue,
}

pub type R<T = Val> = Result<T, Flow>;
