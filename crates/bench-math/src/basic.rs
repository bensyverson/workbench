//! The functions whose result IEEE 754 fixes exactly, so the hardware (or
//! std) answer is the same bits everywhere: sqrt, the roundings, abs, sign,
//! min and max. Plus cbrt and hypot, which are algorithms.
//!
//! cbrt is fdlibm's (FreeBSD s_cbrt.c) as V8 carries it in
//! `src/base/ieee754.cc`: Copyright (C) 1993 by Sun Microsystems, Inc. All
//! rights reserved. Developed at SunSoft, a Sun Microsystems, Inc. business.
//! Permission to use, copy, modify, and distribute this software is freely
//! granted, provided that this notice is preserved. Modified by the V8 project
//! authors (BSD-3-Clause, see the crate README). hypot follows V8's
//! `src/builtins/math.tq` (V8 project authors, BSD-3-Clause).

use crate::words::{from_words, hi, lo, madd, with_hi};

/// Square root, correctly rounded (IEEE 754 requires it; `f64::sqrt` is the
/// hardware instruction on native and wasm alike).
pub fn sqrt(x: f64) -> f64 {
    x.sqrt()
}

/// Largest integer not above `x`, exact; keeps the sign of a zero.
pub fn floor(x: f64) -> f64 {
    x.floor()
}

/// Smallest integer not below `x`, exact; `ceil(-0.5)` is `-0`.
pub fn ceil(x: f64) -> f64 {
    x.ceil()
}

/// `x` with its fraction cut off, exact; `trunc(-0.5)` is `-0`.
pub fn trunc(x: f64) -> f64 {
    x.trunc()
}

pub fn abs(x: f64) -> f64 {
    x.abs()
}

/// -1 or 1; a zero keeps its sign and a NaN stays NaN, as `Math.sign`.
pub fn sign(x: f64) -> f64 {
    if x < 0.0 {
        -1.0
    } else if x > 0.0 {
        1.0
    } else {
        x
    }
}

/// The smaller of two; NaN if either is NaN; `-0` is smaller than `+0`, as
/// `Math.min`.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// The larger of two; NaN if either is NaN; `+0` is larger than `-0`, as
/// `Math.max`.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { b } else { a }
    } else if a > b {
        a
    } else {
        b
    }
}

/// Zero keeps the sign of the number it came from (`-0.2` rounds to `-0`).
fn with_sign_of(r: f64, x: f64) -> f64 {
    if r == 0.0 { 0.0f64.copysign(x) } else { r }
}

/// Halves go toward +infinity: `-2.5` gives `-2`, `2.5` gives `3`, exactly
/// `Math.round`.
pub fn round_half_up(x: f64) -> f64 {
    if !(x.abs() < 4503599627370496.0) {
        return x; // an integer already, or inf or NaN
    }
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    with_sign_of(r, x)
}

/// Halves go away from zero: `-2.5` gives `-3`, as Swift and C.
pub fn round_half_away(x: f64) -> f64 {
    if !(x.abs() < 4503599627370496.0) {
        return x;
    }
    let t = x.trunc();
    let r = if (x - t).abs() >= 0.5 {
        t + 1.0f64.copysign(x)
    } else {
        t
    };
    with_sign_of(r, x)
}

/// Halves go to the even neighbor: `2.5` gives `2`, `3.5` gives `4`.
pub fn round_half_even(x: f64) -> f64 {
    if !(x.abs() < 4503599627370496.0) {
        return x;
    }
    let f = x.floor();
    let d = x - f;
    let r = if d > 0.5 {
        f + 1.0
    } else if d < 0.5 {
        f
    } else if f % 2.0 == 0.0 {
        f
    } else {
        f + 1.0
    };
    with_sign_of(r, x)
}

/// Cube root.
pub fn cbrt(x: f64) -> f64 {
    const B1: u32 = 715094163; // (1023 - 1023/3 - 0.03306235651) * 2**20
    const B2: u32 = 696219795; // (1023 - 1023/3 - 54/3 - 0.03306235651) * 2**20
    const P0: f64 = 1.87595182427177009643;
    const P1: f64 = -1.88497979543377169875;
    const P2: f64 = 1.621429720105354466140;
    const P3: f64 = -0.758397934778766047437;
    const P4: f64 = 0.145996192886612446982;

    let hx0 = hi(x);
    let low = lo(x);
    let sign = (hx0 as u32) & 0x80000000;
    let hx = (hx0 as u32) ^ sign;
    if hx >= 0x7FF00000 {
        return x + x; // cbrt(NaN, INF) is itself
    }
    let mut t;
    if hx < 0x00100000 {
        // zero or subnormal
        if (hx | low) == 0 {
            return x; // cbrt(0) is itself
        }
        t = with_hi(0.0, 0x43500000u32 as i32); // set t = 2**54
        t *= x;
        let high = hi(t) as u32;
        t = from_words((sign | ((high & 0x7FFFFFFF) / 3 + B2)) as i32, 0);
    } else {
        t = from_words((sign | (hx / 3 + B1)) as i32, 0);
    }
    // new cbrt to 23 bits
    let mut r = (t * t) * (t / x);
    t = t * madd((r * r) * r, madd(r, P4, P3), madd(r, madd(r, P2, P1), P0));
    // round t away from zero to 23 bits
    t = f64::from_bits(t.to_bits().wrapping_add(0x80000000) & 0xFFFF_FFFF_C000_0000);
    // one step Newton iteration to 53 bits with error < 0.667 ulps
    let s = t * t;
    r = x / s;
    let w = t + t;
    r = (r - t) / (w + r);
    madd(t, r, t)
}

/// `Math.hypot(a, b)`: scale by the larger, sum the squares, square root, scale
/// back. Infinity beats NaN, as in JavaScript.
pub fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    if a == f64::INFINITY || b == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let m = if a > b { a } else { b };
    if m == 0.0 {
        return 0.0;
    }
    ((a / m) * (a / m) + (b / m) * (b / m)).sqrt() * m
}

/// `Math.hypot(a, b, c)`, with V8's three-argument compensation.
pub fn hypot3(a: f64, b: f64, c: f64) -> f64 {
    let (a, b, c) = (a.abs(), b.abs(), c.abs());
    if a == f64::INFINITY || b == f64::INFINITY || c == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() || c.is_nan() {
        return f64::NAN;
    }
    let mut m = if a > b { a } else { b };
    if c > m {
        m = c;
    }
    if m == 0.0 {
        return 0.0;
    }
    let power_a = (a / m) * (a / m);
    let power_b = (b / m) * (b / m);
    let compensation = (power_a + power_b) - power_a - power_b;
    let power_c = (c / m) * (c / m) - compensation;
    (power_a + power_b + power_c).sqrt() * m
}

/// `Math.hypot(...values)` for any count: zero values give 0, one gives its
/// absolute value, two and three take the fast paths above, more use V8's
/// Kahan summation.
pub fn hypot_n(values: &[f64]) -> f64 {
    match *values {
        [] => 0.0,
        [a] => a.abs(),
        [a, b] => hypot(a, b),
        [a, b, c] => hypot3(a, b, c),
        _ => {
            let mut m = 0.0;
            let mut any_nan = false;
            for &v in values {
                if v.is_nan() {
                    any_nan = true;
                } else if v.abs() > m {
                    m = v.abs();
                }
            }
            if m == f64::INFINITY {
                return f64::INFINITY;
            } else if any_nan {
                return f64::NAN;
            } else if m == 0.0 {
                return 0.0;
            }
            let mut sum = 0.0;
            let mut compensation = 0.0;
            for &v in values {
                let n = v.abs() / m;
                let summand = n * n - compensation;
                let preliminary = sum + summand;
                compensation = (preliminary - sum) - summand;
                sum = preliminary;
            }
            sum.sqrt() * m
        }
    }
}
