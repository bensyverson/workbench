//! Exact run time: a rational number of seconds (the retired JS run module's "One workbench time, exact"). A tick's
//! instants are multiples of its period, so 1/8 and 1/30 meet exactly at 1/2, and a stamp read back
//! from a log is the stamp written.

use std::cmp::Ordering;

/// A non-negative rational number of seconds, kept reduced with a positive denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Seconds {
    n: i64,
    d: i64,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The largest denominator a float is read as exactly (the retired JS run module's `seconds.js`).
const EXACT_DENOMINATOR: i64 = 1000;
/// How close a float must be to a fraction to be read as it.
const EXACT_WITHIN: f64 = 1e-12;
/// The grain of a float that is no small fraction: a microsecond.
const GRAIN: i64 = 1_000_000;

impl Seconds {
    pub const ZERO: Seconds = Seconds { n: 0, d: 1 };
    /// A millisecond: what an instant made for records that waited is after the one before it.
    pub const MILLI: Seconds = Seconds { n: 1, d: 1000 };

    /// `n/d` seconds, reduced; `None` when `d` is not positive or the value is negative.
    pub fn new(n: i64, d: i64) -> Option<Seconds> {
        Seconds::reduced(i128::from(n), i128::from(d))
    }

    fn reduced(n: i128, d: i128) -> Option<Seconds> {
        if d <= 0 || n < 0 {
            return None;
        }
        let g = gcd(n, d).max(1);
        Some(Seconds {
            n: i64::try_from(n / g).ok()?,
            d: i64::try_from(d / g).ok()?,
        })
    }

    /// A float as seconds: the fraction with a denominator up to 1000 it is within 1e-12 of (1/3,
    /// 1/60, 7/1000), else the nearest microsecond. `None` for a negative or non-finite number.
    pub fn from_f64(x: f64) -> Option<Seconds> {
        if !x.is_finite() || x < 0.0 || x > (i64::MAX / GRAIN) as f64 {
            return None;
        }
        for d in 1..=EXACT_DENOMINATOR {
            let n = (x * d as f64).round();
            if (x - n / d as f64).abs() <= EXACT_WITHIN {
                return Seconds::new(n as i64, d);
            }
        }
        Seconds::new((x * GRAIN as f64).round() as i64, GRAIN)
    }

    /// Reads `"<n>/<d>"` or a whole `"<n>"`, the form [`Seconds::text`] writes.
    pub fn parse(text: &str) -> Option<Seconds> {
        let (n, d) = text.split_once('/').unwrap_or((text, "1"));
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(n) || !digits(d) {
            return None;
        }
        Seconds::new(n.parse().ok()?, d.parse().ok()?)
    }

    /// `"<n>/<d>"`, reduced: the form a log keeps a stamp in.
    pub fn text(self) -> String {
        format!("{}/{}", self.n, self.d)
    }

    pub fn as_f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }

    /// The fraction's parts as `i128`, for a crate-internal exact comparison (timeline's decimation).
    pub(crate) fn parts(self) -> (i128, i128) {
        (i128::from(self.n), i128::from(self.d))
    }

    pub fn is_zero(self) -> bool {
        self.n == 0
    }

    /// The sum, or `None` past what an `i64` fraction holds.
    pub fn plus(self, o: Seconds) -> Option<Seconds> {
        let (a, b, c, d) = (i128::from(self.n), i128::from(self.d), i128::from(o.n), i128::from(o.d));
        Seconds::reduced(a * d + c * b, b * d)
    }

    /// `self * k`, or `None` past what an `i64` fraction holds.
    pub fn times(self, k: i64) -> Option<Seconds> {
        Seconds::reduced(i128::from(self.n) * i128::from(k), i128::from(self.d))
    }

    /// `self - o`, or `None` when `o` is the later.
    pub fn minus(self, o: Seconds) -> Option<Seconds> {
        let (a, b, c, d) = (i128::from(self.n), i128::from(self.d), i128::from(o.n), i128::from(o.d));
        Seconds::reduced(a * d - c * b, b * d)
    }

    /// How many whole `period`s fit in `self` (`period` above zero).
    pub fn floor_div(self, period: Seconds) -> i64 {
        let num = i128::from(self.n) * i128::from(period.d);
        let den = i128::from(self.d) * i128::from(period.n);
        i64::try_from(num / den).unwrap_or(i64::MAX)
    }

    /// The smallest `k` with `period * k >= self`: the index of a grid's first instant at or
    /// after `self`. `period` is above zero.
    pub(crate) fn grid_index(self, period: Seconds) -> i64 {
        let num = i128::from(self.n) * i128::from(period.d);
        let den = i128::from(self.d) * i128::from(period.n);
        i64::try_from((num + den - 1) / den).unwrap_or(i64::MAX)
    }
}

impl Default for Seconds {
    fn default() -> Seconds {
        Seconds::ZERO
    }
}

impl Ord for Seconds {
    fn cmp(&self, o: &Seconds) -> Ordering {
        (i128::from(self.n) * i128::from(o.d)).cmp(&(i128::from(o.n) * i128::from(self.d)))
    }
}

impl PartialOrd for Seconds {
    fn partial_cmp(&self, o: &Seconds) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
