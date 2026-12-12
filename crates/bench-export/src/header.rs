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
//! The naming rule is `names`'. What has no C form is refused by name ([`HeaderError`]): `Decode` and
//! `Encode` (decided), an audio clock or port, a port record holding a heap value, a function value.

mod api;
mod ctypes;
mod names;
mod ports;
mod shapes;
mod stub;
mod text;

pub use ctypes::{CTy, Gen, Param, Proto, Touch};
pub use names::Scope;
pub use stub::Stub;

use bench_check::Checked;
use bench_eval::Program as EvalProgram;
use names::check_ident;
use std::fmt;

/// `c/wb.h`: what every export shares (status, trap, text, host table, options, `Blob`, `WallTime`).
pub const WB_H: &str = include_str!("../c/wb.h");
/// `c/wb_cli.h`: the CLI platform's host and clock helpers.
pub const WB_CLI_H: &str = include_str!("../c/wb_cli.h");

/// The run object's share of `<P>_MEMORY_MIN`: an estimate (queues are sized from port types) that the
/// core leaf replaces with a measure.
pub const RUN_OBJECT_ESTIMATE: u64 = 4096;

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
    /// `<PREFIX>_MEMORY_MIN`: the footprint plus [`RUN_OBJECT_ESTIMATE`].
    pub memory_min: u64,
    /// Every function the header declares, in order.
    pub protos: Vec<Proto>,
    /// Every struct and enum, for the stub's main to touch.
    pub touches: Vec<Touch>,
    /// The macros the header defines.
    pub macros: Vec<String>,
    /// The C name of the run type (`<prefix>_run`).
    pub run_ty: String,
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
    let footprint = api::footprint(ck, eval, program, &lang)?;
    let clock = api::clock(ck, eval, program, &lang)?;
    let mut g = Gen::new(ck, program);
    let out = api::build(&mut g, eval, program, &lang, footprint, &clock)?;
    Ok((out, g))
}
