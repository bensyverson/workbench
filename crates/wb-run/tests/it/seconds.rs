//! Exact run time (the retired JS run module's `seconds.js` rule for reading a float, and its rational text).

use wb_run::Seconds;

fn s(n: i64, d: i64) -> Seconds {
    Seconds::new(n, d).unwrap()
}

#[test]
fn a_float_reads_as_the_small_fraction_it_is_else_the_nearest_microsecond() {
    assert_eq!(Seconds::from_f64(0.25), Some(s(1, 4)));
    assert_eq!(Seconds::from_f64(1.0 / 3.0), Some(s(1, 3)));
    assert_eq!(Seconds::from_f64(1.0 / 60.0), Some(s(1, 60)));
    assert_eq!(Seconds::from_f64(0.007), Some(s(7, 1000)));
    assert_eq!(Seconds::from_f64(0.0012345), Some(s(1235, 1_000_000)));
    for bad in [-0.5, f64::NAN, f64::INFINITY] {
        assert_eq!(Seconds::from_f64(bad), None, "{bad}");
    }
}

#[test]
fn ticks_of_different_periods_meet_exactly() {
    assert_eq!(s(1, 8).times(4), s(1, 30).times(15));
    assert_eq!(s(1, 3).plus(s(1, 6)), Some(s(1, 2)));
    assert!(s(1, 3) < s(334, 1000));
}

#[test]
fn the_text_reads_back_and_bad_text_is_refused() {
    for t in [s(0, 1), s(19, 8), s(1001, 1000)] {
        assert_eq!(Seconds::parse(&t.text()), Some(t));
    }
    assert_eq!(s(2, 4).text(), "1/2");
    assert_eq!(Seconds::parse("3"), Some(s(3, 1)));
    for bad in ["", "1/0", "-1/2", "1.5", "a/b", "1/2/3"] {
        assert_eq!(Seconds::parse(bad), None, "{bad}");
    }
}
