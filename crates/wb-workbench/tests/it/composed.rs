//! The designed camera and the survey (bench-check's fixtures over the dogfood kits' packages) compose
//! with no finding, and their composed records are what the goldens say (criterion Ro1). The goldens
//! are written by hand-reviewed runs: `WB_WRITE_GOLDEN=1 cargo test -p wb-workbench --test it composed`.

use crate::common;
use common::*;
use wb_workbench::Composition;

const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
const SITE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/site/site.bench");
const ROVER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/rover/rover.bench");
const TALLY: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/tally/tally.bench");
const SURVEY: &str = include_str!("../../../bench-check/tests/fixtures/workbench/survey/survey.bench");

fn camera() -> Composition {
    let m = bench_check::MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE);
    compose_in(&m, CAMERA, "camera")
}

fn survey() -> Composition {
    let m = bench_check::MemorySources::new()
        .with_package("site", SITE)
        .with_package("rover", ROVER)
        .with_package("tally", TALLY);
    compose_in(&m, SURVEY, "survey")
}

fn golden(name: &str, c: &Composition) {
    let text = c.record.as_ref().expect("a composed record").to_text();
    let path = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("WB_WRITE_GOLDEN").is_ok() {
        std::fs::write(&path, &text).expect("write the golden");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no golden at {path}"));
    assert_eq!(text, want, "the composed record of `{name}` is not its golden");
}

#[test]
fn the_designed_camera_composes_clean() {
    let c = camera();
    clean(&c);
    assert!(c.record.is_some());
}

#[test]
fn the_survey_composes_clean() {
    let c = survey();
    clean(&c);
    assert!(c.record.is_some());
}

#[test]
fn the_camera_plans_millimeters_into_meters_and_back() {
    let c = camera();
    let r = c.record.as_ref().expect("a record");
    // The lens's `focus` is a point in mm ahead; the scene's, meters deep: x0.001, no offset. `focal`
    // and `sensor` are the shared unit `mm` on both sides: no conversion.
    let w = &r.wires[0];
    assert_eq!(w.conversions.len(), 1, "{:?}", w.conversions);
    assert_eq!(
        w.conversions[0].text,
        "focus: design.ahead -> stage.depth, point, x0.001 +0"
    );
    // The way back runs the edge backward: meters deep to mm ahead.
    let back = &r.wires[1];
    assert!(back.delay);
    assert_eq!(back.renames, [("distance".to_string(), "to".to_string())]);
    assert_eq!(
        back.conversions[0].text,
        "to: stage.depth -> design.ahead, point, x1000 +0"
    );
    // The lens steps before the scene: the delayed wire is read from the instant before.
    assert_eq!(r.order, ["design", "stage"]);
}

#[test]
fn the_survey_plans_its_wires_and_edges() {
    let c = survey();
    let r = c.record.as_ref().expect("a record");
    // A port per declared name, a field renamed, and a value output into a value input.
    assert_eq!(r.wires[0].to, "ground.in.probe.scout");
    assert_eq!(r.wires[1].renames, [("worth".to_string(), "points".to_string())]);
    // The tally takes the site's four a step and steps on demand: nothing can wait.
    let q = r.wires[1].queue.as_ref().expect("a queue bound");
    assert_eq!((q.bound, q.max), (4, 4));
    // Nothing a wire carries is tagged in these packages, so no conversion is planned; the two edges
    // are still recorded.
    assert!(r.wires.iter().all(|w| w.conversions.is_empty()));
    assert_eq!(r.edges.len(), 2);
    assert_eq!(r.order, ["scout", "ground", "log"]);
}

#[test]
fn the_camera_matches_its_golden() {
    golden("camera", &camera());
}

#[test]
fn the_survey_matches_its_golden() {
    golden("survey", &survey());
}
