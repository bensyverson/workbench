//! Why a Program has no C.

use std::fmt;

/// A Program the emitter will not turn into C.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmitError {
    /// An import the C build has no library for.
    Import { module: String, name: String },
    /// A Program the verifier would refuse (a bad id, a type that does not fit); the emitter reports it
    /// rather than panic.
    Invalid(String),
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EmitError::Import { module, name } => {
                write!(f, "not compiled to C: import {module}.{name} has no C library")
            }
            EmitError::Invalid(why) => write!(f, "not compiled to C: invalid LIR: {why}"),
        }
    }
}

impl std::error::Error for EmitError {}
