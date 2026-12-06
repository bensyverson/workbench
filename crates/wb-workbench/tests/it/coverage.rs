//! Every rule of WORKBENCH.md that this crate owns is named by a test (`[wb.<id>]` in a test file's
//! comments), so a rule that gains no test shows up here. The other rules are bench-check's
//! (`tests/coverage_modules.rs`) and wb-run's.

const OWNED: &[&str] = &[
    "wb.required-input",
    "wb.wire-fit",
    "wb.one-wire",
    "wb.self-loop",
    "wb.wire-options",
    "wb.rename",
    "wb.set",
    "wb.clock",
    "wb.part-clock",
    "wb.param-wire",
    "wb.frames",
    "wb.edge",
    "wb.units",
    "wb.untagged",
    "wb.frame-path",
    "wb.page-text",
];

const FILES: &[&str] = &[
    include_str!("wires.rs"),
    include_str!("rules.rs"),
    include_str!("frames.rs"),
    include_str!("page.rs"),
];

const SPEC: &str = include_str!("../../../../kit/bench/WORKBENCH.md");

#[test]
fn every_owned_rule_is_in_the_spec_and_named_by_a_test() {
    for id in OWNED {
        assert!(
            SPEC.contains(&format!("**[{id}]**")),
            "{id} is not a rule of WORKBENCH.md"
        );
        assert!(
            FILES.iter().any(|f| f.contains(&format!("[{id}]"))),
            "no test names [{id}]"
        );
    }
}
