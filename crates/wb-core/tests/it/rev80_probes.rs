//! rev80 probes over commit 0b6b9aa4 (leaf IS9AOD part 1): an accepted retext keeps its own Version.

use super::session_bench_package_write::{camera, files, lensbench};
use wb_core::live_bench::LiveBench;

/// An accepted `retext_files` (new package files, text unchanged) holds exactly one new Version: the fix must not
/// have made the accepted path lose it. The same files again hold no second one.
#[test]
fn an_accepted_retext_files_holds_its_version() {
    let text = camera();
    let mut b = LiveBench::open("camera.bench", &text, &files(&lensbench()))
        .expect("composes")
        .expect("holds a workbench");
    let (before, _) = b.versions_held();
    let touched = lensbench().replace("radius: 60,", "radius: 61,");
    b.retext_files(&text, &files(&touched))
        .expect("a literal edit is taken");
    let (after, _) = b.versions_held();
    assert_eq!(after, before + 1, "the taken edit's version is held");
    b.retext_files(&text, &files(&touched)).expect("again");
    assert_eq!(b.versions_held().0, after);
}
