//! Rule coverage for VIEWS.md, as `coverage_modules.rs` does for MODULES.md: every rule id has a
//! passing and a refusing test (an `ok!` and a `bad!` naming it, in the files below), or is listed
//! with the phase that owns it. Two lists:
//!
//! - `EXEMPT`: rules the checker does not own, with the owner (wb-ui, the render check, a table).
//!   Shrinks only when the owner's tests move here.
//! - `PENDING`: rules of the checker that are not built yet. Each leaves this list in the commit
//!   that gives it an `ok` and a `bad` test, so what is left is exactly what a fresh agent
//!   continues.

use std::collections::BTreeMap;

const SPEC: &str = include_str!("../../../../bench/VIEWS.md");
const TEST_FILES: &[(&str, &str)] = &[
    ("views_paths.rs", include_str!("views_paths.rs")),
    ("views_decls.rs", include_str!("views_decls.rs")),
    ("views_actions.rs", include_str!("views_actions.rs")),
    ("image_node.rs", include_str!("image_node.rs")),
    // A built UI is run time: bench-eval's `ok!` and `bad!` read each entry as a host does.
    (
        "bench-eval views_decls.rs",
        include_str!("../../../bench-eval/tests/it/views_decls.rs"),
    ),
    // Write-back is run time: bench-eval's `ok!` and `bad!` build a Program and write into it.
    (
        "bench-eval views_paths.rs",
        include_str!("../../../bench-eval/tests/it/views_paths.rs"),
    ),
];

const EXEMPT: &[(&str, &str)] = &[
    (
        "action.serves",
        "which workbenches the rules serve: the dogfood legs and the review",
    ),
    (
        "action.file",
        "wb-core: the page saves the file and zips what the platform refuses",
    ),
    ("action.page", "wb-core: the Run pane's Actions section"),
    ("action.failures", "wb-core: a failure is shown beside its button"),
    (
        "ui.serves",
        "which workbenches the rules serve: the dogfood legs and the review",
    ),
    ("paper.light", "wb-ui's static stylesheet"),
    (
        "render.check",
        "the render check (leaf `check`): it runs views and panels, which the checker does not",
    ),
    ("render.total", "W001: a trap in a view, the render check's"),
    (
        "render.decides-nothing",
        "advice to authors: nothing refuses a view that decides",
    ),
    ("node.key", "G008: two siblings with one key, the render check's"),
    (
        "node.reserved",
        "a pointer to `[image.node]` and `[gpu.surface]`: both nodes are built, nothing is reserved",
    ),
    (
        "image.draw",
        "wb-ui and web/dom.js: the canvas, its size, and pixels sent when changed",
    ),
    ("image.size", "W016: a size the bytes do not make, the render check's"),
    ("image.shot", "wb-core: `shot` writes each image's pixels as a PNG"),
    (
        "attr.misplaced",
        "W007: an attribute on a tag that does not take it, found on rendered nodes by the render check",
    ),
    (
        "land.units",
        "wb-ui lays geometry out in frame units; nothing the checker reads",
    ),
    ("land.root", "W007: the one `.svg` root, the render check's"),
    ("land.y", "wb-ui flips the geometry; the checker holds the `YAxis` enum"),
    ("land.at", "W007: `at` where there is no frame, the render check's"),
    ("land.extent", "wb-ui keeps the extent while a pointer is held"),
    ("land.mirror", "stacks (leaf `4jWnye`)"),
    (
        "land.overlap",
        "W019: two lifted texts that cross in a 240 px pane, the render check's (wb-ui land.rs)",
    ),
    (
        "gesture.delivered",
        "run time: every record sent is delivered (wb-ui, wb-run)",
    ),
    ("gesture.release", "wb-ui's pointer handling"),
    ("grip.handle", "W007: a Grip in an unframed view, the render check's"),
    (
        "grip.clamp",
        "wb-ui: the value a drag gives is held and rounded at run time",
    ),
    ("grip.drag", "wb-ui: a drag previews, commits once and can be cancelled"),
    (
        "grip.disabled",
        "wb-ui draws a handle disabled when write-back refuses (H011)",
    ),
    (
        "grip.cue",
        "wb-ui marks each handle with its axis and the page shows the cursor and the held ring",
    ),
    (
        "control.keys",
        "S121 is a warning of the composition; key routing is the page's",
    ),
    (
        "control.devices",
        "wb-ui: MIDI and gamepad are pure functions of the declaration",
    ),
    (
        "control.refused",
        "N012: a record outside its type's range, refused at run time",
    ),
    ("control.generated", "wb-ui draws the generated `controls` view"),
    ("drag.point", "wb-ui: the drag's frame point"),
    ("drag.skip", "wb-ui: the drag's target search"),
    ("ui.unlowered", "parked: nothing builds the custom element"),
    ("panel.props", "G002: a prop the box does not take, the render check's"),
    ("panel.sizes", "G005: `scroll` with no height, the render check's"),
    ("panel.page", "wb-ui draws a solved panel"),
];

/// Rules of the checker not built yet: none; a rule joins this list only when a new one is added to
/// VIEWS.md before its tests.
const PENDING: &[&str] = &[];

fn rule_ids() -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut rest = SPEC;
    while let Some(i) = rest.find("**[") {
        rest = &rest[i + 3..];
        let Some(j) = rest.find("]**") else { break };
        let id = &rest[..j];
        if !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
            && !ids.contains(&id.to_string())
        {
            ids.push(id.to_string());
        }
    }
    ids
}

/// Rule ids named by the test macros of the files above.
fn tested() -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    let (mut oks, mut bads) = (BTreeMap::new(), BTreeMap::new());
    for (_, text) in TEST_FILES {
        for (mac, is_ok) in [("ok!(", true), ("bad!(", false)] {
            let mut rest: &str = text;
            while let Some(i) = rest.find(mac) {
                let at_line_start = i == 0 || rest[..i].ends_with('\n');
                rest = &rest[i + mac.len()..];
                if !at_line_start {
                    continue;
                }
                let id = rest
                    .split(',')
                    .nth(1)
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .unwrap_or_default();
                let map = if is_ok { &mut oks } else { &mut bads };
                *map.entry(id).or_insert(0) += 1;
            }
        }
    }
    (oks, bads)
}

#[test]
fn every_view_rule_is_tested_exempt_or_pending() {
    let (oks, bads) = tested();
    let ids = rule_ids();
    let mut missing: Vec<String> = Vec::new();
    for id in &ids {
        if EXEMPT.iter().any(|(e, _)| e == id) {
            continue;
        }
        if !(oks.contains_key(id) && bads.contains_key(id)) {
            missing.push(id.clone());
        }
    }
    let pending: Vec<String> = PENDING.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        missing, pending,
        "PENDING must list exactly the rules without both an ok and a bad test"
    );
}

#[test]
fn lists_and_tests_name_real_rules() {
    let ids = rule_ids();
    for (e, _) in EXEMPT {
        assert!(ids.contains(&e.to_string()), "exempt id {e} is not in VIEWS.md");
    }
    for p in PENDING {
        assert!(ids.contains(&p.to_string()), "pending id {p} is not in VIEWS.md");
    }
    let (oks, bads) = tested();
    for id in oks.keys().chain(bads.keys()) {
        assert!(
            ids.contains(id),
            "a test cites `{id}`, which is not a rule id in VIEWS.md"
        );
    }
    for (e, _) in EXEMPT {
        assert!(
            !(oks.contains_key(*e) && bads.contains_key(*e)),
            "{e} is tested with ok and bad: remove it from EXEMPT"
        );
    }
}

#[test]
fn the_spec_has_the_ids_this_test_expects() {
    assert!(rule_ids().len() >= 60, "{} ids", rule_ids().len());
}
