//! The shared base of the Rust core: spans, diagnostics, an insertion-ordered map,
//! canonical JSON, sha256 and a seeded RNG. No dependencies, no I/O, no workbench
//! vocabulary; see the crate README.

pub mod base64;
pub mod diag;
pub mod json;
mod json_read;
mod literal;
pub mod omap;
pub mod rng;
pub mod sha256;
pub mod span;

pub use diag::{Applicability, Code, Diagnostic, Edit, Registry, RegistryError, Severity};
pub use json::{ParseError, Value, canonical, number_text, parse};
pub use literal::Literal;
pub use omap::OrderedMap;
pub use rng::Rng;
pub use sha256::{Sha256, sha256, sha256_hex, sha256_sri};
pub use span::{Loc, OffsetMap, Position, Span};
