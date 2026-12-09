//! The Grip kinds' math (`[grip.kinds]`, `[grip.clamp]`): the value a drag gives from the value at
//! the press and the pointer's path in frame units, held to the target's range and rounded. A port
//! of the retired JS page module's grips.js and round.js, whose cases are the goldens (the retired JS parity job). Pure;
//! the trig is bench-math's, so a rotation is the same number on every target.

use bench_math::{atan2, hypot, round_half_up};

/// The significant decimal digits a double holds faithfully (C's `DBL_DIG`): a decimal of this many
/// survives a round trip through a double.
pub const NUMBER_DIGITS: usize = 15;

/// What a `rotate` Grip's target is measured in (`Angle` of `packages/view`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Deg,
    Rad,
}

/// A Grip's kind with the geometry its kind needs, in frame units (`Move` of `packages/view`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Two targets, each moved by the pointer's travel along its own axis.
    Translate,
    /// One unit of the value moves the handle by `axis`.
    Length { axis: [f64; 2] },
    /// The signed angle at `center` from the press to the pointer, positive from +x toward +y.
    Rotate { center: [f64; 2], unit: Unit },
    /// The distance from `center` to the pointer over the distance to the press.
    Scale { center: [f64; 2] },
}

/// A target's own range (`[grip.clamp]`): a Grip has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// An `int` target: the value is rounded to a whole number.
    pub whole: bool,
}

impl Bounds {
    /// These bounds narrowed to `lo...hi` (a param's `in:` range laid over what the types say).
    pub fn within(mut self, lo: f64, hi: f64) -> Bounds {
        self.min = Some(self.min.map_or(lo, |m| m.max(lo)));
        self.max = Some(self.max.map_or(hi, |m| m.min(hi)));
        self
    }
}

/// A drag at a pointer position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub kind: Kind,
    /// The target's value at the press (`[x, y]` for a translate, whose second target is `y`).
    pub v0: [f64; 2],
    /// Where the press was, and where the pointer is now, in the view's frame.
    pub p0: [f64; 2],
    pub p: [f64; 2],
    /// The move's `step:`.
    pub step: Option<f64>,
    /// One for each target (a translate's `x` and `y`; the others use the first).
    pub bounds: [Bounds; 2],
    /// Alt held: the step is suspended.
    pub alt: bool,
}

/// What a drag gives: one number, or the two of a translate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GripValue {
    One(f64),
    Point([f64; 2]),
}

/// A number rounded to a step (a multiple of it counted from `min`, written with the step's
/// decimals) and kept inside `min` and `max`; with no step, to `NUMBER_DIGITS` significant digits
/// when that only removes float noise. `-0` is `0` and a non-finite number is unchanged.
pub fn round_number(n: f64, step: Option<f64>, min: Option<f64>, max: Option<f64>) -> f64 {
    if !n.is_finite() {
        return n;
    }
    if let Some(step) = step.filter(|s| *s != 0.0 && s.is_finite()) {
        let from = min.unwrap_or(0.0);
        let digits = decimals(step).max(min.map_or(0, decimals)).min(100);
        let snapped = from + round_half_up((n - from) / step) * step;
        let mut x = format!("{snapped:.digits$}").parse::<f64>().unwrap_or(f64::NAN);
        // a range whose max is no multiple of the step keeps its max: the snap is clamped back inside
        if let Some(max) = max.filter(|m| x > *m) {
            x = max;
        }
        if let Some(min) = min.filter(|m| x < *m) {
            x = min;
        }
        return if x.is_finite() { x + 0.0 } else { n };
    }
    // only float noise goes: a whole number, or a value the 15-digit form would move by more than a
    // few ulps, is kept as it is
    if n.fract() == 0.0 {
        return n + 0.0;
    }
    let cut = format!("{n:.prec$e}", prec = NUMBER_DIGITS - 1)
        .parse::<f64>()
        .unwrap_or(n);
    if cut.is_finite() && (cut - n).abs() <= 8.0 * f64::EPSILON * n.abs() {
        cut + 0.0
    } else {
        n
    }
}

/// The decimals a number is written with, from its shortest form.
fn decimals(x: f64) -> usize {
    let text = format!("{x:e}");
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let after = mantissa.split_once('.').map_or(0, |(_, d)| d.len()) as i64;
    (after - exponent.parse::<i64>().unwrap_or(0)).max(0) as usize
}

/// Holds `v` to the target's range, then rounds it: to a whole number, to the step, else to the
/// digits a double holds.
fn bound(v: f64, b: Bounds, step: Option<f64>, alt: bool) -> f64 {
    let mut x = v;
    if let Some(min) = b.min {
        x = x.max(min);
    }
    if let Some(max) = b.max {
        x = x.min(max);
    }
    if b.whole {
        return round_half_up(x);
    }
    round_number(x, step.filter(|_| !alt), b.min, b.max)
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// The value a drag gives (`[grip.kinds]`, then `[grip.clamp]`).
pub fn grip_value(d: &Drag) -> GripValue {
    let delta = sub(d.p, d.p0);
    let b = |v: f64, i: usize| bound(v, d.bounds[i], d.step, d.alt);
    match d.kind {
        Kind::Translate => GripValue::Point([b(d.v0[0] + delta[0], 0), b(d.v0[1] + delta[1], 1)]),
        Kind::Length { axis } => GripValue::One(b(d.v0[0] + dot(delta, axis) / dot(axis, axis), 0)),
        Kind::Rotate { center, unit } => {
            let (a, c) = (sub(d.p0, center), sub(d.p, center));
            let angle = atan2(a[0] * c[1] - a[1] * c[0], dot(a, c));
            let turned = match unit {
                Unit::Rad => angle,
                Unit::Deg => angle * 180.0 / std::f64::consts::PI,
            };
            GripValue::One(b(d.v0[0] + turned, 0))
        }
        Kind::Scale { center } => {
            let (a, c) = (sub(d.p0, center), sub(d.p, center));
            let r0 = hypot(a[0], a[1]);
            GripValue::One(b(
                if r0 == 0.0 {
                    d.v0[0]
                } else {
                    d.v0[0] * (hypot(c[0], c[1]) / r0)
                },
                0,
            ))
        }
    }
}
