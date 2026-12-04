# Spike: Lens Bench's ray tracer in Rust, compiled to one .wasm

Question: should kit compute run as Rust compiled to a single `.wasm` instead of JS? This measures one real workload: Lens Bench's `traceRay` and `aimedRay` (`examples/gallery/lens-bench/lensbench/optics/trace.js`), ported operation for operation. Zero crates, raw exports (no wasm-bindgen). Nothing here is part of `npm test`. Spike date 2026-12-04, leaf XXm4ka.

## Files

- `src/lib.rs`: the port (`traceRay`, `launch`, `aimedRay`, `atPlane` is left in JS) plus raw exports `alloc`, `aim_batch`, `aim_one`, `set_hypot`.
- `src/bin/native.rs`: native timing over a job file.
- `shim.mjs`: loads the .wasm and wraps `aim_batch` (one copy in, one copy out per batch).
- `job.mjs`: builds ray jobs from Lens Bench's own `geometry.js`, `setup.js`, `glasses.csv` and the `double-gauss` example's `.surface({...})` literals (read from the source file, not retyped), and runs the unmodified JS `aimedRay` as the reference.
- `compare.mjs`: bit-exact check. `bench.mjs`: timing. `native-outputs.sh`: native outputs for the comparison.

The workload is what the spot and MTF views do: for each field point, wavelength and pupil point, `aimedRay` (secant iterations of `traceRay` to the stop, then the full trace). Setup (`firstOrder`, `setup`, `buildSystem`) stays in JS and hands the tracer a flat `Float64Array`: 4 header words, 8 per surface, 6 per ray; results are 9 words per ray (kind, at, x, y, z, dx, dy, dz, point count). `pts` itself is not returned, only its length.

## Rerun

From this folder:

```
cargo build --release --target wasm32-unknown-unknown   # optics.wasm
cargo build --release                                   # native binary
node compare.mjs 40 0      # K=40 pupil grid -> 4 scenes x 103,341 rays; mode 0 = V8-style hypot
node compare.mjs 40 1      # same with libm hypot, to show the difference
./native-outputs.sh 0      # then rerun compare.mjs 40 0 to also compare native output
node bench.mjs             # fresh node per sample, 7 samples per cell, medians
./target/release/native out/job-infinity.bin 21
```

## Bit-exact results

Scenes (double-gauss, 43.27 mm sensor): infinity f/2; object at 500 mm f/2; infinity f/1.2 with field fractions to 1.8 (vignetting and lost rays); object at 300 mm f/1.2 wide. Each is 7 fields x 3 wavelengths x 4,921 pupil points = 103,341 aimed rays; 413,364 rays in all, 3,720,276 output floats, every one compared with `Object.is`.

| Build | Matched | Mismatched |
|---|---|---|
| wasm, V8-algorithm hypot (mode 0) | 3,720,276 | 0 |
| native Rust (macOS libm sin/cos), V8-algorithm hypot | 3,720,276 | 0 |
| wasm, Rust `f64::hypot` (mode 1) | 3,128,003 | 592,273 (86,171 + 62,737 rays) |

- Result mix in the wide scenes: about 1% lost (`null`), 12.5% blocked, 86% through. Every kind matches.
- **`Math.sin`, `Math.cos`, `Math.sqrt`, `Math.abs`, `Math.sign`: all match** (the 0-mismatch rows). Rust's wasm `sin`/`cos` are compiler-builtins' musl-derived libm, V8's are fdlibm ports; no difference showed up (the call count was not measured; every launch and every secant step calls them). `atan` (used in `setup`, in JS) was not ported.
- **`Math.hypot` with three arguments differs.** It only runs in the finite-object path (`launch`). The infinity scenes match under both modes; every mismatch is in the two finite-object scenes, where 83% (500 mm) and 61% (300 mm wide) of rays differ in at least one float. Rust's `f64::hypot` (libm, nested as `a.hypot(b).hypot(c)`) rounds differently from V8's algorithm.
- **A hand-rolled hypot matches exactly**: V8's own algorithm (scale by the max, Kahan-compensated sum of squares, `sqrt(sum) * max`; as in V8's `math.tq`), 15 lines in `hypot3`. Infinity and NaN cases are handled but untested.
- Caveat: only these functions in this workload. Other kernels (`exp`, `pow`, `atan2`, `tan`) are untested; V8's `pow` in particular has its own history.

## Timings

Machine: Apple Silicon Mac, Node v26.13.1, rustc 1.100, 2026-12-04 13:2x. **The machine was busy: load average 7 to 10 throughout (other agents running), so absolute numbers are noisy; take the ratios.** Each JS/wasm cell is the median of 7 fresh `node` processes (cold = first batch in the process, so it includes V8 JIT warm-up; wasm cold also includes tier-up but excludes instantiate, listed separately); warm = median of 15 further batches in the same process. Commands: `node bench.mjs` and `./target/release/native <job> 21` (native: cold = first of 21, warm = median).

All numbers are ms for one batch of 103,341 aimed rays.

| Scene | JS cold | JS warm | wasm cold | wasm warm (copy in/out) | wasm warm (compute only) | wasm warm, one `aim_one` call per ray | native cold | native warm |
|---|---|---|---|---|---|---|---|---|
| infinity f/2 | 158.3 | 140.8 | 94.3 | 101.9 | 102.2 | 102.5 | 83.7 | 83.0 |
| finite 500 mm f/2 | 176.2 | 162.3 | 89.6 | 86.5 | 85.0 | 87.2 | 88.8 | 91.3 |
| infinity f/1.2 wide | 172.7 | 145.8 | 96.6 | 95.8 | 94.4 | 94.9 | 98.9 | 102.3 |

- wasm instantiate (read file, compile, instantiate): 0.4 ms, median of 7.
- wasm warm is about 1.4x to 1.9x faster than JS warm; native is the same as wasm within the noise (the load swamps the difference). JS cold is only about 10% above JS warm here because a batch of 100k rays warms V8 within itself.
- **Boundary cost is invisible at this granularity**: one scalar call per ray (103,341 calls) cost 0.3 to 2.2 ms more than one batch call, about 3 to 20 ns per crossing, against ~1 µs of work per ray. It would matter only for kernels of tens of nanoseconds. The batch path copies 2.4 MB in/out per call; that cost (copy in/out vs compute only) is within noise, at most 1.5 ms.
- JS results allocate one object plus a `pts` array of arrays per ray; the wasm path counts points and allocates nothing. Some of the 1.4x to 1.9x is that, not arithmetic. A JS version rewritten to avoid allocation was not tried.

## Size and build time

| | Size |
|---|---|
| `optics.wasm` raw | 33,017 bytes |
| gzip -9 | 14,232 bytes |

About 33 KB for roughly 300 lines of Rust, large because it carries `std`: dlmalloc (from `alloc`'s `Vec`), sin/cos, formatting stubs. A `no_std` build with a static buffer instead of `alloc` would likely be a few KB; not tried.

Build times (wall, this machine, under load; `cargo clean` first): wasm release 0.36 s, native release 1.6 s. The first-ever build in the worktree took 0.93 s (wasm) and 2.55 s. The crate has no dependencies, so this is the floor: a real package set will cost more, and the numbers do not extrapolate. Note `cargo build --target wasm32-unknown-unknown` also builds `src/bin/native.rs` as a (useless) `native.wasm`; `--lib` would skip it.

## Edit-compile rounds, and where Rust fought

- Compile errors: none. One build pass for the whole port after writing it (the code was written to mirror the JS line by line, so borrow-checker friction never came up: no aliasing, one small `Copy` struct).
- Rounds that cost time were semantic, not compiler: (1) `Math.hypot` (above), found by the first full comparison, fixed by porting V8's algorithm; (2) JS's "one object with optional fields" result had to become a kind enum plus a flat output record, and unset fields had to be zeroed to compare; (3) in JS the result of `aimedRay` is `null | object`, in Rust an explicit `KIND_NULL` record.
- What would have fought: any code with JS objects or strings (catalog parsing, messages, `toFixed`), closures over `S`, and anything that returns variable-shape data. Numeric kernels over flat arrays port easily. This spike did not port `buildSystem`, `firstOrder` or `setup`.
- Floating-point order: Rust does not fuse multiply-adds or reorder by default, so writing the expression in the same order was enough for bit-exactness.

## Traps

- **`cargo build --target wasm32-unknown-unknown` also emits a useless `native.wasm`** → build with `--lib`, or ignore it. (confirmed 2026-12-04)
- **Mismatches only in finite-object scenes** → that is `Math.hypot`; check `hypot3` mode before suspecting sin/cos. (confirmed 2026-12-04)
