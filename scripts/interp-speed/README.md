# interp-speed: how fast is interpreted Bench?

> **JS arms removed 2026-12-09** (the JS kit retired; last commit holding them `f17fc1ef`): `time.mjs`, `fm.js` and the JavaScript columns below are gone with the JS originals they timed. `step-time.mjs`, `wasm-mode.mjs` and the `.bench` workloads stay; the Rust tests read the `.bench` files.

Times hot Bench code through the Rust core's two interpreters (bench-eval's tree walker, `--engine tree`, and the bench-ir interpreter, `--engine ir`), natively and in wasm, against the same computation in plain JavaScript. Written for the spike in [the interpreter speed findings](../../project/2026-12-05-interpreter-speed-spike.md) (leaf `Kc6Hr9`).

## Workloads

| Name | Bench | JavaScript | Unit |
|---|---|---|---|
| `fm` | [`fm.bench`](fm.bench) `voice`: one FM voice, 4 operators in a chain with feedback, a one-pole ADSR each, per sample | `fm.js` (deleted), the same arithmetic in the style of `examples/gallery/fm-synth/fm/synth.js` | one sample at 44.1 kHz |
| `spot` | the optics port (`crates/bench-eval/tests/ports/optics.bench`) plus [`optics-driver.bench`](optics-driver.bench) `spotWork`: `aimedRay` over an n by n pupil grid, 3 wavelengths, one field at 0.15 rad | Lens Bench's own `trace.js` (`aimedRay`, `atPlane`) in the same loops | one aimed ray |
| `raw` | `rawWork`: one `traceRay` per ray across the entrance | `trace.js`'s `traceRay` | one raw ray |
| `peg` | the PEG port (`crates/bench-eval/tests/ports/peg.bench`) plus [`peg-driver.bench`](peg-driver.bench) `pegWork`: one `runParse` of the calculator grammar (`golden/ports-peg.json`) over a generated program of n statements (`let` and `fn` lines alternating, built by `time.mjs` and passed as an argument) | `examples/gallery/playground/langplay/peg-run.js`'s `runParse`, same grammar and text | one statement parsed |

`peg` is the heap-heavy workload (maps, strings, recursive unions); its row prints the parse tree's node count and the parser's steps and memo hits, and `time.mjs` flags any engine whose result differs from JS's. Its compiled row prints `interpreted: <note>` while the program does not compile (it does not throw; only workloads marked `mayFallBack` do this). The lens is the `double-gauss@1000000` system from `crates/bench-eval/tests/golden/ports-optics.json`. Each row prints its results too, so a reader can see all engines did the same work.

## Run

```sh
cargo build --release -p wb-cli                       # target/release/wb, the native rows
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml \
  --target-dir target/interp-speed                    # the wasm rows (optional)
node scripts/interp-speed/step-time.mjs steps|fm|fmsynth|compile|legs [--samples N] [--engines tree,ir,lir,wasm]   # time.mjs, the JS-vs-Bench table, is deleted: see the note at the top
```

**Which V8 tier the compiled rows time.** By default in V8's steady state: [`wasm-mode.mjs`](wasm-mode.mjs) runs the tool again under `node --no-liftoff`, so the runner's code and every generated module are compiled optimized before they first run (the first call costs about 2.5 s; the samples after it spread a few percent). Each tool prints its mode (`compiled rows steady (--no-liftoff)`). `--liftoff` gives the old behavior, V8's own tiering (Liftoff first, optimized later), whose compiled rows move 15 to 30% while the runner tiers up; the JS and native rows are the same either way. `scripts/peg-profile/time-variant.mjs` and `scripts/lir-counts/time-exp.mjs` take the same `--liftoff`. Profiles (`--cpu-prof`) cannot use the steady mode (the compile would be most of the profile): pass `--liftoff` to them.

Flags: `--depth N` gives every Bench row that depth budget (the host default is 372; the compiled engine runs a program only when its widest frame fits that many times in its 800,000-byte stack; the PEG port's widest frame was 759 locals before leaf `UTWNC0` reused locals, which fit 130 frames and so needed `--depth 100`, and is 67 now, which fits 1,333 and runs compiled at the default); `--skip-interp` times only JS and the compiled rows (the interpreters take minutes on `spot`); `--strip` adds the compiled rows with checked arithmetic, the budget's charges, or both left out of the emitted code (`bench_wasm::Strip`, through the runner's `set_strip`; same process, same run), as four settings interleaved over the rounds (each round samples every setting once, and the first setting rotates), with an `unstripped` row from the same rounds and each setting's per-round large times printed (`rounds <setting> large ms ...`), so an order bias shows. The `wasm compiled` row is `--engine wasm` in the runner; it fails the run if the program fell back to the IR interpreter (the runner's `note_ptr`/`note_len`).

**Method.** A Bench row runs the workload at a small and a large size and divides the difference of the two medians by the difference in units, so process start, parse, check and lowering drop out (the small run's time is printed as `fixed`). Native rows spawn `wb bench run … --engine <e>` with step and cell budgets raised to 10^11; wasm rows call [`wasm-runner/`](wasm-runner/lib.rs), the same `wb_commands::run_cli` compiled to wasm, in node's V8. The JS row is in-process: one cold call (printed), then the median of at least 7 warm calls at the large size. `spread` is the interquartile range over the median.

[`wasm-check.html`](wasm-check.html) is a page that generates wasm bytes at run time and compiles them five ways (and in a blob Worker), then prints the page's CSP from a provoked violation report. Open it from `file://` or publish it as an artifact; `#machine` holds a plain-text copy of the results.

[`table-probe/`](table-probe/) is the bench-wasm design's probe (`project/2026-12-05-bench-wasm-design.md`, section 5): a stand-in core that exports its memory and function table, and `probe.mjs`, which generates a module at run time that imports both, and has the core call it through a function pointer (main thread and Worker). Build and run:

```sh
RUSTFLAGS="-C link-arg=--export-table -C link-arg=--growable-table -C link-arg=-zstack-size=25165824" cargo build --release \
  --target wasm32-unknown-unknown --manifest-path scripts/interp-speed/table-probe/Cargo.toml
node scripts/interp-speed/table-probe/probe.mjs
```

**[`program-step.mjs`](program-step.mjs): one Program of your own.** ms per compiled step (wasm in V8, views not run): `node --no-liftoff scripts/interp-speed/program-step.mjs <program>:<steps per second>:<file.bench>[:<package dir>]`, several specs at once.

**[`photo-gen.mjs`](photo-gen.mjs): the photo filter's steps.** A Program whose `step` needs a picture the host decoded cannot be timed idle, so `node scripts/interp-speed/photo-gen.mjs preview|tone|smear <out.bench>` inlines `examples/photo-filter`'s functions under a one-job Program `run` (a slider move's refilter of the on-screen copy, or one slice of the full-size save), and `program-step.mjs run:60:<out.bench>` times it. Preview, tone and smear are three runs; the budget is half of 16.6 ms.

**[`invert-loop.bench`](invert-loop.bench), [`invert-flat.bench`](invert-flat.bench): steps a pixel costs.** One `invert(n)` each (invert R, G, B of `n` RGBA pixels, alpha kept): the first visits the three channels in an inner `for`, the second writes them out. `wb bench run scripts/interp-speed/invert-<loop|flat>.bench invert '[<n>]' --stats --engine <tree|c>` (`wb` 0.2.0 at `e18a84da`, 2026-12-11): at n = 100,000 and 1,000,000, loop 400,001 and 4,000,001 steps (4 a pixel), flat 100,001 and 1,000,001 (1 a pixel); cells 0.25 a pixel in both. Tree and C print the same lines. So the 10,000,000-step budget fits 2,499,999 pixels of loop (2,500,000 traps `steps`) and 9,999,999 of flat (checked on `--engine c`). A step is a `for` pass or a call of a function you declared, not an operation: a helper called per pixel adds a step a pixel.

**[`step-time.mjs`](step-time.mjs): a Program's hooks through wb-run.** Runs `wb bench play` in the wasm runner, on each engine (`tree`, `ir`, `lir` the interpreter, `wasm` the compiled engine), and prints equal-hash checks. `steps [--sizes 8,1280,131072] [--hash-every step|checkpoints|end]` is the per-step cost at two step counts for a ticking Program whose state holds 8 items, 10 KB and 1 MB (so the hash's cost by state size; with `--hash-every` the cost when the run hashes at checkpoints or the end, which leaves a compiled engine's `wb bench play` snapshot read, about 3 ms of a 1 MB state: `crates/wb-run/examples/hash_cost.rs --read` separates the two natively); `fm` the same for an FM-shaped block Program at 16 to 512 samples per step; `fmsynth [--voices N] [--program NAME] [--wb PATH]` the real FM synth (`examples/fm-synth` and its `fm` package, N keys held from 0, default 6): ms of work per second of audio from runs to 1 s and 3 s, on each engine in the runner and natively (`target/release/wb`, every engine but `wasm`, which has no native host), then what opening the run to T 0 costs on `tree` and `wasm` in a fresh runner, for the same text again and for the text with one number edited (a slider's commit: a builder literal the hooks do not read, so since leaf 7ifUxY the compiler's cache, keyed on the program's shape, hits); `compile [--liftoff]` each hook program's cold compile (cold minus warm in one runner instance, plus the `instantiate` import timed); `legs [--repeat N] [--leg <name>]` the stage 2 legs' parity scripts (use `--cpu-prof` with `--liftoff` and `scripts/peg-profile/cpuprof-groups.mjs` for the bridge's share). Steady mode by default like the other tools. The runner's `set_sources` export feeds it the legs' packages and data. Recorded in [the slice 2 measurement](../../project/2026-12-07-bench-wasm-slice2-measured.md).

**A recorded run.** `node scripts/interp-speed/time.mjs --only peg --samples 5` at load averages 2.91 8.55 10.88 (`uptime`, 2026-12-06, 18 cores), release `wb` and runner built from the same tree. Per statement parsed (large 400, small 20): JS warm 11.2 us; tree 343 us (30.8x JS); ir 505 us (45.3x); wasm tree 469 us (42.1x); wasm ir 628 us (56.3x); wasm compiled `interpreted: ... not compiled: map` (the maps leaf had not landed). Since the optimization tree's lowerings the same command at 22:44 on 2026-12-06 (load 4.3 7.2 10.4) gives JS 12.44 us and wasm compiled 11.78 us (0.95x; a second run, 0.96x), the same result; see the slice 2 measurement. Every engine's result: 9801 nodes, 76988 steps, 2600 memo hits, equal to JS's. The JS row's spread was 28%: compare ratios only within a run.

## Traps

- **Absolute times move 20–30% with the machine's load** → compare ratios within one run, and print `uptime` beside a run you record. (confirmed 2026-12-05)
- **Compiled samples spread 15 to 30%, or `--strip` shows checks or charges costing 10 to 20%** → that is V8 still tiering the runner up, which `--liftoff` selects; the default (`--no-liftoff`, steady) and the interleaved `--strip` avoid it. If a default run still spreads over 5%, check `uptime` (the figure holds at a load average under 10). (confirmed 2026-12-06)
- **`v8.setFlagsFromString('--no-liftoff')` inside the tool aborts node 26 ("Check failed: function_feedback")** → set the flag on the command line, as `wasm-mode.mjs` does by running the tool again under it. (confirmed 2026-12-06)
- **`time.mjs` fails to instantiate the runner ("import object")** → the runner imports the core's `instantiate` and `release`; `time.mjs` supplies them from `web/compiled.js`, so a custom loader must too. (confirmed 2026-12-06)
- **`wasm-runner` is its own Cargo workspace** → build it with `--manifest-path` as above; the repository's workspace and gate never build it, so a crate API change can break it unnoticed. (confirmed 2026-12-05)
