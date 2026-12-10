//! Review probes for commit 28c0888c (rev59b).

use crate::seeded::SOURCE;
use bench_check::{MemorySources, check};
use wb_run::{EngineKind, Run, RunOptions, Seconds, hex};

/// The seeded walker's hashes at `seed` on `engine`, one text.
fn hashes(engine: EngineKind, seed: u32) -> String {
    let ck = check("main.bench", SOURCE, &MemorySources::new());
    assert!(ck.ok());
    let mut run = Run::start(
        &ck,
        "walker",
        RunOptions {
            seed,
            engine,
            ..RunOptions::default()
        },
    )
    .expect("starts");
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    run.run_until(Seconds::new(3, 1).expect("seconds")).expect("runs");
    let mut out = String::new();
    for h in run.hashes() {
        out.push_str(&format!(
            "{} {}\n",
            h.t.text(),
            hex(&h.hash.expect("hashed every step"))
        ));
    }
    out.push_str(&run.text().expect("text"));
    out
}

/// `rng.next()` lowered inline draws what bench-eval draws at every seed: 0, the sign bit, the
/// seeds at which the state's add wraps, and `u32::MAX`.
#[test]
fn the_lowered_rng_draws_what_bench_eval_draws_at_every_edge_seed() {
    let wrap = 0u32.wrapping_sub(0x6d2b_79f5);
    for seed in [
        0,
        1,
        2026,
        0x7fff_ffff,
        0x8000_0000,
        0x8000_0001,
        u32::MAX,
        wrap,
        wrap.wrapping_sub(1),
        0xdead_beef,
    ] {
        let want = hashes(EngineKind::Tree, seed);
        assert_eq!(hashes(EngineKind::Lir, seed), want, "lir, seed {seed:#x}");
        assert_eq!(hashes(EngineKind::Ir, seed), want, "ir, seed {seed:#x}");
    }
}
