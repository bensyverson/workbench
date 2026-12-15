# scripts/view-timing: what compiling a view would buy, measured

The measurement behind [the findings](../../project/2026-12-11-view-compile-measurement.md) (leaf `wTLXC1`): the same view code from two example workbenches, run interpreted (`wb bench run`, the tree walker — the engine the page's core draws views on) and compiled (the engines that exist: `--engine ir|lir|wasm|c`; `wasm` in the native `wb` is wasmi, a wasm *interpreter*, not the browser's V8).

## What is here

| File | What it is |
|---|---|
| `gen.mjs` | Writes `reaction/measure.bench` and `datadesk/measure.bench` from the examples: the package's module(s) inlined verbatim (data-desk's package is several files, so all of them inline, in the manifest's order, each with `export` → `pub` and its `use` lines dropped, external uses merged one per package at the top), the example's Program, and zero-argument fixture functions so `wb bench run <file> ui:<entry> fixtureState <program> fixtureView` calls the real view the way the page calls it. The examples are never written to. Re-run after any edit to an example: `node scripts/view-timing/gen.mjs`. |
| `equivalence.mjs` | Runs every measured function on every engine and compares sha-256 of stdout, plus that `ui:` entries ignore `--engine`. Run before timing; a DIFF means the numbers below are not comparable. |
| `time.mjs` | The campaign: each target run `--runs` times in a fresh process, stdout to the null device, every run bounded by `timeout 600`; median (min, max) with `uptime`'s 1-minute load beside it; `--json <file>` writes the raw numbers; `--cold <substr>` times one C-engine target with an empty `WB_C_CACHE`, which is the C build's compile time. |
| `click-drive.mjs` | The data desk's clock is `.demand`, so a bundled page posts nothing until a click: opens the page in sleepy with `scripts/page-cadence/instrument.html` at the head, clicks one element of a CSS selector and prints the worker's per-op times. |

## Run

```sh
cargo build -p wb-cli --release                      # target/release/wb
cargo build -p wb-wasm --target wasm32-unknown-unknown --release   # for the page rows
node scripts/view-timing/gen.mjs   # first: the measured .bench files are generated, not committed
node scripts/view-timing/equivalence.mjs             # must end "all engines agree"
node scripts/view-timing/time.mjs --runs 7 --json <scratch>/times.json
# the real pages, for the frame split:
./target/release/wb bundle examples/reaction-diffusion/reaction.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out <scratch>/reaction.html
node scripts/page-cadence/drive.mjs <scratch>/reaction.html --seconds 6 --keys ""
node scripts/view-timing/click-drive.mjs <scratch>/datadesk.html "tbody td" --clicks 4
```

`time.mjs` exits non-zero on a trap or on a fallback note on stderr (a function that silently ran on the IR interpreter is not a compiled time), so a red run is a regression, not a slow one.

## Traps

- **`time.mjs` throws "fell back to an interpreter"** → `deskNodes` on `--engine wasm` needs `--depth 100` (its widest frame is 605 locals, over the compiled stack at the default depth 372); the row for it passes that flag. (confirmed 2026-12-11)
- **The C engine's first run looks like the run** → the compiled binary is cached by hash in `WB_C_CACHE` (else `~/.cache/wb/c`); `time.mjs` gives every `c` row one cache directory, and `--cold` times the build apart. (confirmed 2026-12-11)
- **A view's numbers look tiny** → a whole `wb bench run` is process start, parse, check, lowering and the run; `time.mjs` prints the parts (`rx.check`, `rx.lower`, `rx.start`) and the slope targets (`colorN`, `deskComputeN`) divide the difference of medians at two sizes. (confirmed 2026-12-11)
- **`wb bench run <file> <view function>` says "no function"** → a `ui` entry is not a file function; call it as `ui:<entry> <state function> <program> [<view function>]`, with the state and `View` from zero-argument functions *of the entry file* (hence the fixtures in `gen.mjs`). (confirmed 2026-12-11)
- **A regenerated `measure.bench` fails to check after an example edit** → `gen.mjs`'s fixtures call the example's functions with the signature they had when written (the split changed `compute` and broke six fixture calls); after a signature change, `wb bench check` the generated file before timing. (confirmed 2026-12-15)