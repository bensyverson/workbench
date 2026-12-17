//! The generated header: `<prefix>.h`, what a person writes `main.c` against ([the design](
//! ../../../project/2026-12-12-c-export-design.md), decisions 1 to 11).
//!
//! [`header`] reads a built Program (its checked tree and its bench-eval build) and writes declarations
//! only: the run and its status (`wb.h`, shipped as [`WB_H`]), plain C structs, enums, optionals and
//! unions for what a caller holds by value, handles with accessor prototypes for strings, lists, maps,
//! sets, `Bytes` and boxes, and the `open`/`step`/`text`/`state`/`builder`/`trap`/`close` functions and
//! one `give_`/`set_` or `_count`/`_at` set per port. The layout of the run's memory appears nowhere in
//! it. The bodies are the later leaves'. [`Header::stub`] writes the stub library and the main that
//! touch every declaration, which is how a header is held to compile.
//!
//! The naming rule is `names`'. What has no C form is refused by name ([`HeaderError`]): an audio clock or port, a port record holding a heap value, a function value.

mod api;
mod ctypes;
mod names;
mod ports;
mod shapes;
mod stub;
mod text;

pub use ctypes::{CTy, Gen, Param, Proto, Touch};
pub use names::Scope;
pub(crate) use ports::port_label;
pub use stub::Stub;

use bench_check::Checked;
use bench_eval::Program as EvalProgram;
use names::check_ident;
use std::fmt;

/// `c/wb.h`: what every export shares (status, trap, text, host table, options, `Blob`, `WallTime`).
pub const WB_H: &str = include_str!("../c/wb.h");
/// `c/wb_cli.h`: the CLI platform's host and clock helpers.
pub const WB_CLI_H: &str = include_str!("../c/wb_cli.h");

/// The run object (`bs_run`, whose `jmp_buf` is the platform's) in bytes, rounded up from the 568 measured on
/// macOS arm64 (`the_run_object_fits_the_headers_estimate` checks the real size against this, per Program); the
/// record's state in it (c/record.c) is about 80 of them.
pub const RUN_OBJECT_BASE: u64 = 640;
/// What each port that holds something adds to the run object (`bs_pstate`: 16 bytes).
pub const RUN_OBJECT_PER_PORT: u64 = 16;
/// How many records an event input's queue holds: a `max` input's backlog is unbounded in the interpreter
/// (`max` is a per-step delivery limit, not a capacity), so C takes a fixed one; a `last <n>` input holds
/// `n + 1`. A give past it is `WB_REFUSED` and loses nothing.
pub const EVENT_QUEUE_CAP: u32 = 256;
/// What `<P>_MEMORY_MIN` adds for the first step: the most a step grew a corpus Program's memory in the
/// measure (12,288 bytes, in `tests/it/memory.rs`), rounded up. A step that builds more traps `memory`.
pub const STEP_ALLOWANCE: u64 = 16_384;

/// How many times the stored document's size a Program that keeps values needs of the run's memory over what it
/// needs with none: 14 measured (`tests/it/memory.rs`, a kept list of strings), rounded up.
pub const KEPT_FACTOR: u64 = 16;

/// What `<P>_MEMORY_MIN` is made of, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryNeed {
    /// bench-lir's footprint: the memory a session holds once opened, nothing run.
    pub footprint: u64,
    /// The memory the interpreter holds after `init` has run (what `open` needs of the Program itself): the
    /// footprint, and what `init` built. Equals the footprint when `init` cannot be run here.
    pub init: u64,
    /// The run object, with its ports.
    pub run_object: u64,
    /// The event queues and held values `open` makes: `EVENT_QUEUE_CAP` slots of each `max` input's record,
    /// `n + 1` of each `last` input's, and two of each value input's.
    pub queues: u64,
    /// [`STEP_ALLOWANCE`].
    pub step: u64,
    /// `<P>_MEMORY_ADJUST`, what an adjust can need past `<P>_MEMORY_MIN`: the most any one place's extreme
    /// builds past the built values, and the second copy held while `init` runs again. Zero for a Program with
    /// no adjustable place.
    pub adjust: u64,
}

impl MemoryNeed {
    /// `<P>_MEMORY_MIN`.
    pub fn min(&self) -> u64 {
        self.init + self.run_object + self.queues + self.step
    }
}

/// Why a Program has no header: what has no C form, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderError {
    pub what: String,
    pub why: String,
    /// The refusal is a type with no C form (so a builder may leave that field out).
    pub no_form: bool,
}

impl HeaderError {
    pub fn new(what: impl Into<String>, why: impl Into<String>) -> HeaderError {
        HeaderError {
            what: what.into(),
            why: why.into(),
            no_form: false,
        }
    }

    pub fn no_form(what: impl Into<String>, why: impl Into<String>) -> HeaderError {
        HeaderError {
            no_form: true,
            ..HeaderError::new(what, why)
        }
    }

    /// The same refusal, said from inside `place`.
    pub fn within(mut self, place: &str) -> HeaderError {
        self.what = format!("{} (in {place})", self.what);
        self
    }
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.what, self.why)
    }
}

impl std::error::Error for HeaderError {}

/// A generated header and what the stub needs of it.
#[derive(Clone, Debug)]
pub struct Header {
    /// The Program's `let` name, which every name of the header begins with.
    pub prefix: String,
    /// `<prefix>.h`.
    pub text: String,
    /// bench-lir's footprint of the Program (`bench_lir::footprint`), in bytes.
    pub footprint: u64,
    /// `<PREFIX>_MEMORY_MIN`: [`MemoryNeed::min`].
    pub memory_min: u64,
    /// Its parts.
    pub memory: MemoryNeed,
    /// Every function the header declares, in order.
    pub protos: Vec<Proto>,
    /// Every struct and enum, for the stub's main to touch.
    pub touches: Vec<Touch>,
    /// The macros the header defines.
    pub macros: Vec<String>,
    /// The C name of the run type (`<prefix>_run`).
    pub run_ty: String,
    /// The places the Program may be adjusted at, and the Controls with `to:` that have none.
    pub(crate) targets: crate::adjust::Targets,
    /// The `<p>_adjust_<control>` names, one for each live target, in order.
    pub(crate) adjusts: Vec<String>,
    /// The `<p>_adjust_<param>` names, one for each top-level param, in order.
    pub(crate) param_adjusts: Vec<String>,
    /// How C reads each live target from `<p>_builder`, in the targets' order; `None` for one it cannot.
    pub(crate) reads: Vec<Option<TargetRead>>,
}

/// The C that reads one adjustable place: statements declaring what `expr` goes through, from the builder `b`.
#[derive(Clone, Debug)]
pub(crate) struct TargetRead {
    /// The builder's C type.
    pub builder: String,
    pub lines: Vec<String>,
    pub expr: String,
}

impl Header {
    /// Each `<p>_adjust_<control>`, with its target's address as the record names it and the target's type.
    pub fn adjustable(&self) -> impl Iterator<Item = (&str, &str, bench_check::TyId)> {
        self.adjusts
            .iter()
            .zip(&self.targets.live)
            .map(|(f, t)| (f.as_str(), t.address.as_str(), t.ty))
    }

    /// The `to:` Controls with no `<p>_adjust_<control>`, each with why.
    pub fn not_adjustable(&self) -> &[(String, String)] {
        &self.targets.omitted
    }
}

/// The header of the Program `program` of a checked and built source.
///
/// `eval` is the bench-eval build of `ck` (its hooks are run for the clock's value, which the step's
/// comment says); the Program must lower to memory form (its footprint is `MEMORY_MIN`).
pub fn header(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str) -> Result<Header, HeaderError> {
    header_gen(ck, eval, program).map(|(h, _)| h)
}

/// [`header`], and the generator that made it: every type the header names is in its cache, so the
/// session's readers ask it for the same C names again (a type asked for after the header was written
/// would claim a new name, so a reader asks only for types the header already holds).
pub fn header_gen<'a>(
    ck: &'a Checked,
    eval: &mut EvalProgram<'_>,
    program: &str,
) -> Result<(Header, Gen<'a>), HeaderError> {
    check_ident(program).map_err(|e| e.within("the Program's name"))?;
    if program.starts_with('_') || program == "wb" {
        return Err(HeaderError::new(
            format!("Program name `{program}`"),
            "cannot be a prefix: it must start with a letter and not be `wb`, which is the shared header's own",
        ));
    }
    let lang = wb_run::language_of(ck, eval, program).ok_or_else(|| {
        HeaderError::new(
            format!("`{program}`"),
            "is no Program of this source (a top-level `pub let` of a language's root builder)",
        )
    })?;
    api::refuse_what_has_no_form(ck, &lang)?;
    let targets = crate::adjust::targets(ck, eval, program, &lang);
    let clock = api::clock(ck, eval, program, &lang)?;
    let reinit = lang.step.is_none() || matches!(clock, api::ClockNote::Demand);
    let memory = api::memory_need(ck, eval, program, &lang, &targets, reinit)?;
    let mut g = Gen::new(ck, program);
    let out = api::build(&mut g, eval, program, &lang, memory, &clock, targets)?;
    Ok((out, g))
}
