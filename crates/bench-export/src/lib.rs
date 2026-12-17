//! The C export of a Bench Program (stage 4 of Chapter 2): what a C build needs beside bench-c's
//! unit. Host-only: it writes C, it never runs in the page, and no crate the page builds depends on it.
//!
//! `desc`, `c/hash.c`, the JSON codec (`json`, `c/json.c`) and the header (`header`, `c/wb.h`) are built;
//! the other modules are the later leaves' homes, listed here so none of them edits this file.

mod adjust;
pub mod compose;
pub mod desc;
pub mod esp32;
pub mod export;
pub mod header;
pub mod host;
pub mod json;
pub mod macos;
pub mod platform;
pub mod ports;
pub mod record;
pub mod session;

/// What the export asks of bench-c: the unit a Program's LIR becomes, which the later leaves wrap.
pub use bench_c::{Emitted, Options, emit};

/// `c/hash.c`: sha256 and the walker that hashes a state where it lies in the run's memory.
pub const HASH_C: &str = include_str!("../c/hash.c");
/// `c/hash.h`: what `HASH_C` and a generated descriptor table share.
pub const HASH_H: &str = include_str!("../c/hash.h");
