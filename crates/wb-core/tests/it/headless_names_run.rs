//! Every line `names` prints runs as printed (leaf 6bFsHf): a line that acts (a press, a hold, a drag, a key, a control)
//! on a fresh page is never refused for its address (`WB022`, `WB030`). It may fail on state or on a value it leaves for
//! the author (`<number>`); it may not name something that is not there or that nothing listens to.

use super::headless_page::{example, fixture, open_dir};
use std::path::Path;
use wb_core::headless::{Page, Row, Status, batch_text};
use wb_core::texts::Open;

const ADDRESS_REFUSALS: [&str; 2] = ["WB022", "WB030"];

/// The lines of `names` that act, as the script a page runs, each with whether it names a `record` Control.
fn acting_lines(open: &Open) -> Vec<(String, bool)> {
    let b = Page::open(open.clone()).run_script("names\n");
    b.blocks[0]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Name { line, about, .. } => Some((
                line.clone(),
                line.starts_with("control ") && about.starts_with("record"),
            )),
            _ => None,
        })
        .filter(|(l, _)| {
            ["press ", "hold ", "drag ", "key ", "control "]
                .iter()
                .any(|v| l.starts_with(v))
        })
        .filter(|(l, _)| !l.contains('<'))
        .collect()
}

/// Runs each acting line of `open` on a fresh page and returns every line refused for its address.
fn refused(open: &Open) -> (usize, Vec<String>) {
    let lines = acting_lines(open);
    let mut bad = Vec::new();
    for (line, record) in &lines {
        let b = Page::open(open.clone()).run_script(&format!("{line}\n"));
        if let Status::Error { code, .. } = &b.blocks[0].status
            && ADDRESS_REFUSALS.contains(&code.as_str())
            // a page of a bench (not a live run) draws no form for a `record` Control, and its headless play is only
            // for a live run's: WB022 is that refusal, not a printed name that is not there
            && !(*record && code == "WB022")
        {
            bad.push(format!("{line}\n{}", batch_text(&b)));
        }
    }
    (lines.len(), bad)
}

fn epidemic() -> Open {
    open_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/epidemic"),
        "program.bench",
    )
}

#[test]
fn the_epidemics_names_run_as_printed() {
    let (n, bad) = refused(&epidemic());
    assert!(n >= 4, "the epidemic names its controls: {n}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Every example workbench `wb run` opens, as (folder, entry).
const EXAMPLES: [(&str, &str); 9] = [
    ("fm-synth", "fm-synth.bench"),
    ("lens-bench", "lens-bench.bench"),
    ("lens-bench-live", "lens.bench"),
    ("playground", "playground.bench"),
    ("slow", "slow.bench"),
    ("fields-live", "bulge.bench"),
    ("fields-live", "coverage.bench"),
    ("fields-live", "domain-warp.bench"),
    ("fields-live", "fields.bench"),
];

fn walk(entries: &[(&str, &str)]) {
    let mut bad = Vec::new();
    for (dir, entry) in entries {
        let (_, b) = refused(&example(dir, entry));
        bad.extend(b.into_iter().map(|l| format!("{dir}/{entry}: {l}")));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The survey stacks panes (a field with a track over it): a line `names` prints for an element of a stacked pane runs.
#[test]
fn the_surveys_stacked_panes_names_run_as_printed() {
    let open = fixture("workbench-page/survey", "survey.bench");
    let (n, bad) = refused(&open);
    assert!(n >= 1, "the survey names an element that acts: {n}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The fast subset: Lens Bench's live file (a page of Controls, Grips and buttons).
#[test]
fn lens_bench_lives_names_run_as_printed() {
    walk(&[("lens-bench-live", "lens.bench")]);
}

/// A fresh page per line makes the whole walk about 45 s, so it is a prerelease run.
#[test]
#[ignore = "prerelease"]
fn every_example_workbenchs_names_run_as_printed() {
    walk(&EXAMPLES);
}
