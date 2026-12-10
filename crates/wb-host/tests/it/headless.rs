//! The headless place's settings: the fixed defaults, and `--deny`.

use wb_host::{Capability, DEFAULT_NOW_EPOCH_MS, Settings};

#[test]
fn the_default_clock_is_the_first_of_2026_at_noon_utc() {
    // 2026-01-01T00:00:00Z is 1767225600 s; noon is 43200 s later.
    assert_eq!(DEFAULT_NOW_EPOCH_MS, (1_767_225_600 + 43_200) * 1000);
    let s = Settings::default();
    assert_eq!((s.now_epoch_ms, s.now_offset_minutes), (DEFAULT_NOW_EPOCH_MS, 0));
}

#[test]
fn deny_takes_a_capability_away_and_a_wrong_name_is_refused_with_the_names() {
    let mut s = Settings::default();
    assert!(s.offers().offers(Capability::FileSave));
    s.deny("host.file.save").expect("a capability");
    assert!(s.is_denied(Capability::FileSave));
    assert!(!s.offers().offers(Capability::FileSave));
    assert!(s.offers().offers(Capability::Date), "only the named one");
    let e = s.deny("host.nope").expect_err("unknown").to_string();
    assert!(
        e.contains("host.nope") && e.contains("host.file.pick") && e.contains("host.store"),
        "{e}"
    );
}

#[test]
fn a_denied_list_trims_each_name_and_refuses_an_unknown_one() {
    use wb_host::{Capability, parse_denied};
    assert_eq!(parse_denied("").unwrap(), vec![]);
    assert_eq!(
        parse_denied(" host.date , host.store,").unwrap(),
        vec![Capability::Date, Capability::Store]
    );
    let e = parse_denied("host.date,host.nope").unwrap_err();
    assert_eq!(e.0, "host.nope");
    assert!(e.to_string().contains("host.file.save"), "{e}");
}

// ---- `now at=` and `--now`: an instant with its zone ----

use wb_host::{WallInstant, parse_instant};

#[test]
fn an_instant_reads_utc_and_a_numeric_zone() {
    let z = parse_instant("2026-01-01T12:00:00Z").unwrap();
    assert_eq!(
        z,
        WallInstant {
            epoch_ms: DEFAULT_NOW_EPOCH_MS,
            offset_minutes: 0
        }
    );
    // the same instant, written five hours behind
    let w = parse_instant("2026-01-01T07:00:00-05:00").unwrap();
    assert_eq!(
        w,
        WallInstant {
            epoch_ms: DEFAULT_NOW_EPOCH_MS,
            offset_minutes: -300
        }
    );
    let e = parse_instant("2026-03-08T01:30:00+05:30").unwrap();
    assert_eq!(e.offset_minutes, 330);
    // 2026-03-07T20:00:00Z
    assert_eq!(e.epoch_ms, parse_instant("2026-03-07T20:00:00Z").unwrap().epoch_ms);
}

#[test]
fn an_instant_before_1970_and_a_leap_day_count_right() {
    assert_eq!(parse_instant("1969-12-31T23:59:59Z").unwrap().epoch_ms, -1000);
    assert_eq!(parse_instant("1970-01-01T00:00:00Z").unwrap().epoch_ms, 0);
    // 2024 is a leap year; 2100 is not
    assert!(parse_instant("2024-02-29T00:00:00Z").is_ok());
    assert!(parse_instant("2100-02-29T00:00:00Z").is_err());
    assert_eq!(parse_instant("2000-03-01T00:00:00Z").unwrap().epoch_ms, 951_868_800_000);
}

#[test]
fn a_malformed_instant_is_refused_saying_the_shape() {
    for bad in [
        "",
        "2026-01-01",
        "2026-01-01 12:00:00Z",
        "2026-01-01T12:00:00",
        "2026-13-01T12:00:00Z",
        "2026-02-30T12:00:00Z",
        "2026-01-01T24:00:00Z",
        "2026-01-01T12:60:00Z",
        "2026-01-01T12:00:60Z",
        "2026-01-01T12:00:00+25:00",
        "2026-01-01T12:00:00+0500",
        "26-01-01T12:00:00Z",
        "2026-01-01T12:00:00.5Z",
    ] {
        let e = parse_instant(bad).expect_err(bad);
        assert!(e.contains("yyyy-mm-ddThh:mm:ss"), "{bad}: {e}");
    }
}

#[test]
fn the_text_of_an_instant_reads_back_and_the_settings_take_it() {
    let at = parse_instant("2026-07-04T23:30:15-07:00").unwrap();
    assert_eq!(at.text(), "2026-07-04T23:30:15-07:00");
    assert_eq!(parse_instant(&at.text()).unwrap(), at);
    assert_eq!(
        parse_instant("2026-01-01T12:00:00Z").unwrap().text(),
        "2026-01-01T12:00:00Z"
    );
    let mut s = Settings::default();
    s.set_now("2026-07-04T23:30:15-07:00").unwrap();
    assert_eq!((s.now_epoch_ms, s.now_offset_minutes), (at.epoch_ms, -420));
    assert!(s.set_now("tomorrow").is_err());
    assert_eq!(s.now_offset_minutes, -420, "a refused instant changes nothing");
}

#[test]
fn a_zone_with_a_sign_inside_its_digits_is_not_an_instant() {
    for zone in ["++5:00", "+-5:00", "+05:-9", "+05:+9", "+0 :00"] {
        let text = format!("2026-01-01T12:00:00{zone}");
        assert!(wb_host::parse_instant(&text).is_err(), "{text}");
    }
}
