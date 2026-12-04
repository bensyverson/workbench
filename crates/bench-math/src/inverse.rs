//! asin, acos, atan and atan2, from V8's `src/base/ieee754.cc` (fdlibm).
//!
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//! Developed at SunSoft, a Sun Microsystems, Inc. business. Permission to use,
//! copy, modify, and distribute this software is freely granted, provided that
//! this notice is preserved. Modified by the V8 project authors (BSD-3-Clause,
//! see the crate README).

use crate::words::{hi, horner, lo, madd, msub, nmsub, with_lo};

const PIO2_HI: f64 = 1.57079632679489655800e+00;
const PIO2_LO: f64 = 6.12323399573676603587e-17;
const PIO4_HI: f64 = 7.85398163397448278999e-01;
const PS0: f64 = 1.66666666666666657415e-01;
const PS1: f64 = -3.25565818622400915405e-01;
const PS2: f64 = 2.01212532134862925881e-01;
const PS3: f64 = -4.00555345006794114027e-02;
const PS4: f64 = 7.91534994289814532176e-04;
const PS5: f64 = 3.47933107596021167570e-05;
const QS1: f64 = -2.40339491173441421878e+00;
const QS2: f64 = 2.02094576023350569471e+00;
const QS3: f64 = -6.88283971605453293030e-01;
const QS4: f64 = 7.70381505559019352791e-02;

fn p_of(z: f64) -> f64 {
    z * horner(z, &[PS0, PS1, PS2, PS3, PS4, PS5])
}

fn q_of(z: f64) -> f64 {
    horner(z, &[1.0, QS1, QS2, QS3, QS4])
}

pub fn acos(x: f64) -> f64 {
    const PI: f64 = 3.14159265358979311600e+00;
    let hx = hi(x);
    let ix = hx & 0x7FFFFFFF;
    if ix >= 0x3FF00000 {
        // |x| >= 1
        if ((ix - 0x3FF00000) as u32 | lo(x)) == 0 {
            return if hx > 0 { 0.0 } else { PI + 2.0 * PIO2_LO };
        }
        return f64::NAN; // acos(|x| > 1) is NaN
    }
    if ix < 0x3FE00000 {
        // |x| < 0.5
        if ix <= 0x3C600000 {
            return PIO2_HI + PIO2_LO; // |x| < 2^-57
        }
        let z = x * x;
        let r = p_of(z) / q_of(z);
        PIO2_HI - (x - nmsub(x, r, PIO2_LO))
    } else if hx < 0 {
        // x < -0.5
        let z = (1.0 + x) * 0.5;
        let s = z.sqrt();
        let r = p_of(z) / q_of(z);
        let w = msub(r, s, PIO2_LO);
        nmsub(2.0, s + w, PI)
    } else {
        // x > 0.5
        let z = (1.0 - x) * 0.5;
        let s = z.sqrt();
        let df = with_lo(s, 0);
        let c = nmsub(df, df, z) / (s + df);
        let r = p_of(z) / q_of(z);
        let w = madd(r, s, c);
        2.0 * (df + w)
    }
}

pub fn asin(x: f64) -> f64 {
    let hx = hi(x);
    let ix = hx & 0x7FFFFFFF;
    let mut t;
    if ix >= 0x3FF00000 {
        // |x| >= 1
        if ((ix - 0x3FF00000) as u32 | lo(x)) == 0 {
            return x * PIO2_HI + x * PIO2_LO; // asin(+-1) = +-pi/2 with inexact
        }
        return f64::NAN; // asin(|x| > 1) is NaN
    } else if ix < 0x3FE00000 {
        // |x| < 0.5
        if ix < 0x3E400000 {
            return x; // |x| < 2^-27
        }
        t = x * x;
        let w = p_of(t) / q_of(t);
        return madd(x, w, x);
    }
    // 1 > |x| >= 0.5
    let w = 1.0 - x.abs();
    t = w * 0.5;
    let p = p_of(t);
    let q = q_of(t);
    let s = t.sqrt();
    if ix >= 0x3FEF3333 {
        // |x| > 0.975
        let w = p / q;
        t = PIO2_HI - msub(2.0, madd(s, w, s), PIO2_LO);
    } else {
        let w = with_lo(s, 0);
        let c = nmsub(w, w, t) / (s + w);
        let r = p / q;
        let p = msub(2.0 * s, r, nmsub(2.0, c, PIO2_LO));
        let q = nmsub(2.0, w, PIO4_HI);
        t = PIO4_HI - (p - q);
    }
    if hx > 0 { t } else { -t }
}

const ATANHI: [f64; 4] = [
    4.63647609000806093515e-01,
    7.85398163397448278999e-01,
    9.82793723247329054082e-01,
    1.57079632679489655800e+00,
];
const ATANLO: [f64; 4] = [
    2.26987774529616870924e-17,
    3.06161699786838301793e-17,
    1.39033110312309984516e-17,
    6.12323399573676603587e-17,
];
const AT: [f64; 11] = [
    3.33333333333329318027e-01,
    -1.99999999998764832476e-01,
    1.42857142725034663711e-01,
    -1.11111104054623557880e-01,
    9.09088713343650656196e-02,
    -7.69187620504482999495e-02,
    6.66107313738753120669e-02,
    -5.83357013379057348645e-02,
    4.97687799461593236017e-02,
    -3.65315727442169155270e-02,
    1.62858201153657823623e-02,
];

pub fn atan(mut x: f64) -> f64 {
    let hx = hi(x);
    let ix = hx & 0x7FFFFFFF;
    if ix >= 0x44100000 {
        // |x| >= 2^66
        if ix > 0x7FF00000 || (ix == 0x7FF00000 && lo(x) != 0) {
            return x + x; // NaN
        }
        return if hx > 0 {
            ATANHI[3] + ATANLO[3]
        } else {
            -ATANHI[3] - ATANLO[3]
        };
    }
    let id: i32;
    if ix < 0x3FDC0000 {
        // |x| < 0.4375
        if ix < 0x3E400000 {
            return x; // |x| < 2^-27
        }
        id = -1;
    } else {
        x = x.abs();
        if ix < 0x3FF30000 {
            // |x| < 1.1875
            if ix < 0x3FE60000 {
                // 7/16 <= |x| < 11/16
                id = 0;
                x = msub(2.0, x, 1.0) / (2.0 + x);
            } else {
                // 11/16 <= |x| < 19/16
                id = 1;
                x = (x - 1.0) / (x + 1.0);
            }
        } else if ix < 0x40038000 {
            // |x| < 2.4375
            id = 2;
            x = (x - 1.5) / madd(1.5, x, 1.0);
        } else {
            id = 3;
            x = -1.0 / x;
        }
    }
    let z = x * x;
    let w = z * z;
    let s1 = z * horner(w, &[AT[0], AT[2], AT[4], AT[6], AT[8], AT[10]]);
    let s2 = w * horner(w, &[AT[1], AT[3], AT[5], AT[7], AT[9]]);
    if id < 0 {
        nmsub(x, s1 + s2, x)
    } else {
        let z = ATANHI[id as usize] - (msub(x, s1 + s2, ATANLO[id as usize]) - x);
        if hx < 0 { -z } else { z }
    }
}

pub fn atan2(y: f64, x: f64) -> f64 {
    const PI_O_4: f64 = 7.8539816339744827900E-01;
    const PI_O_2: f64 = 1.5707963267948965580E+00;
    const PI: f64 = 3.1415926535897931160E+00;
    const PI_LO: f64 = 1.2246467991473531772E-16;
    // fdlibm adds a volatile 1e-300 to raise "inexact"; it changes a result
    // only where a product is contracted into it (3*pi/4 below).
    const TINY: f64 = 1.0e-300;
    let hx = hi(x);
    let lx = lo(x);
    let ix = hx & 0x7FFFFFFF;
    let hy = hi(y);
    let ly = lo(y);
    let iy = hy & 0x7FFFFFFF;
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if (hx.wrapping_sub(0x3FF00000) as u32 | lx) == 0 {
        return atan(y); // x = 1.0
    }
    let mut m = ((hy >> 31) & 1) | ((hx >> 30) & 2); // 2*sign(x) + sign(y)

    // when y = 0
    if (iy as u32 | ly) == 0 {
        return match m {
            0 | 1 => y,
            2 => PI,
            _ => -PI,
        };
    }
    // when x = 0
    if (ix as u32 | lx) == 0 {
        return if hy < 0 { -PI_O_2 } else { PI_O_2 };
    }
    // when x is INF
    if ix == 0x7FF00000 {
        if iy == 0x7FF00000 {
            return match m {
                0 => PI_O_4,
                1 => -PI_O_4,
                2 => madd(3.0, PI_O_4, TINY),
                _ => madd(-3.0, PI_O_4, -TINY),
            };
        } else {
            return match m {
                0 => 0.0,
                1 => -0.0,
                2 => PI,
                _ => -PI,
            };
        }
    }
    // when y is INF
    if iy == 0x7FF00000 {
        return if hy < 0 { -PI_O_2 } else { PI_O_2 };
    }
    // compute y/x
    let k = (iy - ix) >> 20;
    let z;
    if k > 60 {
        // |y/x| > 2^60
        z = madd(0.5, PI_LO, PI_O_2);
        m &= 1;
    } else if hx < 0 && k < -60 {
        z = 0.0; // 0 > |y|/x > -2^-60
    } else {
        z = atan((y / x).abs());
    }
    match m {
        0 => z,
        1 => -z,
        2 => PI - (z - PI_LO),
        _ => (z - PI_LO) - PI,
    }
}
