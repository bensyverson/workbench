//! Rule coverage for MODULES.md, as `coverage.rs` does for LANGUAGE.md: every rule id is tested
//! with a passing and a refusing case (named by the id), or is listed here. Two lists:
//!
//! - `EXEMPT`: rules another phase owns (the parser, the interpreter, a table, advice), with the
//!   owner. Shrinks only when the owner's tests move here.
//! - `PENDING`: rules of stage 2 that are not built yet. Each leaves this list in the commit that
//!   gives it an `ok` and a `bad` test, so what is left is exactly what a fresh agent continues.

use std::collections::BTreeMap;

const SPEC: &str = include_str!("../../../kit/bench/MODULES.md");
const TEST_FILES: &[(&str, &str)] = &[
    ("modules_numbers.rs", include_str!("modules_numbers.rs")),
    ("modules_parts.rs", include_str!("modules_parts.rs")),
    ("modules_names.rs", include_str!("modules_names.rs")),
    ("modules_builders.rs", include_str!("modules_builders.rs")),
    ("modules_language.rs", include_str!("modules_language.rs")),
];

const EXEMPT: &[(&str, &str)] = &[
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
    ("later.list", "a list of what the language lacks"),
];

/// Not built yet: the second half of stage 2 (builders and what reads them) and the names a
/// Program declares.
const PENDING: &[&str] = &[
    "pkg.kinds-nominal",
    "pkg.per-program",
    "name.value",
    "name.pub",
    "name.place",
    "name.text",
    "name.read",
    "typed.declaring-field",
    "typed.per-entry",
    "typed.read",
    "typed.value",
    "typed.value-write",
    "typed.value-list",
    "typed.together",
    "typed.is-a-name",
    "typed.generic",
    "typed.generic-alias",
    "typed.shared",
    "dataname.entry",
    "dataname.in-module",
    "dataname.from-text",
    "dataname.typo",
    "builder.union-list",
    "builder.param",
    "builder.singular",
    "arg.name-union",
    "case.new-name",
    "case.name-map",
    "case.type-var",
    "case.default",
    "case.one-field-binder",
    "step.function",
    "step.new-param",
    "value.fields",
    "value.name",
    "value.holds-functions",
    "program.file",
    "program.no-kind-import",
    "time.build",
    "time.run",
    "time.frozen",
    "time.capture",
    "time.capture-module",
    "time.pure",
    "param.make",
    "param.slider",
    "param.type",
    "param.id",
    "check.list",
    "check.describe",
    "check.site",
    "check.no-site",
    "check.at-copied",
    "check.code",
    "check.reads",
    "check.build-only",
    "check.patterns",
    "file.missing",
    "port.params",
    "port.events",
    "port.last",
    "port.union",
    "port.value",
    "port.event-out",
    "port.time",
    "port.rng",
    "port.no-shared-order",
    "port.union-max",
    "port.out",
    "port.out-path",
    "port.doc",
    "port.shape",
    "settle.builder-equality",
    "settle.optional-list",
    "settle.empty-case",
    "settle.name-where",
    "settle.name-compare",
    "settle.name-union-shape",
    "settle.new-params",
    "settle.typed-binder",
    "settle.value-sources",
    "settle.typed-values",
    "settle.typed-literal",
    "settle.name-from-text",
    "settle.data-strings",
    "settle.data-checked",
    "settle.program-def",
    "settle.value-name",
    "settle.capture-more",
    "settle.build-errors",
    "settle.param-call",
    "settle.param-names",
    "settle.site-paths",
    "settle.reads-results",
    "settle.kit-types",
    "settle.port-shape",
    "settle.port-items",
    "settle.port-names",
    "settle.port-default",
    "settle.out-path",
    "decide.name-vs-local",
    "decide.plain-read",
    "decide.value-write",
    "decide.case-type-var",
    "decide.function-holders",
    "decide.partial-builder",
    "decide.build-only-code",
    "decide.default-clock",
    "decide.rng",
    "decide.time",
    "decide.event-overflow",
    "decide.gpu",
];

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
    for id in oks.keys().chain(bads.keys()) {
        assert!(
            ids.contains(id),
            "a test cites `{id}`, which is not a rule id in MODULES.md"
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
