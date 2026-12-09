//! No byte of any file of the three workbenches, nor one past the end, makes the query panic (a byte inside a
//! multi-byte character included: a caller may pass any offset).

use crate::example;
use bench_check::FileId;
use bench_query::{Place, query};

/// Queries every `stride`th byte of every example file, the first and the one past the end among them.
fn query_every_nth_offset_of_the_example_files(stride: usize) {
    for (dir, entry) in [
        ("fm-synth", "fm-synth.bench"),
        ("lens-bench", "lens-bench.bench"),
        ("playground", "playground.bench"),
    ] {
        let c = example(dir, entry);
        for fi in 0..c.files.len() {
            let file = FileId(fi as u32);
            let end = c.file(file).text.len() + 1;
            for byte in (0..=end).step_by(stride).chain([end]) {
                let _ = query(&c, Place::Offset { file, byte });
            }
        }
    }
}

/// The fast suite's sample of the sweep below: a prime stride, so the offsets land on every kind of position.
#[test]
fn a_sample_of_the_offsets_of_the_example_files_does_not_panic() {
    query_every_nth_offset_of_the_example_files(61);
}

#[test]
#[ignore = "prerelease"]
fn no_offset_of_any_example_file_panics() {
    query_every_nth_offset_of_the_example_files(1);
}
