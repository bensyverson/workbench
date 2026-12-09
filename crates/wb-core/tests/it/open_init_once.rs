//! A workbench open evaluates each part's `init` once (leaf `Mo5FK9`): composing reads the extents of the parts' frames
//! on their first states, and the run starts on those states instead of evaluating `init` again.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_core::live_bench::LiveBench;

#[test]
fn opening_lens_bench_evaluates_each_part_s_init_once() {
    let files = run_files();
    let before = wb_run::init_evaluations();
    let bench = LiveBench::open("lens-bench.bench", WORKBENCH, &files)
        .expect("composes")
        .expect("holds a workbench");
    let evaluated = wb_run::init_evaluations() - before;
    drop(bench);
    assert_eq!(evaluated, 2, "Lens Bench has two parts, the design and the stage");
}
