//! The ported primitives (the porting list in `crates/bench-lir/README.md`) on the compiled
//! engine: every program of bench-lir's `ported_cases` compiles, runs on the budget and with each
//! of steps, depth and cells cut one short, and gives bench-eval's value or trap and counts.

use crate::common::ask;

#[path = "../../../bench-lir/tests/ported_cases/mod.rs"]
mod ported_cases;

#[test]
fn every_ported_primitive_agrees_with_bench_eval_compiled() {
    let mut bad = Vec::new();
    let mut n = 0;
    for (name, src) in ported_cases::cases() {
        let got = ask(&format!("bench 1\n{src}\n"), "main", "");
        n += 1;
        if !got.starts_with("ok compiled") {
            bad.push(format!("{name}: {src}\n  {got}"));
        }
    }
    assert!(n > 500, "{n} programs");
    assert!(
        bad.is_empty(),
        "{} of {n} differ or did not compile:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_blob_reads_agree_with_bench_eval_compiled() {
    for (src, _) in ported_cases::blob_cases() {
        let got = ask(&format!("bench 1\n{src}\n"), "main", "");
        assert!(got.starts_with("ok compiled"), "{src}\n  {got}");
    }
}
