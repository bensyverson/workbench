# chunk-lookup: what the page core's chunk lookup costs on a large heap

`chunk-lookup.mjs` (leaf `cVHMi6`, [the measurement](../../project/2026-12-11-chunk-lookup-measurement.md)) times the host's reads of a heap of many small objects through the real wasm core, in node's V8. A ticking Program whose state is N small inner arrays (`[[f64]]`, 8 f64 each) runs on `--engine wasm` and is hashed after every step, so each step walks the whole heap through `Backend::load` and `read_block`, alternating between the outer block and the 4 KiB chunks the inner arrays sit in (`crates/wb-wasm/src/compiled.rs`, `find`).

The per-step cost is the time to T 0.03 s (4 steps) minus the time to T 0 (1 step), over 3 steps, so build, compile and `init` drop out. It reuses the interp-speed wasm runner (its own Cargo workspace) and runs under `--no-liftoff` like the other timing tools.

```
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/cl-here
node scripts/chunk-lookup/chunk-lookup.mjs --wasm target/cl-here/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm \
  [--n 100000,600000] [--samples 7] [--inner 8] [--hash-every step|checkpoints|end] [--engine wasm|tree]
```

To compare chunk sizes, build the runner twice into two target dirs, changing `MIN_CHUNK` in `crates/bench-lir/src/region.rs` for one, and run the tool on each, alternating, with `uptime` beside each run. The native test of the lookup's cost is `cargo test -p wb-wasm --lib chunk_index`.

## Traps

- **A step prints a negative or wildly spread time** → the machine was loaded (other builds): the difference of two runs is noisy under load. Compare minimums, alternate the builds being compared, and check `uptime` first. (confirmed 2026-12-11)
- **The numbers do not move after a Rust edit** → the runner is a separate build: rebuild it into the target dir you pass as `--wasm`. (confirmed 2026-12-11)
