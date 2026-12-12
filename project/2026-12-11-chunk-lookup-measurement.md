# The page core's chunk lookup on a large heap (leaf `cVHMi6`)

2026-12-11. Question: since `588849df` cut the region's chunk from 64 KiB to 4 KiB, does the page core's access hint (`crates/wb-wasm/src/compiled.rs` `WHERE`, 256 entries of 4 KiB pages) fall back to a linear scan of every chunk (`find`, `find_mut`) often enough to cost a person's wait?

## Answer

Yes. On a 600,000-object heap (about 58 MB of 4 KiB chunks, about 14,000 of them) the host's walk of the heap took 2.15x as long at 4 KiB as at 64 KiB, and a step took over a second. A sorted index of chunk starts (`crates/wb-wasm/src/chunk_index.rs`) removes the whole regression: with it the 4 KiB chunk is 0.95x of the 64 KiB time.

## Method

Tool: `scripts/chunk-lookup/` (README there). A ticking Program whose state is 600,000 inner arrays of 8 f64 (`[[f64]]`), run with `wb bench play --engine wasm --hash-every step` in the interp-speed wasm runner (the real page core, `wb-wasm`, in node 26 under `--no-liftoff`). Each step hashes the state, so the host reads the whole heap through `Backend::load` and `read_block`, alternating between the outer block and the small chunks. Per-step cost = (run to T 0.03 s, 4 steps, minus run to T 0, 1 step) / 3. Three builds of the runner, each its own target dir: `cl-4k` (HEAD, `MIN_CHUNK` 4 KiB), `cl-64k` (the same with `MIN_CHUNK` = 64 << 10, the value before `588849df`), `cl-fix` (4 KiB plus the index). Run alternately, three rounds, 5 samples each (the first pair of each run compiles and is dropped):

```
node scripts/chunk-lookup/chunk-lookup.mjs --wasm target/cl-<build>/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm --n 600000 --samples 5
```

Load averages (`uptime`, 1 minute, just before each run, 18 cores, M5 Pro): 11.7, 8.7, 5.1 / 6.3, 4.8, 4.0 / 3.7, then 3.6 for the last 4k run. Build one's runs were under higher load; the order within a round and the three rounds agree to 2%.

| Build | Per-step ms, round 1, 2, 3 (median of 5 samples each) | Median of rounds | Minimum sample |
|---|---|---|---|
| 64 KiB | 495.45, 493.61, 485.47 | 493.6 | 475.9 |
| 4 KiB (HEAD) | 1074.08, 1062.76, 1057.11 | 1062.8 | 949.9 |
| 4 KiB + index | 472.64, 468.21, 464.98 | 468.2 | 458.1 |

Arithmetic: 1062.8 / 493.6 = 2.15x regression; 468.2 / 493.6 = 0.95x with the index; 1062.8 / 468.2 = 2.27x faster than HEAD. An earlier alternating run at 100,000 objects (about 10 MB, load 4 to 5): 64 KiB 80.5 and 97.0 ms, 4 KiB 109.3 and 115.0 ms, 1.2 to 1.4x; the cost grows with the chunk count, as a scan does. At 600,000 the 64 KiB build is itself 0.49 s a step, so this program is slow either way; the lookup's share was the extra 0.57 s.

Calibration of the tool: per-inner-object cost at 4 KiB rose from 0.96 us (20,000 objects) to 1.62 us (600,000) in one sweep, the superlinear signature of a scan; at 64 KiB and with the index it stays near 0.8 us.

## Cause, and what was not found

The hint is a hint: any heap over 1 MiB aliases its 256 entries, and every miss scanned the lists in order (`RUN`, `STATE`, `KEEP`). The alternating accesses of a pointer walk miss often. The module's own loads and stores in compiled code do not go through `find` (they use the core's linear memory directly); only host reads and writes do (hash and snapshot, views reading state, `read_block`, `write_bytes`). A heap of few large chunks (a 50 MB array is one chunk) is unaffected. Not measured: a copy-heavy program through `rt_blob_copy` (its one write per copy is a single `find_mut`), and the page's wasm release build in a browser; the figures are node's V8 on the runner.

## The fix

`AddrIndex` (`crates/wb-wasm/src/chunk_index.rs`): each chunk list keeps a sorted `(start, place)` index, maintained by `Chunks::push`, `clear` and `retain`; the fallback binary-searches it for the one chunk that can hold the address and checks that chunk's bounds, so a stale answer is still impossible. Test: `chunk_index::tests::timed_lookup_does_not_scan_the_chunks` (12,800 chunks, 400,000 alternating lookups under 400 ms). Red first: with the index's search swapped for a scan it failed at 59,212 ms (debug build, `cargo test -p wb-wasm --lib chunk_index`); with the search it passes in under 0.1 s. The 16 KiB chunk alternative was not needed.
