//! A workbench file builds like any Program file (WORKBENCH.md `[wb.file]`): its `Workbench` chain
//! evaluates to a builder value whose parts, wires, renames, sets and edges hold handles, as tuples
//! `(kind, part, port, name?, field?)` (bench-eval's README, "Handles"). The packages are bench-check's
//! fixtures for the designed camera and the survey.

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program};

const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
const SITE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/site/site.bench");
const ROVER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/rover/rover.bench");
const TALLY: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/tally/tally.bench");
const SURVEY: &str = include_str!("../../../bench-check/tests/fixtures/workbench/survey/survey.bench");

fn built(entry: &str, packages: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut m = MemorySources::new();
    for (n, t) in packages {
        m = m.with_package(n, t);
    }
    let c = check("main.bench", entry, &m);
    assert!(c.ok(), "{:?}", c.codes());
    let b = Program::build(&c, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    b.program
        .programs()
        .into_iter()
        .map(|n| {
            let shown = b.program.program_value(&n).map(|v| v.show()).unwrap_or_default();
            (n, shown)
        })
        .collect()
}

#[test]
fn a_workbench_file_builds_and_its_handles_are_tuples() {
    let all = built(CAMERA, &[("lensbench", LENSBENCH), ("scene", SCENE)]);
    let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
    // Every part `let` is a Program, `pub` or not, and so is the workbench.
    assert_eq!(names, ["design", "stage", "camera"], "{all:?}");
    let camera = &all[2].1;
    // A part is held as a handle, not as its builder value.
    assert!(camera.contains("(\"part\", \"design\", \"\", none, none)"), "{camera}");
    assert!(
        camera.contains("(\"out\", \"design\", \"camera\", none, none)"),
        "{camera}"
    );
    assert!(camera.contains("(\"in\", \"stage\", \"lens\", none, none)"), "{camera}");
    assert!(
        camera.contains("(\"out.field\", \"stage\", \"focusRequest\", none, \"distance\")"),
        "{camera}"
    );
    assert!(
        camera.contains("(\"in.field\", \"design\", \"focusAt\", none, \"to\")"),
        "{camera}"
    );
    assert!(
        camera.contains("(\"frame\", \"design\", \"ahead\", none, none)"),
        "{camera}"
    );
    assert!(
        camera.contains("(\"frame\", \"stage\", \"depth\", none, none)"),
        "{camera}"
    );
}

#[test]
fn a_bare_part_or_view_builds_as_its_cell_case() {
    let all = built(CAMERA, &[("lensbench", LENSBENCH), ("scene", SCENE)]);
    let camera = &all[2].1;
    // `.show(.row(items: [(10, design), ...]))`: the bare part is the `part` case of `Cell`.
    assert!(
        camera.contains("(10, case0((\"part\", \"design\", \"\", none, none)))"),
        "{camera}"
    );
    // A generated view is its own case (`.controls` is the ninth, index 8: `part`, `view` and `stack` come first).
    assert!(camera.contains("(1, case8())"), "{camera}");
}

#[test]
fn a_port_per_declared_name_names_the_declared_name() {
    let all = built(SURVEY, &[("site", SITE), ("rover", ROVER), ("tally", TALLY)]);
    let survey = &all.iter().find(|(n, _)| n == "survey").expect("survey").1;
    assert!(
        survey.contains("(\"in\", \"ground\", \"probe\", \"scout\", none)"),
        "{survey}"
    );
    assert!(
        survey.contains("(\"out.field\", \"ground\", \"taken\", none, \"worth\")"),
        "{survey}"
    );
    // A slider is the param itself, `to: reachSlider`, held in the `real` case of `Sink`.
    assert!(survey.contains("(\"frame\", \"log\", \"c\", none, none)"), "{survey}");
}
