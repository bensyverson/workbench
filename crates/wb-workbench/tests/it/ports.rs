//! One port reader (issue `fS5gMK`): what the composed record lists of each part's ports is what
//! wb-run reads when it starts the part by its `let`, on every fixture: the designed camera, the
//! survey, and the test packages (a port per declared name, events, values, outputs).

use crate::common;
use bench_check::{Checked, MemorySources, check};
use bench_eval::{Budget, Program};
use common::*;
use wb_run::{PortKind, Run, RunOptions};
use wb_workbench::compose;

const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
const SITE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/site/site.bench");
const ROVER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/rover/rover.bench");
const TALLY: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/tally/tally.bench");
const SURVEY: &str = include_str!("../../../bench-check/tests/fixtures/workbench/survey/survey.bench");

const TEST_PACKAGES: &str = "bench 1\nuse workbench { Workbench }\nuse hub { Hub }\nuse strict { Strict }\n\
    let p = Hub()\nlet s = Strict().lane(left).lane(right)\n\
    pub let w = Workbench()\n  .part(p)\n  .part(s)\n  .wire(from: p.out.level, to: s.in.need)\n  \
    .wire(from: p.out.level, to: s.in.level.left)\n  .wire(from: p.out.level, to: s.in.level.right)\n  .show(p)\n";

fn checked(sources: &MemorySources, entry: &str) -> Checked {
    let c = check("main.bench", entry, sources);
    assert!(
        c.ok(),
        "the fixture does not check: {:?}",
        c.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>()
    );
    c
}

/// A port as the record prints it: name, direction, kind, max, names.
fn record_ports(ck: &Checked, workbench: &str) -> Vec<(String, Vec<String>)> {
    let mut built = Program::build(ck, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let c = compose(ck, &mut built.program, workbench);
    let r = c.record.expect("the fixture composes");
    r.parts
        .iter()
        .map(|p| {
            let rows = p
                .ports
                .iter()
                .map(|x| format!("{} {} {} {:?} {:?}", x.name, x.direction, x.kind, x.max, x.names))
                .collect();
            (p.name.clone(), rows)
        })
        .collect()
}

/// The same rows from the part's run: its `step` ports, then its value outputs.
fn run_ports(ck: &Checked, part: &str) -> Vec<String> {
    let run = Run::start(ck, part, RunOptions::default())
        .unwrap_or_else(|e| panic!("wb-run cannot start the part `{part}`: {} {}", e.code, e.message));
    let mut rows: Vec<String> = Vec::new();
    for p in run.ports() {
        let row = |dir: &str, kind: &str, max: Option<usize>, names: &[String]| {
            format!("{} {dir} {kind} {max:?} {names:?}", p.name)
        };
        match &p.kind {
            PortKind::EventIn { max, .. } => rows.push(row("in", "event", Some(*max), &[])),
            PortKind::EventLast { last } => rows.push(row("in", "event", Some(*last), &[])),
            PortKind::EventOut { max } => rows.push(row("out", "event", Some(*max), &[])),
            PortKind::Value { .. } => rows.push(row("in", "value", None, &[])),
            PortKind::ValueEach { names, .. } => rows.push(row("in", "value-each", None, names)),
            PortKind::EventEach { names, limit, .. } => rows.push(row("in", "event-each", Some(*limit), names)),
            PortKind::Time | PortKind::Rng | PortKind::Wall { .. } | PortKind::Audio { .. } => {}
        }
    }
    for (o, _) in run.outputs() {
        rows.push(format!("{o} out value None []"));
    }
    rows
}

fn agree(ck: &Checked, workbench: &str) {
    for (part, want) in record_ports(ck, workbench) {
        assert_eq!(run_ports(ck, &part), want, "the part `{part}`");
    }
}

#[test]
fn the_camera_ports_agree_with_the_run() {
    let m = MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE);
    agree(&checked(&m, CAMERA), "camera");
}

#[test]
fn the_survey_ports_agree_with_the_run() {
    let m = MemorySources::new()
        .with_package("site", SITE)
        .with_package("rover", ROVER)
        .with_package("tally", TALLY);
    agree(&checked(&m, SURVEY), "survey");
}

#[test]
fn the_test_packages_ports_agree_with_the_run() {
    agree(&checked(&packages(), TEST_PACKAGES), "w");
}
