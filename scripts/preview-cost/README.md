# scripts/preview-cost: what a workbench slider preview costs in the wasm

`preview-cost.mjs` (leaf `7ifUxY`, [the design](../../project/2026-12-07-incremental-preview-design.md)) opens `examples/lens-bench` as the page does: the editor core and the run worker are two instances of the `wasm-dev` build. It sizes every panel and answers each measure request with 5.5 px a character. Then it drags each of the three sliders (`sensor`, `fnumber`, `objdist`) and times the run worker's `liveevent` for each `INPUT`, and the measure answers after it. It prints one line per slider per pass. The run worker plays the parts' hooks compiled (`SessionRun::with_compiler`), as the page's does; the release build is `--wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm` after `cargo build -p wb-wasm --target wasm32-unknown-unknown --release`.

```
cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev
node scripts/preview-cost/preview-cost.mjs [--wasm <path>] [--n <previews per slider, 15>]
```

The native twin is `cargo test --release -p wb-core --test it a_slider_preview_costs -- --ignored --nocapture`.

## Traps

- **It prints nothing, or says no slider matches** → a slider is found by its `aria-label`, the param's first `///` line (`Sensor diagonal`), mapped to its name in the script's `named` table: keep that table in step with `examples/lens-bench/lens-bench.bench`. (confirmed 2026-12-07)

- **A worktree's numbers do not move after an edit** → rebuild the `wasm-dev` wasm first: the script reads whatever is in `target/`, and it does not check that the build is fresh. (confirmed 2026-12-07)
