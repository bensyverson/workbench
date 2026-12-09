# scripts/preview-cost: what a workbench slider preview costs in the wasm

`preview-cost.mjs` (leaf `7ifUxY`, [the design](../../project/2026-12-07-incremental-preview-design.md)) opens `examples/lens-bench` as the page does: the editor core and the run worker are two instances of the `wasm-dev` build. It sizes every panel and answers each measure request with 5.5 px a character. Then it drags each slider (`fnumber`, `objdist`; the table keeps `sensor` for an older Lens Bench) and times the run worker's `liveevent` for each `INPUT`, and the measure answers after it. It prints one line per slider per pass. The run worker plays the parts' hooks compiled (`SessionRun::with_compiler`), as the page's does; the release build is `--wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm` after `cargo build -p wb-wasm --target wasm32-unknown-unknown --release`.

```
cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev
node scripts/preview-cost/preview-cost.mjs [--wasm <path>] [--n <previews per slider, 15>]
```

The native twin is `cargo test --release -p wb-core --test it a_slider_preview_costs -- --ignored --nocapture`.

`program-cost.mjs` (leaf `vQIVVL`) does the same for a single Program's live run: the FM synth (`examples/fm-synth`, one Program of it, `--program`, default `epiano`) opened as the page opens it, then the audio the run worker makes with `--keys` keys held (`liveaudiopull`, ms of work per second of audio, three passes of 2 s), a Patch slider's previews (`--slider K`, the K-th slider with no `aria-label`; `liveevent` INPUT, `--n` per pass) and three commits (the release, its commits handed to the editor core as the page hands them, and the run job that takes the committed text in place: the recompile). The run worker plays on the compiled engine (`SessionRun::with_compiler`), as the page's does.

```
cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev
node scripts/preview-cost/program-cost.mjs [--wasm <path>] [--program <name>] [--keys N] [--n <previews>]
```

`cadence.mjs` (leaf `loRuJ5`) splits what the page's live run costs while it plays: the whole `fm-synth.bench` opened as the bundled page opens it (or `--program`), `--keys` keys held, then `--frames` display frames at 60 Hz, each with the audio pull the device's ring would ask for. It times `liveframe` (the views drawn again as the run moves: the scope's and the analyzer's) apart from `liveaudiopull` (the sound). On the release build, 2026-12-07 (M5 Pro), a frame cost about 10 ms of work (60% of a 16.7 ms frame; about 120% on an M1, half the speed) and the sound about 50 ms per second of audio. Since leaf `loRuJ5` a view is drawn only when what it reads moved, and a frame costs 2.8 ms median (17% of a frame; about 34% at half the speed); what is left is the Sound view (its scope polyline and spectrum path, drawn every frame as the run moves), and the sound is unchanged (254 ms over 5 s, 5%). The bundled page in headless WebKit, at a slowdown: `scripts/page-cadence`.

```
node scripts/preview-cost/cadence.mjs [--wasm <path>] [--program <name>] [--keys N] [--frames N] [--dump]
```

## Traps

- **It prints nothing, or says no slider matches** → a slider is found by its `aria-label`, the param's first `///` line (`Sensor diagonal`), mapped to its name in the script's `named` table: keep that table in step with `examples/lens-bench/lens-bench.bench`. (confirmed 2026-12-07)

- **A worktree's numbers do not move after an edit** → rebuild the `wasm-dev` wasm first: the script reads whatever is in `target/`, and it does not check that the build is fresh. (confirmed 2026-12-07)
