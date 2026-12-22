//! Refusing up front (`[host.refuse-up-front]`): a missing call refuses, a missing input or effect is a Run anyway.

use bench_check::{Checked, LanguageInfo};
use wb_host::{ArtifactNeed, Capability, CapabilitySet, DEFS, Def, Kind, Offered, Offers, Place};

fn never(_: &Checked, _: &LanguageInfo) -> bool {
    false
}

fn only(page: bool, artifact: bool, headless: bool) -> Offered {
    Offered {
        page,
        artifact,
        headless,
    }
}

/// A table where `Store` is a call only the page offers, `Date` an input only headless offers, `FileSave` an effect
/// nobody offers in an artifact.
fn table() -> [Def; 3] {
    let row = |cap, kind, offered| Def {
        cap,
        kind,
        offered,
        live: true,
        artifact: &[],
        without: "it does less",
        headless_default: "",
        find: never,
    };
    [
        row(Capability::Store, Kind::Call, only(true, false, false)),
        row(Capability::Date, Kind::Input, only(false, false, true)),
        row(Capability::FileSave, Kind::Effect, only(true, false, true)),
    ]
}

fn set(caps: &[Capability]) -> CapabilitySet {
    caps.iter().copied().collect()
}

#[test]
fn a_missing_call_refuses_the_run_and_names_the_capability_and_where_it_is_offered() {
    let defs = table();
    let d = Offers::with_defs(Place::Headless, &defs).decide(&set(&[Capability::Store]));
    assert!(d.is_refused());
    assert_eq!(d.refused, vec![Capability::Store]);
    let why = d.refusal.expect("a refusal");
    assert!(why.contains("`host.store`"), "{why}");
    assert!(why.contains("offered in the page in a browser"), "{why}");
    assert!(
        why.starts_with("headless `wb run` does not offer"),
        "the place that refuses is named: {why}"
    );
}

#[test]
fn a_missing_input_or_effect_is_a_run_anyway_never_a_refusal() {
    let defs = table();
    let d = Offers::with_defs(Place::Artifact, &defs).decide(&set(&[Capability::Date, Capability::FileSave]));
    assert!(!d.is_refused());
    assert_eq!(d.anyway, vec![Capability::Date, Capability::FileSave]);
    assert!(d.refusal.is_none());
    assert_eq!(d.anyway_notes.len(), 2);
    assert!(d.anyway_notes[0].contains("host.date") && d.anyway_notes[0].contains("it does less"));
}

#[test]
fn what_a_place_offers_runs_clear() {
    let defs = table();
    let d = Offers::with_defs(Place::Page, &defs).decide(&set(&[Capability::Store, Capability::FileSave]));
    assert!(d.is_clear());
}

#[test]
fn the_real_table_offers_every_stage_two_capability_everywhere() {
    // `host.net.call`, `host.model` and `host.tool` are stage 8's, not offered in every place (`tests/it/net.rs`, `ask.rs`,
    // `tool.rs`)
    let all: CapabilitySet = Capability::ALL
        .into_iter()
        .filter(|c| !matches!(c, Capability::NetCall | Capability::Model | Capability::Tool))
        .collect();
    for p in Place::ALL {
        assert!(Offers::new(p).decide(&all).is_clear(), "{p:?}");
    }
}

#[test]
fn a_denied_input_gets_a_run_anyway_and_a_denied_call_refuses_saying_it_was_denied() {
    let mut o = Offers::new(Place::Page);
    o.deny(Capability::Date);
    let d = o.decide(&set(&[Capability::Date]));
    assert_eq!(d.anyway, vec![Capability::Date]);
    assert!(d.refused.is_empty());

    let mut defs = DEFS;
    defs[1].kind = Kind::Call;
    let mut o = Offers::with_defs(Place::Page, &defs);
    o.deny(Capability::Date);
    let d = o.decide(&set(&[Capability::Date]));
    assert!(d.refusal.expect("refused").contains("denied for this run"));
}

#[test]
fn the_artifact_needs_come_from_the_set_once_each_in_order() {
    assert!(set(&[]).artifact_needs(&DEFS).is_empty());
    assert_eq!(
        set(&[Capability::FileSave]).artifact_needs(&DEFS),
        vec![ArtifactNeed::Downloads]
    );
    let both = set(&[Capability::Store, Capability::FileSave, Capability::Date]).artifact_needs(&DEFS);
    assert_eq!(
        both,
        vec![ArtifactNeed::Downloads, ArtifactNeed::Db, ArtifactNeed::User]
    );
}
