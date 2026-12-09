//! A retext the run's own `prepare_rebuild_in` refuses leaves no Version held (leaf IS9AOD, part 1): the run judges
//! the parts on the new files, so the Version is given to it first, and a refusal takes it back.

use super::session_bench_package_write::{camera, files, lensbench};
use wb_core::live_bench::LiveBench;

const INIT: &str = "return State(camera: camera(p, p.objdist.value), requested: false)";

/// The lens package whose `init` traps: composition (which runs no `init`) takes it, and the part's build refuses it.
fn trapping_init() -> String {
    let lens = lensbench();
    assert!(lens.contains(INIT), "the lens package's init moved");
    lens.replace(
        INIT,
        "let a: [int] = [1]\n    let i: int = a.count + 4\n    return State(camera: camera(p, p.objdist.value), requested: a[i] == 0)",
    )
}

#[test]
fn a_retext_the_runs_prepare_refuses_leaves_no_version() {
    let text = camera();
    let mut b = LiveBench::open("camera.bench", &text, &files(&lensbench()))
        .expect("composes")
        .expect("holds a workbench");
    let (before, _) = b.versions_held();
    let why = b
        .retext_files(&text, &files(&trapping_init()))
        .expect_err("the part cannot build the files");
    assert!(
        why.contains("part `"),
        "the refusal is not the run's own (`prepare_rebuild_in`): {why}"
    );
    let (after, _) = b.versions_held();
    assert_eq!(after, before, "a refusal from the run's prepare left a Version behind");
    // what must still work: a sound edit of the same files is taken, and held
    let fixed = format!("{}\n// touched\n", lensbench());
    b.retext_files(&text, &files(&fixed)).expect("a sound edit is taken");
    assert_eq!(b.versions_held().0, before + 1);
}
