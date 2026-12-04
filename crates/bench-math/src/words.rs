//! Word access and the exact helpers the fdlibm ports lean on. These mirror
//! the EXTRACT_WORDS family of macros in V8's ieee754.cc.

/// The high 32 bits of `x`, as fdlibm's signed `hx`.
#[inline]
pub(crate) fn hi(x: f64) -> i32 {
    (x.to_bits() >> 32) as u32 as i32
}

/// The low 32 bits of `x`.
#[inline]
pub(crate) fn lo(x: f64) -> u32 {
    x.to_bits() as u32
}

/// `x` with its high word replaced (the low word is kept).
#[inline]
pub(crate) fn with_hi(x: f64, h: i32) -> f64 {
    f64::from_bits((x.to_bits() & 0xFFFF_FFFF) | ((h as u32 as u64) << 32))
}

/// `x` with its low word replaced (the high word is kept).
#[inline]
pub(crate) fn with_lo(x: f64, l: u32) -> f64 {
    f64::from_bits((x.to_bits() & 0xFFFF_FFFF_0000_0000) | l as u64)
}

/// A double from its two words.
#[inline]
pub(crate) fn from_words(h: i32, l: u32) -> f64 {
    f64::from_bits(((h as u32 as u64) << 32) | l as u64)
}

/// `a * b + c` with two roundings, never fused. fdlibm's source writes `a*b + c`;
/// the helpers only keep each such site readable against V8's.
#[inline(always)]
pub(crate) fn madd(a: f64, b: f64, c: f64) -> f64 {
    a * b + c
}

/// `a * b - c`, two roundings.
#[inline(always)]
pub(crate) fn msub(a: f64, b: f64, c: f64) -> f64 {
    a * b - c
}

/// `c - a * b`, two roundings.
#[inline(always)]
pub(crate) fn nmsub(a: f64, b: f64, c: f64) -> f64 {
    c - a * b
}

/// `c[0] + z*(c[1] + z*(c[2] + ...))`, Horner's form.
#[inline(always)]
pub(crate) fn horner(z: f64, c: &[f64]) -> f64 {
    let mut i = c.len() - 1;
    let mut r = c[i];
    while i > 0 {
        i -= 1;
        r = madd(z, r, c[i]);
    }
    r
}

/// `x * 2^n`, correctly rounded (a single rounding even into the subnormals),
/// as C's `scalbn`.
pub(crate) fn scalbn(mut x: f64, mut n: i32) -> f64 {
    let p1023 = f64::from_bits(0x7FE0_0000_0000_0000); // 2^1023
    let m969 = f64::from_bits(0x0360_0000_0000_0000); // 2^-969
    if n > 1023 {
        x *= p1023;
        n -= 1023;
        if n > 1023 {
            x *= p1023;
            n -= 1023;
            if n > 1023 {
                n = 1023;
            }
        }
    } else if n < -1022 {
        x *= m969;
        n += 969;
        if n < -1022 {
            x *= m969;
            n += 969;
            if n < -1022 {
                n = -1022;
            }
        }
    }
    x * f64::from_bits(((0x3FF + n) as u64) << 52)
}
