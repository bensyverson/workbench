//! The run worker's package half (leaf GUsoRN): the package tests run in slices behind `MORE`, their failures go to the
//! editor core's tests slot, Presets open an example alone, and a new package version drops the old tests.

use crate::package_tests::{BAD_MODULE, GOOD_EXAMPLE, fixture};
use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Request, RunFile, RunJob};
use wb_core::session_run::SessionRun;

fn job_with(n: u32, files: &[(String, String)]) -> RunJob {
    RunJob {
        job: n,
        name: "main.bench".into(),
        text: "bench 1\n".into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        files: files
            .iter()
            .map(|(p, t)| RunFile {
                pkg: 1,
                path: format!("lang/{p}"),
                bytes: t.clone().into(),
            })
            .collect(),
        ..RunJob::default()
    }
}

fn press(node: u32) -> Event {
    Event {
        node,
        target: node,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
}

fn finish(s: &mut SessionRun) -> usize {
    let mut slices = 0;
    while s.has_more() {
        s.continue_work();
        s.pane_patches();
        slices += 1;
        assert!(slices < 20, "the tests end");
    }
    slices
}

#[test]
fn package_tests_run_one_case_a_slice_and_a_failure_reaches_the_tests_slot() {
    let mut s = SessionRun::new();
    s.take(&job_with(1, &fixture(GOOD_EXAMPLE, GOOD_EXAMPLE)), None);
    assert!(s.has_more(), "the cases wait for a slice, behind MORE");
    s.pane_patches();
    assert!(s.package_markup().contains("running"), "{}", s.package_markup());
    assert_eq!(finish(&mut s), 2, "an example and a refusal: two slices");
    let m = s.package_markup();
    assert!(m.contains("pass") && m.contains("fail"), "{m}");
    let Some(Request::Slots { bytes }) = s.take_slots() else {
        panic!("the failure goes to the editor core's slots");
    };
    let slots = wb_abi::RunSlots::decode(&bytes).expect("slots");
    assert_eq!(slots.tests.len(), 1, "{:?}", slots.tests);
    assert!(
        slots.tests[0].message.contains("bad.bench"),
        "{}",
        slots.tests[0].message
    );
    assert!(s.take_slots().is_none(), "told once");
}

#[test]
fn a_preset_opens_its_example_alone_through_an_open_request() {
    let mut s = SessionRun::new();
    s.take(&job_with(1, &fixture(GOOD_EXAMPLE, BAD_MODULE)), None);
    finish(&mut s);
    let node = s.package_preset_node("lang", 1, "ex.bench").expect("a preset button");
    assert!(s.pane_event(&press(node)).is_some(), "the pane heard it");
    let asks = s.take_routing();
    assert!(
        asks.iter()
            .any(|r| matches!(r, Request::Open { label, pkg: 1, path } if label == "lang" && path == "ex.bench")),
        "{asks:?}"
    );
    assert!(
        !s.take_routing().iter().any(|r| matches!(r, Request::Open { .. })),
        "asked once"
    );
}

#[test]
fn two_packages_with_one_label_each_have_their_own_presets_and_tests() {
    let mut s = SessionRun::new();
    let mut job = job_with(1, &fixture(GOOD_EXAMPLE, GOOD_EXAMPLE));
    let second: Vec<RunFile> = job.files.iter().map(|f| RunFile { pkg: 2, ..f.clone() }).collect();
    job.files.extend(second);
    s.take(&job, None);
    finish(&mut s);
    // each package is planned alone: an example and a refusal each, not four cases of one merged package
    let m = s.package_markup();
    assert_eq!(m.matches("example ex.bench").count(), 2, "{m}");
    let node = s
        .package_preset_node("lang", 2, "ex.bench")
        .expect("the second package's button");
    assert_ne!(Some(node), s.package_preset_node("lang", 1, "ex.bench"));
    assert!(s.pane_event(&press(node)).is_some());
    let asks = s.take_routing();
    assert!(
        asks.iter()
            .any(|r| matches!(r, Request::Open { label, pkg: 2, path } if label == "lang" && path == "ex.bench")),
        "{asks:?}"
    );
}

#[test]
fn a_changed_package_drops_the_old_tests_and_an_unchanged_one_keeps_them() {
    let mut s = SessionRun::new();
    let files = fixture(GOOD_EXAMPLE, BAD_MODULE);
    s.take(&job_with(1, &files), None);
    finish(&mut s);
    s.take(&job_with(2, &files), None);
    assert!(!s.has_more(), "the same package: the results stand");
    let changed = fixture("bench 1\nfn f() -> Nope { return 1 }\n", BAD_MODULE);
    s.take(&job_with(3, &changed), None);
    assert!(s.has_more(), "a new version of the package runs its tests again");
    finish(&mut s);
    assert!(s.package_markup().contains("fail"));
    // a job with no package leaves nothing drawn
    s.take(&job_with(4, &[]), None);
    s.pane_patches();
    assert!(!s.package_markup().contains("Tests"), "{}", s.package_markup());
}

#[test]
fn an_example_loads_a_second_package_and_reruns_when_that_one_changes() {
    let example = "bench 1\nuse lang { pi }\nuse other { one }\nfn main() -> f64 { return pi() + one() }\n";
    let other = |name: &str| RunFile {
        pkg: 2,
        path: "other/other.bench".into(),
        bytes: format!("bench 1\nexport fn {name}() -> f64 {{ return 1.0 }}\n").into(),
    };
    let mut s = SessionRun::new();
    let mut job = job_with(1, &fixture(example, BAD_MODULE));
    job.files.push(other("one"));
    s.take(&job, None);
    finish(&mut s);
    assert!(!s.package_markup().contains("fail"), "{}", s.package_markup());
    let mut changed = job_with(2, &fixture(example, BAD_MODULE));
    changed.files.push(other("renamed"));
    s.take(&changed, None);
    finish(&mut s);
    assert!(s.package_markup().contains("fail"), "{}", s.package_markup());
}
