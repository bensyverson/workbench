//! C11 from a verified bench-lir `Program`, and bench-math in C: a C build is 100% emitted C, with no Rust
//! in it. See the README.

mod error;
mod func;
mod scalar;
mod unit;

pub use error::EmitError;
pub use unit::{Budgets, Emitted, FnInfo, Options, emit};

/// The runtime text every emitted unit starts with (`c/runtime.c`), kept so a reader can open it.
pub const RUNTIME_C: &str = include_str!("../c/runtime.c");
/// bench-math's functions in C (`c/bench_math.c`): link it, built with `-ffp-contract=off`, into any unit
/// whose [`Emitted::math`] is not empty.
pub const MATH_C: &str = include_str!("../c/bench_math.c");
/// The prototypes of `MATH_C`.
pub const MATH_H: &str = include_str!("../c/bench_math.h");
