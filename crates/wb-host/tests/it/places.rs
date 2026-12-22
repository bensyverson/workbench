//! Which places refuse what a set uses (bench/HOST.md `[host.by-use]`).

use wb_base::{Value, parse};
use wb_host::{Capability, CapabilitySet, places};

fn models(each: &[&str]) -> Vec<Value> {
    each.iter().map(|m| parse(m).expect("JSON")).collect()
}

#[test]
fn a_set_every_place_performs_has_no_lines() {
    let set: CapabilitySet = [Capability::Date, Capability::FileSave].into_iter().collect();
    assert!(places(&set, &[]).lines().is_empty());
    assert!(places(&CapabilitySet::new(), &[]).lines().is_empty());
}

#[test]
fn each_place_names_what_it_cannot_perform() {
    let set: CapabilitySet = [Capability::NetCall, Capability::Model, Capability::Tool]
        .into_iter()
        .collect();
    let found = places(&set, &models(&[r#"{"tier": "fast", "search": false}"#]));
    assert_eq!(
        found.lines(),
        [
            "refused on a plain page: host.net.call, host.model, host.tool",
            "refused in a Claude artifact: host.net.call",
            "refused by `wb run --live`: host.tool",
        ]
    );
}

#[test]
fn a_model_that_must_not_fall_back_or_searches_is_named_by_its_scope() {
    let set: CapabilitySet = [Capability::Model].into_iter().collect();
    let found = places(
        &set,
        &models(&[
            r#"{"tier": "fast", "search": false, "prefer": "near", "fallback": "refuse"}"#,
            r#"{"tier": "best", "search": true, "prefer": "far", "fallback": "tier"}"#,
            r#"{"tier": "balanced", "search": false, "prefer": "far", "fallback": "tier"}"#,
        ]),
    );
    assert_eq!(
        found.lines(),
        [
            "refused on a plain page: host.model",
            "refused in a Claude artifact: host.model near only",
            "refused by `wb run --live`: host.model best, preferring far with search",
            "in a Claude artifact its own model answers for far",
        ]
    );
    assert_eq!(found.page_lines().len(), 3);
}
