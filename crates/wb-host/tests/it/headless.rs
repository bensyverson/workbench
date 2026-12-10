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
