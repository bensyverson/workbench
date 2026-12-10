//! No byte of any file of the three workbenches, nor one past the end, makes the query panic (a byte inside a
//! multi-byte character included: a caller may pass any offset).

use crate::example;
use bench_check::FileId;
use bench_query::{Place, query};
use wb_sweep::Sweep;

/// Queries the bytes `pick` names (given the file's number and its one-past-the-end) of every example file.
fn query_the_offsets_of_the_example_files(pick: impl Fn(usize, usize) -> Vec<usize>) {
    for (dir, entry) in [
        ("fm-synth", "fm-synth.bench"),
        ("lens-bench", "lens-bench.bench"),
        ("playground", "playground.bench"),
    ] {
        let c = example(dir, entry);
        for fi in 0..c.files.len() {
            let file = FileId(fi as u32);
            let end = c.file(file).text.len() + 1;
            for byte in pick(fi, end) {
                let _ = query(&c, Place::Offset { file, byte });
            }
        }
    }
}

/// The fast suite's sample of the sweep below: a prime stride, so the offsets land on every kind of position.
#[test]
fn a_sample_of_the_offsets_of_the_example_files_does_not_panic() {
    query_the_offsets_of_the_example_files(|_, end| (0..=end).step_by(61).chain([end]).collect());
}

#[test]
#[ignore = "prerelease"]
fn no_offset_of_any_example_file_panics() {
    // Every byte in full; else both ends, the bytes beside them and a seeded sixth of the rest of each file.
    let sweep = Sweep::new();
    query_the_offsets_of_the_example_files(|fi, end| {
        let edges = [0, 1, end as i64 - 1, end as i64];
        sweep
            .ints_salted(fi as u32, 0, end as i64, &edges, end / 6)
            .into_iter()
            .map(|b| b as usize)
            .collect()
    });
}
