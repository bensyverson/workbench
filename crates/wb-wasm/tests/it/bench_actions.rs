//! A workbench file's Run pane in the page (leaf ENDVUf): the package half (its Presets, Tests and the parts' Actions) is
//! drawn when the page shows the run's views, not only when a display frame comes (a workbench that sets `.clock(.none)`
//! has none), so the buttons are there at the first sight.
#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::{Frame, Patch, RunFile, RunJob};

macro_rules! lens {
    ($($path:literal),* $(,)?) => {
        [$(($path, include_str!(concat!("../../../../examples/lens-bench/packages/lensbench/", $path)))),*]
    };
}

#[test]
fn a_workbench_files_actions_are_drawn_when_the_page_shows_its_views() {
    let modules = lens![
        "design.bench",
        "glass.bench",
        "optics.bench",
        "setup.bench",
        "problems.bench",
        "optimize.bench",
        "solve.bench",
        "focus.bench",
        "lens.bench",
        "section.bench",
        "readouts.bench",
        "prescription.bench",
        "export.bench",
        "aberr.bench",
        "plot.bench",
        "fanplot.bench",
        "spotplot.bench",
        "mtfplot.bench",
        "aberrplot.bench",
        "ui.bench",
    ];
    let mut files: Vec<RunFile> = modules
        .iter()
        .map(|(p, t)| RunFile {
            pkg: 0,
            path: format!("lensbench/{p}"),
            bytes: (*t).into(),
        })
        .collect();
    let scene = [
        (
            "model.bench",
            include_str!("../../../../examples/lens-bench/packages/scene/model.bench"),
        ),
        (
            "render.bench",
            include_str!("../../../../examples/lens-bench/packages/scene/render.bench"),
        ),
        (
            "scene.bench",
            include_str!("../../../../examples/lens-bench/packages/scene/scene.bench"),
        ),
    ];
    files.extend(scene.iter().map(|(p, t)| RunFile {
        pkg: 1,
        path: format!("scene/{p}"),
        bytes: (*t).into(),
    }));
    let job = RunJob {
        job: 1,
        name: "lens-bench.bench".into(),
        text: include_str!("../../../../examples/lens-bench/lens-bench.bench").into(),
        files,
        ..RunJob::default()
    };
    let bytes = job.encode();
    let p = wb_wasm::alloc(bytes.len());
    // SAFETY: `alloc` returned room for `bytes.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len()) };
    assert!(wb_wasm::run_job(p, bytes.len()) > 0);
    let len = wb_wasm::live_show(0);
    assert!(len > 0, "a frame");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let frame =
        Frame::decode(unsafe { std::slice::from_raw_parts(wb_wasm::frame_ptr(), len as usize) }).expect("a frame");
    let words: Vec<&str> = frame
        .patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for label in ["Export CSV", "Export Zemax", "Optimize radii"] {
        assert!(words.iter().any(|w| w.contains(label)), "{label} among {words:?}");
    }
}
