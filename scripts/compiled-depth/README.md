# compiled-depth: how deep compiled Bench can recurse, by frame width

Measures the numbers behind `bench_wasm::engine::{DEPTH_CEILING, STACK_BYTES, FRAME_BASE_BYTES, LOCAL_BYTES}`: compiled frames live on the wasm engine's own stack, which the core cannot measure, so a program whose depth budget times its widest frame passes the stack runs on the IR interpreter instead (`Why::Stack`). A wide frame (60 f64 locals live across the call) overflowed at depth 381 where a tiny one reaches thousands, so one flat ceiling was unsafe. The method is `scripts/cpu-depth/`'s, applied to the compiled engine.

```sh
cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev
node scripts/compiled-depth/measure.mjs
```

It runs a recursion with K f64 locals live across the call (K = 0, 5, 15, 30, 60, 120) through `bench-wasm-check` (`bare: true`, unguarded: no ceiling, no stack rule, no bench-eval reference, which would use the same stack) at growing depth budgets, on the main thread and in a Worker. The deepest budget that still ran compiled is the engine's limit for that frame; one deeper, the thin layer's `call` catches the `RangeError` and the run repeats on the interpreter. It prints the core's own count of the widest frame's locals beside each depth.

| Record (node 26.13.1, V8, 2026-12-06; the command above) | Locals | Deepest depth, main thread | Bytes per frame (984 KB / depth) |
|---|---|---|---|
| K = 0 | 27 | 5,150 | 191 |
| K = 5 | 39 | 2,475 | 398 |
| K = 15 | 89 | 1,243 | 792 |
| K = 30 | 164 | 712 | 1,382 |
| K = 60 | 314 | 381 | 2,583 |
| K = 120 | 614 | 200 | 4,920 |

The main thread's stack is about 984 KB (like a browser Worker's). The cost is close to 8 bytes a local (V8 spills each), so the rule is `frame_bytes = 64 + 8 * locals` and `STACK_BYTES = 800,000` (81% of the measured stack). That model is over the measurement for narrow frames and under it by at most 6% for 39 to 314 locals, so the margin is the 19% of the stack left over, plus the over-estimate for narrow frames; it is thin on purpose, so a program with 256 locals still runs compiled at the default depth budget 372 (it needs 786 KB). A miss costs a rerun on the interpreter, not a crash. `DEPTH_CEILING` (4,000) stays as the cap for narrow frames: a tiny int recursion ran 41,250 deep.

The Worker column (node's 4 MB: 123,200 at K = 0 down to 793 at K = 120) is in the JSON the command prints and is not the basis: it is not monotonic in the frame width (optimized code replaces the frame mid-run), and it only has more room than the main thread.

## The PEG port, before and after reusing locals (leaf `UTWNC0`, 2026-12-06)

The rule `STACK_BYTES / frame_bytes(widest frame)` decides what depth budget a program may run compiled with; the widest frame is the most locals of any function of the program's own. The PEG port (`scripts/interp-speed/peg-driver.bench` over `crates/bench-eval/tests/ports/peg.bench`, entry `pegWork`), counted by `target/peg-profile/release/peg-counters /tmp/<dir> base 20` (build and inputs in `scripts/peg-profile/README.md`), whose first lines print the pass table:

| | Widest frame (`parseExpr`) | Bytes a frame | Depth ceiling `800,000 / bytes` | `time.mjs --only peg` compiled at the default depth 372 |
|---|---|---|---|---|
| before (no pass) | 759 locals | 6,136 | 130 | `interpreted: ... depth budget 372 of frames of 759 locals (6136 bytes each) is over the compiled stack of 800000 bytes` |
| after (`reuse-locals`) | 67 locals | 600 | 1,333 | compiled; same result (9801 nodes, 76988 steps, 2600 memo hits) |

All 89 functions: 3,124 locals before, 687 after; statements unchanged (4,943). Check of the rule on the page's engine: `node scripts/interp-speed/time.mjs --only peg --samples 2 --skip-interp --depth 1300` runs compiled, `--depth 1400` falls back with the message above. The ceiling is the engine's model (this README's calibration), not a measured recursion of the PEG port itself; `measure.mjs` is unchanged and still the calibration.

## Traps

- **The result is far smaller than the table's** → the check wasm is stale or the comparison run was on; `bare` skips the reference, and the harness fails on a stale build. Rebuild with the command above. (confirmed 2026-12-06)
- **Safari and Firefox are not measured** → their stacks differ; rerun this where they run before raising `STACK_BYTES`. (confirmed 2026-12-06)
- **A fat frame is not run by the guarded check cdylib at depth 4,000 against bench-eval** → bench-eval's own frames overflow first (about depth 100 at 60 locals); shrink the stack with the request's `stack` key to test the rule, and use `bare` + `guarded` with no reference. (confirmed 2026-12-06)
