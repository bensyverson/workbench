//! The C engine as a child process: bench-c's unit for a lowered Program, built by the host's C
//! compiler (found and checked once) into a cached binary, and run behind a pipe. See the README.

mod build;
mod cache;
mod mem;
mod pipe;
mod session;

pub use build::{CEngine, Sabotage};
