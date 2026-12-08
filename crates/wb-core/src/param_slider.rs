//! How a param's range input maps its travel to the param's value (`[param.curve]`). A linear slider's travel is the
//! value itself, continuous (a step from the minimum would snap a value like 43.27 to the nearest grid line); a log
//! slider's travel runs 0 to [`TRAVEL`] along the curve, so a range of decades is reachable by hand. A value a drag
//! makes is rounded to a number a person can read, since the drag lands on whatever float the pointer's pixel gives.

use wb_run::composed::ParamCurve;

/// The far end of a log slider's travel: its steps along the curve.
pub const TRAVEL: f64 = 1000.0;

/// The `min`, `max` and `step` of the range input.
pub fn input_attrs(range: (f64, f64), curve: ParamCurve, int: bool) -> [String; 3] {
    match curve {
        ParamCurve::Log => ["0".to_owned(), format!("{TRAVEL}"), "1".to_owned()],
        ParamCurve::Linear => [
            format!("{}", range.0),
            format!("{}", range.1),
            if int { "1".to_owned() } else { "any".to_owned() },
        ],
    }
}

/// The range input's value for the param's value `v`.
pub fn position(v: f64, range: (f64, f64), curve: ParamCurve) -> f64 {
    match curve {
        ParamCurve::Linear => v,
        ParamCurve::Log => {
            let (lo, hi) = range;
            if lo > 0.0 && hi > lo && v > 0.0 {
                (TRAVEL * (v / lo).ln() / (hi / lo).ln()).clamp(0.0, TRAVEL)
            } else {
                0.0
            }
        }
    }
}

/// The param's value for the range input's value `at`: along the curve, rounded to a readable number and held to
/// the range.
pub fn value_at(at: f64, range: (f64, f64), curve: ParamCurve, int: bool) -> f64 {
    let (lo, hi) = (range.0.min(range.1), range.0.max(range.1));
    let raw = match curve {
        ParamCurve::Linear => at,
        ParamCurve::Log if lo > 0.0 => lo * (hi / lo).powf((at / TRAVEL).clamp(0.0, 1.0)),
        ParamCurve::Log => at,
    };
    let v = if int {
        raw.round()
    } else {
        match curve {
            ParamCurve::Log => significant(raw, 4),
            ParamCurve::Linear => to_unit(raw, 10f64.powf((hi - lo).log10().floor() - 4.0)),
        }
    };
    v.clamp(lo, hi)
}

/// `v` to `digits` significant digits.
fn significant(v: f64, digits: i32) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    to_unit(v, 10f64.powf(v.abs().log10().floor() - f64::from(digits - 1)))
}

/// `v` to the nearest multiple of `unit`, written as the shortest decimal (no `43.269999999`).
fn to_unit(v: f64, unit: f64) -> f64 {
    if !unit.is_finite() || unit <= 0.0 {
        return v;
    }
    let decimals = (-unit.log10()).ceil().max(0.0) as usize;
    format!("{:.decimals$}", (v / unit).round() * unit).parse().unwrap_or(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIST: (f64, f64) = (150.0, 1_000_000.0);

    #[test]
    fn a_log_slider_runs_zero_to_travel_and_its_ends_are_the_range() {
        assert_eq!(input_attrs(DIST, ParamCurve::Log, false), ["0", "1000", "1"]);
        assert_eq!(value_at(0.0, DIST, ParamCurve::Log, false), 150.0);
        assert_eq!(value_at(TRAVEL, DIST, ParamCurve::Log, false), 1_000_000.0);
    }

    #[test]
    fn a_log_slider_gives_equal_travel_an_equal_ratio() {
        let a = value_at(250.0, DIST, ParamCurve::Log, false);
        let b = value_at(500.0, DIST, ParamCurve::Log, false);
        assert!((b / a - a / 150.0).abs() < 0.01 * a / 150.0, "{a} {b}");
        assert!((position(b, DIST, ParamCurve::Log) - 500.0).abs() < 1.0);
    }

    #[test]
    fn a_log_value_keeps_four_significant_digits() {
        assert_eq!(value_at(250.0, DIST, ParamCurve::Log, false), 1355.0);
    }

    #[test]
    fn a_linear_slider_is_continuous_and_rounds_to_five_digits_of_its_span() {
        assert_eq!(
            input_attrs((5.0, 120.0), ParamCurve::Linear, false),
            ["5", "120", "any"]
        );
        assert_eq!(value_at(43.27, (5.0, 120.0), ParamCurve::Linear, false), 43.27);
        assert_eq!(value_at(59.973_123_45, (5.0, 120.0), ParamCurve::Linear, false), 59.97);
        assert_eq!(position(43.27, (5.0, 120.0), ParamCurve::Linear), 43.27);
    }

    #[test]
    fn a_whole_number_param_steps_by_one() {
        assert_eq!(input_attrs((1.0, 16.0), ParamCurve::Linear, true)[2], "1");
        assert_eq!(value_at(3.4, (1.0, 16.0), ParamCurve::Linear, true), 3.0);
    }

    #[test]
    fn a_value_is_held_to_the_range() {
        assert_eq!(value_at(2000.0, DIST, ParamCurve::Log, false), 1_000_000.0);
        assert_eq!(value_at(-5.0, (0.7, 22.0), ParamCurve::Linear, false), 0.7);
    }
}
