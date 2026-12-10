//! Rule coverage for MODULES.md, as `coverage.rs` does for LANGUAGE.md: every rule id is tested
//! with a passing and a refusing case (named by the id), or is listed here. Two lists:
//!
//! - `EXEMPT`: rules another phase owns (the parser, the interpreter, a table, advice), with the
//!   owner. Shrinks only when the owner's tests move here.
//! - `PENDING`: rules of stage 2 that are not built yet. Each leaves this list in the commit that
//!   gives it an `ok` and a `bad` test, so what is left is exactly what a fresh agent continues.

use std::collections::BTreeMap;

const SPEC: &str = include_str!("../../../../bench/MODULES.md");
/// The workbench file reference (stage 4): its `[wb.*]` rules are covered the same way, below.
const WB_SPEC: &str = include_str!("../../../../bench/WORKBENCH.md");
const TEST_FILES: &[(&str, &str)] = &[
    ("modules_numbers.rs", include_str!("modules_numbers.rs")),
    ("modules_parts.rs", include_str!("modules_parts.rs")),
    ("modules_names.rs", include_str!("modules_names.rs")),
    ("modules_builders.rs", include_str!("modules_builders.rs")),
    ("modules_language.rs", include_str!("modules_language.rs")),
    ("modules_programs.rs", include_str!("modules_programs.rs")),
    ("modules_typed.rs", include_str!("modules_typed.rs")),
    ("modules_cases.rs", include_str!("modules_cases.rs")),
    ("modules_values.rs", include_str!("modules_values.rs")),
    ("modules_steps.rs", include_str!("modules_steps.rs")),
    ("modules_data.rs", include_str!("modules_data.rs")),
    ("modules_params.rs", include_str!("modules_params.rs")),
    ("modules_check.rs", include_str!("modules_check.rs")),
    ("modules_time.rs", include_str!("modules_time.rs")),
    ("modules_ports.rs", include_str!("modules_ports.rs")),
    ("modules_frames.rs", include_str!("modules_frames.rs")),
    ("modules_workbench.rs", include_str!("modules_workbench.rs")),
    // Build time is bench-eval's: its `ok!` and `bad!` build and run a Program.
    (
        "bench-eval modules_build.rs",
        include_str!("../../../bench-eval/tests/it/modules_build.rs"),
    ),
    // `[decide.gpu]`'s slot check is bench-ir's (it lowers, which the checker cannot ask of it).
    (
        "bench-ir decide_gpu.rs",
        include_str!("../../../bench-ir/tests/it/decide_gpu.rs"),
    ),
    // The run-time rules are wb-run's: its `ok!` and `bad!` start a run and play it.
    (
        "wb-run modules_run.rs",
        include_str!("../../../wb-run/tests/it/modules_run.rs"),
    ),
];

const EXEMPT: &[(&str, &str)] = &[
    (
        "pkg.targets",
        "the manifest and `wb check`, not the module checker: wb-package's manifest tests and wb-cli's target_profiles.rs",
    ),
    (
        "frame.ports",
        "the composition: tags are compared on ports by wb-workbench (leaf 3UM9Wl); bench-check keeps each tag (`CheckedFile::tags`)",
    ),
    (
        "frame.extent",
        "stage 3's views: a frame's extent is read by stacks, `fit` and `stretch`",
    ),
    (
        "mod.guarantee",
        "the promise the whole checker serves; the interpreter holds the run side",
    ),
    (
        "mod.serves",
        "which workbenches the rules serve: the trial legs and the review",
    ),
    (
        "mod.order",
        "parser: E016 puts a `use` first (bench-syntax tests/modules.rs and ast.rs)",
    ),
    (
        "settle.mod-words",
        "parser: bench-syntax tests/modules.rs (the words are words only where the spec says)",
    ),
    (
        "lang.program-not-copied",
        "advice: keep in the state only what running changes; no check can tell",
    ),
    (
        "port.no-shared-order",
        "guidance: nothing refuses two event inputs; a union list is how a module keeps their order",
    ),
    ("later.list", "a list of what the language lacks"),
    (
        "builder.singular",
        "advice, as fail.prefer-optional is: nothing refuses a plural field name",
    ),
];

/// Not built yet: the second half of stage 2 (builders and what reads them) and the names a
/// Program declares.
const PENDING: &[&str] = &[];

fn rule_ids() -> Vec<String> {
    rule_ids_of(SPEC)
}

fn rule_ids_of(spec: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut rest = spec;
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

/// Rule ids named by the test macros of the module test files.
fn tested() -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    let (mut oks, mut bads) = (BTreeMap::new(), BTreeMap::new());
    for (_, text) in TEST_FILES {
        for (mac, is_ok) in [
            ("ok!(", true),
            ("bad!(", false),
            ("ok_files!(", true),
            ("bad_files!(", false),
            ("ok_pkg!(", true),
            ("bad_pkg!(", false),
            ("ok_data!(", true),
            ("bad_data!(", false),
        ] {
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
fn every_module_rule_is_tested_exempt_or_pending() {
    let (oks, bads) = tested();
    let ids = rule_ids();
    let mut missing: Vec<String> = Vec::new();
    let (mut covered, mut exempt) = (0, 0);
    for id in &ids {
        if EXEMPT.iter().any(|(e, _)| e == id) {
            exempt += 1;
        } else if oks.contains_key(id) && bads.contains_key(id) {
            covered += 1;
        } else {
            missing.push(id.clone());
        }
    }
    let pending: Vec<String> = PENDING.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        missing, pending,
        "PENDING must list exactly the rules without both an ok and a bad test"
    );
    eprintln!(
        "module rules: {} total, {covered} tested with ok and bad, {exempt} owned by another phase, {} pending",
        ids.len(),
        pending.len()
    );
}

#[test]
fn lists_and_tests_name_real_rules() {
    let ids = rule_ids();
    for (e, _) in EXEMPT {
        assert!(ids.contains(&e.to_string()), "exempt id {e} is not in MODULES.md");
    }
    for p in PENDING {
        assert!(ids.contains(&p.to_string()), "pending id {p} is not in MODULES.md");
    }
    let (oks, bads) = tested();
    let wb = rule_ids_of(WB_SPEC);
    for id in oks.keys().chain(bads.keys()) {
        assert!(
            ids.contains(id) || wb.contains(id),
            "a test cites `{id}`, which is not a rule id in MODULES.md or WORKBENCH.md"
        );
    }
    for p in PENDING {
        assert!(
            !(oks.contains_key(*p) && bads.contains_key(*p)),
            "{p} is tested with ok and bad: remove it from PENDING"
        );
    }
}

#[test]
fn the_spec_has_the_ids_this_test_expects() {
    assert!(rule_ids().len() >= 150, "{} ids", rule_ids().len());
}

/// WORKBENCH.md's rules that bench-check does not test, with who does. The composition (wires that fit,
/// loops, edges that connect, the queue's size) is `wb-workbench`'s check, leaf `3UM9Wl`; the run's
/// rules are wb-run's.
const WB_EXEMPT: &[(&str, &str)] = &[
    (
        "wb.page-book",
        "the .book cell is drawn by the Book pane, not built yet (AdtNby, second half)",
    ),
    (
        "wb.serves",
        "which workbenches the rules serve: the dogfood legs and the review",
    ),
    ("wb.check", "the composition check itself: wb-workbench (leaf 3UM9Wl)"),
    (
        "wb.required-input",
        "S113: an unwired input is the composition's (leaf 3UM9Wl)",
    ),
    (
        "wb.name-on-arrival",
        "a record that arrives is checked at delivery: wb-run",
    ),
    (
        "wb.wire-fit",
        "S201 to S212: two ports fit exactly, the composition's (leaf 3UM9Wl)",
    ),
    (
        "wb.one-wire",
        "S112: an input takes one wire, the composition's (leaf 3UM9Wl)",
    ),
    (
        "wb.self-loop",
        "S114 and S115: loops need a delayed wire, the composition's (leaf 3UM9Wl)",
    ),
    (
        "wb.wire-options",
        "S102 and S116: `overflow:` and queue sizes, the composition's (leaf 3UM9Wl)",
    ),
    ("wb.part-clock", "S128: a part's clock, the composition's (leaf 3UM9Wl)"),
    (
        "wb.param-wire",
        "S201, S112, S117, S118 and S102 on a param wire: the composition's, tests/rules.rs of wb-workbench",
    ),
    (
        "wb.instant-zero",
        "the composed run's first instant: wb-run (leaf 3UM9Wl)",
    ),
    (
        "wb.order",
        "wire order within an instant: the composed run (leaf 3UM9Wl)",
    ),
    (
        "wb.frames",
        "conversion along the frames' path: the composition (leaf 3UM9Wl)",
    ),
    (
        "wb.untagged",
        "S252: a tagged port into an untagged one, the composition's (leaf 3UM9Wl)",
    ),
    (
        "wb.frame-path",
        "S251, S253 to S255: frame paths, the composition's (leaf 3UM9Wl)",
    ),
    (
        "wb.page-text",
        "S405: a part's cell needs its `text`, the composition's (leaf 3UM9Wl)",
    ),
    ("wb.log", "an unwired event input fed from a run's log: wb-run"),
    (
        "wb.audio",
        "a composed run's sound: wb-run tests/it/composed_audio.rs and wb-core tests/it/bench_audio.rs (leaf bZwztV)",
    ),
    ("wb.codes", "the codes table"),
];

#[test]
fn every_workbench_rule_is_tested_or_exempt() {
    let (oks, bads) = tested();
    let missing: Vec<String> = rule_ids_of(WB_SPEC)
        .into_iter()
        .filter(|id| !WB_EXEMPT.iter().any(|(e, _)| e == id))
        .filter(|id| !(oks.contains_key(id) && bads.contains_key(id)))
        .collect();
    assert!(
        missing.is_empty(),
        "WORKBENCH.md rules with no ok and bad test, and not exempt: {missing:?}"
    );
}

#[test]
fn workbench_exemptions_name_real_rules_and_none_is_tested_twice_over() {
    let ids = rule_ids_of(WB_SPEC);
    let (oks, bads) = tested();
    for (e, _) in WB_EXEMPT {
        assert!(ids.contains(&e.to_string()), "exempt id {e} is not in WORKBENCH.md");
        assert!(
            !(oks.contains_key(*e) && bads.contains_key(*e)),
            "{e} is tested with ok and bad: remove it from WB_EXEMPT"
        );
    }
}
