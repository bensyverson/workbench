//! The core's source stamp: 16 hex digits in the module's `wb_core_stamp` custom section (the name is
//! `STAMP_SECTION` in `crates/core-stamp.rs`, which `build.rs` includes). `wb-cli` reads it back to refuse a core built
//! from other sources than its own.

/// What `build.rs` wrote: the hash of the sources this build compiles.
pub const STAMP: &str = include_str!(concat!(env!("OUT_DIR"), "/core_stamp.txt"));

#[cfg(target_arch = "wasm32")]
#[used]
#[unsafe(link_section = "wb_core_stamp")]
static SECTION: [u8; 16] = *include_bytes!(concat!(env!("OUT_DIR"), "/core_stamp.txt"));
