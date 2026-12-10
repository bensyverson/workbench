# wb-sweep: a sweep as its extremes plus a sample

Test support (a dev-dependency, never a runtime one). A test that sweeps a domain (every year, a million floats, every corpus program) draws its cases from a `Sweep` instead of looping over all of them: both ends and each known-hard value, plus a random sample of the middle from a seed that changes per run. `npm run test:release` sets `WB_SWEEP=full` and the same test runs the whole sweep.

```rust
use wb_sweep::Sweep;

let sweep = Sweep::new();                                   // reads WB_SEED and WB_SWEEP
for year in sweep.ints(1, 9999, &[1600, 1700, 1900, 2000], 20) {
    // both ends, the four edges, 20 seeded years; every year under WB_SWEEP=full
}
let n = sweep.count(2_000, 1_000_000);                     // how many generated cases
let mut rng = sweep.rng(1);                                // a seeded stream, one per salt
```

| Item | Does |
|---|---|
| `Sweep::new()` | the seed (`WB_SEED`, else the clock's, one per process) and the form (`WB_SWEEP=full`) |
| `ints(lo, hi, extremes, sample)` | ascending, no repeats: `lo`, `hi`, each extreme in range, `sample` more drawn by the seed; all of `lo..=hi` when full |
| `indices(len, edges, sample)` | the same over positions `0..len` |
| `count(sampled, full)` | how many generated cases to run |
| `rng(salt)` | a `wb_base::Rng` for this seed and salt |

When a test panics while its `Sweep` is alive, the sweep prints `replay with WB_SEED=<n>` to stderr (cargo shows it with the failure). A failure that only the full form finds is replayed with `WB_SWEEP=full`.

## Traps

- **A sampled test passes, the full one fails** → run it with `WB_SWEEP=full` (and `-- --ignored <name>`); the sample is a floor, not a proof. (confirmed 2026-12-10)
