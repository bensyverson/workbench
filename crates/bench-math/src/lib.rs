//! Bench's own math: the same bits on every target.
//!
//! The transcendental functions are ports of V8's fdlibm-derived
//! `src/base/ieee754.cc`, with no fused multiply-add, so native and wasm builds
//! agree bit for bit with that file compiled with `-ffp-contract=off` (the
//! oracle in scripts/parity/math-oracle). V8's own `Math.*` is only a cross-check:
//! clang fuses multiply-adds on arm64, so it differs by at most 1 ulp. Nothing here calls std's `sin`, `exp`, `pow`, `hypot` and
//! the like (those differ between platforms); only `sqrt`, `floor`, `ceil` and
//! `trunc` use std, because IEEE 754 fixes their results exactly.

// The ports keep fdlibm's own constants, expressions and control flow so a diff
// against V8's ieee754.cc reads straight, and some of them are bit-exact by
// construction (`x - x` is how fdlibm makes a NaN; a rounded constant such as
// pi must stay the digits fdlibm prints). Tidying any of it risks the bits.
#![allow(
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::eq_op,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::if_same_then_else,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::explicit_counter_loop,
    clippy::needless_late_init,
    reason = "fdlibm ported as written; see above"
)]

mod basic;
mod explog;
mod inverse;
mod pow;
mod trig;
mod words;

pub use basic::{
    abs, cbrt, ceil, floor, hypot, hypot_n, hypot3, max, min, round_half_away, round_half_even, round_half_up, sign,
    sqrt, trunc,
};
pub use explog::{exp, log, log2, log10};
pub use inverse::{acos, asin, atan, atan2};
pub use pow::pow;
pub use trig::{cos, sin, tan};

/// The constant `pi`, as `Math.PI`.
pub const PI: f64 = core::f64::consts::PI;
