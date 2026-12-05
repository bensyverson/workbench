//! Traps and budgets: the only ways a checked program stops (`[guarantee.runs]`).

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
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            TrapKind::Index => "an index is out of range",
            TrapKind::Overflow => "an integer result does not fit its type",
            TrapKind::DivisionByZero => "an integer division by zero",
            TrapKind::Conversion => "a conversion of a value that is not whole or does not fit",
            TrapKind::Capacity => "a list grew past its max",
            TrapKind::NegativeExponent => "an integer `**` with a negative exponent",
            TrapKind::Steps => "the step budget ran out",
            TrapKind::Depth => "calls nested past the depth budget",
            TrapKind::Cells => "the cell budget ran out",
        }
    }
}

/// A trap: its kind and the span of the expression or statement that stopped, in `file`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trap {
    pub kind: TrapKind,
    pub file: FileId,
    pub span: Span,
}

/// The host's budgets. The defaults are `kit/ir`'s `DEFAULT_BUDGET`.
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

/// The stack the interpreter may assume without being told: the budget's own on native hosts
/// (they run it on a thread of that size), the link-time stack in wasm.
pub fn default_stack_bytes(budget: &Budget) -> usize {
    if cfg!(target_family = "wasm") {
        WASM_STACK_BYTES.min(budget.stack_bytes())
    } else {
        budget.stack_bytes()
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
    /// The wrong number of arguments.
    Arity {
        expected: usize,
        got: usize,
    },
}

/// An internal error: where in the program the interpreter met a tree shape it does not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Internal {
    pub file: FileId,
    pub span: Span,
}

/// The interpreter's internal control flow. A value is `Ok`; everything else leaves through
/// `Err`, so `?` carries a trap, a failure, a `return`, a `break` and a `continue` alike.
pub(crate) enum Flow {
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

pub(crate) type R<T = Val> = Result<T, Flow>;
