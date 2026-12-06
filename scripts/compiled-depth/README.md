# compiled-depth: how deep compiled Bench can recurse

Measures the number behind `bench_wasm::engine::DEPTH_CEILING`: compiled frames live on the wasm engine's own stack, which the core cannot measure, so a depth budget over the ceiling runs on the IR interpreter instead. The method is `scripts/cpu-depth/`'s, applied to the compiled engine.

```sh
cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev
node scripts/compiled-depth/measure.mjs
```

It runs a recursive function through `bench-wasm-check` (`bare: true`: the compiled engine alone, no bench-eval reference, which would use the same stack) at growing depth budgets on the main thread and in a Worker, and prints the deepest that returned before a `RangeError`.

| Record | Value |
|---|---|
| Node 26.13.1 (V8), 2026-12-06, main thread (about 1 MB of stack, like a browser Worker's) | 41,250 |
| the same, in a node Worker (4 MB) | 164,500 |
| `DEPTH_CEILING` | 4,000: a tenth of the smaller, since other engines and unoptimized code use more per frame; the default depth budget 372 never falls back |

## Traps

- **The result is far smaller than the table's** → the check wasm is stale or the comparison run was on; `bare` skips the reference, and the harness fails on a stale build. Rebuild with the command above. (confirmed 2026-12-06)
- **Safari and Firefox are not measured** → their stacks differ; rerun this where they run before raising the ceiling. (confirmed 2026-12-06)
