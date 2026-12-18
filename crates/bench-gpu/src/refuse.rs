//! What lowering refuses, as values: a code, the Bench span and a message in the author's terms.
//! A refusal is never an internal error; the verifier's findings (`verify`) are the kit's own bugs.

use bench_ir::{FuncId, SrcSpan};
use std::fmt;

/// The R codes. R001 to R006 keep the numbers the retired JS lir module gave them; R007 and up are new.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Code {
    /// An `f64` the shader depends on (other than a narrowed param read or literal).
    R001,
    /// A value, type or statement with no form on the GPU.
    R002,
    /// A core function with no GLSL form.
    R003,
    /// Recursion, or a helper that is missing.
    R004,
    /// Retired: the retired JS lir module's "a uniform the program does not declare". Captures are the uniforms now,
    /// so nothing emits it; the number stays taken.
    R005,
    /// A float `%`: GLSL cannot reproduce Bench's truncating remainder.
    R006,
    /// An operation that can trap, with nothing proving it cannot.
    R007,
    /// More uniforms than a fragment shader is promised.
    R008,
    /// More textures than a fragment shader has units for.
    R012,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::R001 => "R001",
            Code::R002 => "R002",
            Code::R003 => "R003",
            Code::R004 => "R004",
            Code::R005 => "R005",
            Code::R006 => "R006",
            Code::R007 => "R007",
            Code::R008 => "R008",
            Code::R012 => "R012",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One thing the shader cannot take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotLowered {
    pub code: Code,
    pub span: SrcSpan,
    /// The author's terms, with the way out where there is one.
    pub message: String,
    /// The functions between the entry and the cause, nearest the entry first; empty when the
    /// cause is in the entry itself.
    pub via: Vec<FuncId>,
}

impl fmt::Display for NotLowered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.code, self.span, self.message)
    }
}
