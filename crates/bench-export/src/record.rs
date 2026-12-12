//! The native record (stage 4 of Chapter 2): `c/record.c`, the part of every export that writes the run's
//! `wb-run-record` to `wb_options.record` as it goes. The Rust side is only the text: `session` appends it
//! after `c/session.c`, which calls it, and `json_unit` supplies the JSON codec and the hash it writes with.
//! What it writes and what differs from the page's own writer: the README, "The record".

/// `c/record.c`: the record writer, appended to every Program's unit after `c/session.c`.
pub const RECORD_C: &str = include_str!("../c/record.c");
