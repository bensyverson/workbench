//! No byte of any file of the three workbenches, nor one past the end, makes the query panic (a byte inside a
//! multi-byte character included: a caller may pass any offset).

use crate::example;
use bench_check::FileId;
use bench_query::{Place, query};

#[test]
fn no_offset_of_any_example_file_panics() {
    for (dir, entry) in [
        ("fm-synth", "fm-synth.bench"),
        ("lens-bench", "lens-bench.bench"),
        ("playground", "playground.bench"),
    ] {
        let c = example(dir, entry);
        for fi in 0..c.files.len() {
            let file = FileId(fi as u32);
            for byte in 0..=c.file(file).text.len() + 1 {
                let _ = query(&c, Place::Offset { file, byte });
            }
        }
    }
}
