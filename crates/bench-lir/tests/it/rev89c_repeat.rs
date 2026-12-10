//! yrNq1i: `s.repeat(k)`'s byte count is computed where it cannot wrap, and a repeat whose block
//! would not fit 32 bits traps `memory` at the call, in the lowered code every engine runs.

use crate::lir_common::*;
use crate::run_common::*;

/// "😀" is four bytes, so 4 · (2^30 + 4) is 2^32 + 16: past 32 bits, where the prelude's 32-bit
/// multiply wrapped to 16 and the copy loop wrote past the block. The lowering must refuse it
/// before allocating: a `TrapIf` of `memory` at the call's site, ahead of the call into the
/// `str_repeat` prelude.
#[test]
fn a_repeat_that_would_wrap_traps_memory_at_its_call() {
    let full = "bench 1\nfn main() -> String { return \"\u{1F600}\".repeat(1073741828) }\n";
    let c = bench_check::check_source(full);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiled");
    let repeat_fn = lir
        .funcs
        .iter()
        .position(|f| f.name == "str_repeat")
        .expect("the prelude holds str_repeat");
    let at = full.find("repeat(").expect("the call is in the source");
    let end = at + "repeat(".len();
    let mut checked = false;
    for (fi, f) in lir.funcs.iter().enumerate() {
        for (bi, blk) in f.blocks.iter().enumerate() {
            for (si, s) in blk.iter().enumerate() {
                let bench_lir::Stmt::TrapIf { kind, site, .. } = s else {
                    continue;
                };
                if *kind != bench_rt::TrapKind::Memory {
                    continue;
                }
                // The trap is reported where the repeat was written, not in the prelude.
                let site = &lir.sites[site.0 as usize];
                assert!(
                    site.at.range.start <= at && site.at.range.end >= end,
                    "the memory trap's site is `{}`, not the repeat call: {:?}",
                    &full[site.at.range.start..site.at.range.end.min(full.len())],
                    site.at
                );
                // It fires before the prelude is called, in this same block.
                let called_later = blk[si + 1..].iter().any(|s| {
                    matches!(s, bench_lir::Stmt::Call { callee: bench_lir::Callee::Func(f), .. } if f.0 as usize == repeat_fn)
                });
                assert!(
                    called_later,
                    "no call into str_repeat after the memory trap in block {bi} of {}",
                    f.name
                );
                if fi != repeat_fn {
                    checked = true;
                }
            }
        }
    }
    assert!(
        checked,
        "no memory trap outside the prelude:\n{}",
        bench_lir::print::print_program(&lir)
    );
}

/// The same lowering serves repeats that fit: `"ab".repeat(3)` still runs and agrees with the
/// tree, so the check refuses only what would wrap.
#[test]
fn a_repeat_that_fits_still_agrees() {
    same_program(
        "fn main() -> String { return \"aé\".repeat(7) }",
        bench_rt::Budget {
            steps: 400_000,
            depth: 60,
            cells: 400_000,
        },
    );
}
