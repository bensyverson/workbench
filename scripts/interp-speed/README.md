# interp-speed: how fast is interpreted Bench?

Times hot Bench code through the Rust core's two interpreters (bench-eval's tree walker, `--engine tree`, and the bench-ir interpreter, `--engine ir`), natively and in wasm, against the same computation in plain JavaScript. Written for the spike in [the interpreter speed findings](../../project/2026-12-05-interpreter-speed-spike.md) (leaf `Kc6Hr9`).

## Workloads

| Name | Bench | JavaScript | Unit |
|---|---|---|---|
| `fm` | [`fm.bench`](fm.bench) `voice`: one FM voice, 4 operators in a chain with feedback, a one-pole ADSR each, per sample | [`fm.js`](fm.js), the same arithmetic in the style of `examples/gallery/fm-synth/fm/synth.js` | one sample at 44.1 kHz |
| `spot` | the optics port (`crates/bench-eval/tests/ports/optics.bench`) plus [`optics-driver.bench`](optics-driver.bench) `spotWork`: `aimedRay` over an n by n pupil grid, 3 wavelengths, one field at 0.15 rad | Lens Bench's own `trace.js` (`aimedRay`, `atPlane`) in the same loops | one aimed ray |
| `raw` | `rawWork`: one `traceRay` per ray across the entrance | `trace.js`'s `traceRay` | one raw ray |

The lens is the `double-gauss@1000000` system from `crates/bench-eval/tests/golden/ports-optics.json`. Each row prints its results too, so a reader can see all engines did the same work.

## Run

```sh
cargo build --release -p wb-cli                       # target/release/wb, the native rows
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml \
  --target-dir target/interp-speed                    # the wasm rows (optional)
node scripts/interp-speed/time.mjs [--samples N] [--only fm|spot|raw] [--wb <path>] [--wasm <path>]
```

Flags: `--skip-interp` times only JS and the compiled rows (the interpreters take minutes on `spot`); `--strip` adds the compiled rows with checked arithmetic, the budget's charges, or both left out of the emitted code (`bench_wasm::Strip`, through the runner's `set_strip`; same process, same run). The `wasm compiled` row is `--engine wasm` in the runner; it fails the run if the program fell back to the IR interpreter (the runner's `note_ptr`/`note_len`).

**Method.** A Bench row runs the workload at a small and a large size and divides the difference of the two medians by the difference in units, so process start, parse, check and lowering drop out (the small run's time is printed as `fixed`). Native rows spawn `wb bench run … --engine <e>` with step and cell budgets raised to 10^11; wasm rows call [`wasm-runner/`](wasm-runner/lib.rs), the same `wb_commands::run_cli` compiled to wasm, in node's V8. The JS row is in-process: one cold call (printed), then the median of at least 7 warm calls at the large size. `spread` is the interquartile range over the median.

[`wasm-check.html`](wasm-check.html) is a page that generates wasm bytes at run time and compiles them five ways (and in a blob Worker), then prints the page's CSP from a provoked violation report. Open it from `file://` or publish it as an artifact; `#machine` holds a plain-text copy of the results.

[`table-probe/`](table-probe/) is the bench-wasm design's probe (`project/2026-12-05-bench-wasm-design.md`, section 5): a stand-in core that exports its memory and function table, and `probe.mjs`, which generates a module at run time that imports both, and has the core call it through a function pointer (main thread and Worker). Build and run:

```sh
RUSTFLAGS="-C link-arg=--export-table -C link-arg=--growable-table -C link-arg=-zstack-size=25165824" cargo build --release \
  --target wasm32-unknown-unknown --manifest-path scripts/interp-speed/table-probe/Cargo.toml
node scripts/interp-speed/table-probe/probe.mjs
```

## Traps

- **Absolute times move 20–30% with the machine's load** → compare ratios within one run, and print `uptime` beside a run you record. (confirmed 2026-12-05)
- **`time.mjs` fails to instantiate the runner ("import object")** → the runner imports the core's `instantiate` and `release`; `time.mjs` supplies them from `web/compiled.js`, so a custom loader must too. (confirmed 2026-12-06)
- **`wasm-runner` is its own Cargo workspace** → build it with `--manifest-path` as above; the repository's workspace and gate never build it, so a crate API change can break it unnoticed. (confirmed 2026-12-05)
