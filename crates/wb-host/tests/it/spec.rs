//! Every `[host.<rule>]` the crates cite is a rule of bench/HOST.md, so that an edit of the spec cannot lose one.

use std::collections::BTreeSet;
use std::path::Path;

const SPEC: &str = include_str!("../../../../bench/HOST.md");

/// The `host.<name>` ids that follow `open` in `text`, each up to its `]`.
fn ids<'t>(text: &'t str, open: &str) -> BTreeSet<&'t str> {
    text.split(open)
        .skip(1)
        .filter_map(|rest| rest.split_once(']'))
        .map(|(id, _)| id)
        .filter(|id| id.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'))
        .collect()
}

fn sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).expect("a folder of the crates").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push_str(&std::fs::read_to_string(&path).expect("a source file"));
        }
    }
}

#[test]
fn every_host_rule_the_crates_cite_is_in_the_spec() {
    let mut cited_in = String::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), &mut cited_in);
    let cited = ids(&cited_in, "[host.");
    assert!(cited.len() > 20, "the sources were read: {cited:?}");
    let defined = ids(SPEC, "**[host.");
    let lost: Vec<_> = cited.difference(&defined).collect();
    assert!(lost.is_empty(), "cited and not in bench/HOST.md: {lost:?}");
}
