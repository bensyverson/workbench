# bench-wasm slice 2, measured: heap workloads, per-step cost, bridged primitives and compile time

*2026-12-06 (late), leaf `hmeV71` (meas60), under `hgMskr`. Tree at `bb36f510`; release `wb` and the interp-speed runner built from it; node 26.13.1, 18 cores, macOS. Every table names its command and the `uptime` load at the run. The leaf's native-lowering parts were superseded by the "Optimizing compiled Bench" tree (`ft80ld`); this is the measurement and the findings only. Nothing in a crate changed.*

## What this says

- **Compiled PEG meets the bar.** `time.mjs --only peg` gives 0.95x and 0.96x warm JS in two runs (bar: at most 3x), with every engine's result equal to JS's. Session 59 measured 0.77x to 1.09x; no regression.
- **A hook's per-step cost on the compiled engine is a fixed cost near 6 us plus the hash by state size, and both are mostly bridge and session work, not generated code.** On a minimal Program the compiled engine takes 5.9 us per step against the tree walker's 2.6 us; with a 1 MB state it takes 8.1 ms against 2.9 ms. The profile puts the extra in reading the state back out of the region item by item to hash it (about 63% of the hash's time at 1 MB), and in the allocator and layout work per call (about 36% of the minimal run's profile). Generated code is under 1%.
- **Compiled hooks win only when the step does real arithmetic.** An FM-shaped step (four operators with feedback, a block of samples per step) is 7.5x faster than the tree walker at 128 samples a step, 10x at 512, and slower than it for a step that does nothing.
- **Compile time is small.** 1.2 to 1.4 ms cold for the FM-shaped Programs, 4.3 to 4.5 ms for the PEG playground legs and 8.4 to 9.4 ms for the data legs (node, V8 steady state), of which LIR lowering, encoding and instantiating are 0.5, 2.3 and 3.7 ms.

## 1. PEG against JS and the interpreters (criterion `fST`)

`node scripts/interp-speed/time.mjs --only peg --samples 5`, load averages 4.34 7.23 10.37 at start, 3.99 7.06 10.28 at the end (`uptime`, 22:44). Compiled rows steady (`--no-liftoff`, the default). Per statement parsed, large 400, small 20:

| Row | us per statement | x JS | Fixed (small run) |
|---|---|---|---|
| JS warm | 12.44 (cold first call 27.18; spread 27%) | 1 | |
| tree (bench-eval) | 309.98 | 24.9 | 10.9 ms |
| ir | 478.23 | 38.4 | 14.3 ms |
| wasm tree | 452.53 | 36.4 | 10.1 ms |
| wasm ir | 633.43 | 50.9 | 14.9 ms |
| **wasm compiled** | **11.78** | **0.95** | 3.0 ms |

Every engine's result: 9801 nodes, 76,988 steps, 2,600 memo hits, equal to JS's (`time.mjs` flags a difference; none). A second run, `node scripts/interp-speed/time.mjs --only peg --samples 7 --skip-interp` at load 3.36 3.92 7.11: JS warm 12.19 us, compiled 11.69 us, **0.96x**, spread 1%, same result. The default depth budget (372) was enough: the widest frame is 61 locals after the locals reuse (`reuse-locals`, leaf `UTWNC0`), so no `--depth` flag. It is within 3x with room to spare; it is faster than JS in V8's steady state. Ratios are the figure; the JS row's 27% spread says compare within a run.

## 2. Bridged primitives (criterion `iw9`)

**PEG.** `target/peg-profile/release/peg-counters <dir> base 400` (the port as `scripts/peg-profile/variants.mjs <dir>` writes it; load 5.0): **802 bridged calls per 400-statement run**, all `chars` (`String.chars` 401, `chars` 401); no other primitive is bridged (the table has `join`, `String.chars`, `chars`, and `join` was called 0 times). The LIR interpreter ran it in 502 ms, the IR interpreter in 201 ms, 0 copies, same result and counts. The compiled module is 56,428 bytes (57,782 with names).

Time share, from a V8 profile of five 400-statement runs: `node --cpu-prof --cpu-prof-interval 50 --cpu-prof-dir <d> scripts/peg-profile/time-variant.mjs <dir>/peg-base.bench pegWork @<dir>/args-400.json @<dir>/args-400.json 400 400 --samples 5 --liftoff` then `node scripts/peg-profile/cpuprof-groups.mjs <d>/*.cpuprofile 12` (load 4.9; `--liftoff` because a profile cannot use the steady mode). The profile includes the front end (check, lowering, encoding: 35.4%), which `time.mjs` does not count. Of the rest:

| Group | Profile share | Share of generated + bridge |
|---|---|---|
| generated module | 36.3% | 91.7% |
| bridge: Rust allocator | 1.4% | |
| bridge: codec and memory access | 1.3% | |
| bridge: bench-rt primitive | 0.6% | |
| **bridge, all groups** | **3.3%** | **8.3%** |

So about 8% of compiled PEG's time is the bridge. The compiler-toolkit study's constants (295 ns per call plus 13 ns per argument item) put 802 calls at 0.24 ms of the 4.7 ms run for the call alone (5%), so the figures agree in size. The profile ran under Liftoff, which slows generated code, so the steady-state bridge share is a little higher than 8%, not lower. After the native `slice`, string primitives, map lookups and `startsWith` lowerings of the optimization tree, the bridge no longer sets PEG's speed.

**The stage 2 legs' hooks.** Not measured as per-primitive counts: `wb bench play` does not expose a bridged-call counter, and `wb bench lir` prints a function's primitive table, not a Program's hooks. What is measured is time by group, from a profile of the leg's parity script (`step-time.mjs legs`, below) run 300 times warm on the compiled engine: `node --cpu-prof --cpu-prof-interval 50 --cpu-prof-dir <d> scripts/interp-speed/step-time.mjs legs --repeat 300 --engines wasm --leg <langplay-sonnet|data-sonnet> --liftoff` and `cpuprof-groups.mjs` (load about 2 to 4):

| Leg | front end (check, build, lower, encode) | generated | bridge: allocator | bridge: layout | bridge: codec | bridge: primitive | other |
|---|---|---|---|---|---|---|---|
| langplay-sonnet | 62.5% | 0.6% | 11.7% | 3.9% | 3.1% | 2.1% | 16.2% |
| data-sonnet | 33.4% | 3.9% | 18.3% | 10.1% | 9.1% | 8.9% | 16.3% |

Read with care. Each `bench play` call re-checks and rebuilds, so the front end is in every run; and the "bridge" groups include the codec of the steps' ports and of the state read back to hash, not only primitives. The `bench-rt primitive` row alone is the primitive's own work. What it does say: in these hooks generated code is about 1 to 4% of the profile and the bridge machinery (everything on the Rust side of the call: allocator, layout, codec, primitive) is 21% and 46%. For the playground and the data legs the next speed work is the bridge's per-call cost (layout recomputed per call, allocator), which the optimization tree's "bridge cost" leaf worked on for functions, not the session's per-step path measured here.

## 3. wb-run's per-step cost (criterion `iw9`)

New tool: [`scripts/interp-speed/step-time.mjs`](../scripts/interp-speed/step-time.mjs) (README row added). It runs `wb bench play` in the interp-speed runner in node, on each engine, at two step counts, and divides the difference of the medians (fresh runner instance per sample, so the compiler's cache is empty each time) by the difference in steps: build, compile, `init` and the first hash drop out. The program is a ticking Program (period 0.01 s) whose `step` does `st.n += 1`; its state also holds a list of `size` f64. `lir` is the LIR interpreter running inside wasm, not generated code; `wasm` is the compiled engine. Every row's final step prints the same hash on all four engines (the tool says so, and it would say otherwise).

`node scripts/interp-speed/step-time.mjs steps --samples 3`, runner steady, load 2.31 5.10 8.85 at start:

| State | Steps | tree | ir | lir (interpreter in wasm) | wasm compiled | compiled / tree |
|---|---|---|---|---|---|---|
| 8 items (64 B) | 501 to 2,501 | 2.58 us | 2.79 us | 10.12 us | 5.93 us | 2.3x |
| 1,280 f64 (10 KB) | 501 to 2,501 | 31.20 us | 31.35 us | 76.79 us | 83.10 us | 2.7x |
| 131,072 f64 (1 MB) | 101 to 501 | 2,920.74 us | 2,923.66 us | 7,088.02 us | 8,087.89 us | 2.8x |

Spreads were 0% to 5% except the minimal row's compiled sample in the profile re-run (19% under Liftoff). Three samples per row: a rerun with 7 at the profile's liftoff mode gave 7.07 us for the minimal compiled row, so treat 5.9 as a figure good to about 20%.

**Reading it.** With the hash in every step, the cost has two parts, fitted from the three sizes:

| Engine | Fixed per step (8-item state) | Hash and per-step state cost, per KB of state |
|---|---|---|
| tree | 2.6 us | 2.86 us/KB (10 KB) and 2.85 us/KB (1 MB): about 350 MB/s |
| compiled | 5.9 us | 7.72 us/KB (10 KB) and 7.89 us/KB (1 MB): about 130 MB/s |

The per-KB costs are the same at 10 KB and 1 MB on each engine, so the hash is linear in the state, with nothing quadratic at 1 MB. The state is 8 bytes per f64 in memory; the canonical form's size was not measured, so the per-KB figures are per KB of in-memory state.

**Why the compiled hash is 2.7x the tree's.** A profile of the 1 MB compiled run (`node --cpu-prof --cpu-prof-interval 100 ... step-time.mjs steps --samples 3 --engines wasm --sizes 131072 --liftoff`; the profile includes the 1 MB `init`, which is in the fixed part) puts `wb_base::sha256::compress` at 36.9% of self time and the layout reader at about 55%: `bench_lir::codec::Codec::get` 23.9%, `WasmBackend::load` 10.6%, `LayoutReader::item` 9.0%, `Resident::hash` 8.1%, `Val` drop glue 4.0% and `Val::take_children` 3.2%. The sha256 alone is about 2.9 us/KB, the tree's whole per-KB figure, so the tree's path costs the hash plus a thin Val walk and the compiled path adds the reader, which loads the state one item at a time through the backend. Reading a flat list's items as one slice (as `read_block` does) is what the hash path would gain from first; that was not tried, being product code.

**The fixed 5.9 us.** A profile of the minimal Program on the compiled engine (liftoff, 7 samples, 501 to 2,501 steps) has the generated module at 0.9% and the bridge's Rust-side work at 28.7% (allocator 13.1%, layout recomputed per call 7.6%, codec 4.9%, primitive 3.1%; `wb_run::engine::WasmHooks::call` and `wb_run::log::hex` appear among the top functions); the rest is the front end (36.1%) and "other" (34.3%, node's idle, GC and JS, which includes the timing loop). Per step the compiled engine does a hook call through the session (arguments written, `step` called, results read), a hash, and the record's bookkeeping. The step's own work is not the cost. A Program whose step does little is slower compiled than interpreted; one whose step does arithmetic is faster (next section).

## 4. The FM synth's step rate

`node scripts/interp-speed/step-time.mjs fm --samples 3`, load 2.48 4.60 8.37 at start. The Program (`fmProgram` in the tool) is FM-shaped, with placeholders' freedom: a four-operator chain with feedback, `block` samples rendered per `step` into the state's `block` list, tick period `block / 48000` s. Equal final hashes on all four engines.

| Samples per step | Steps per second of audio | tree | ir | lir | compiled | compiled / tree |
|---|---|---|---|---|---|---|
| 16 | 3,000 | 28.39 us | 37.64 | 49.23 | **11.21 us** | 2.5x faster |
| 64 | 750 | 103.07 | 136.97 | 126.97 | **17.66** | 5.8x |
| 128 | 375 | 199.23 | 267.80 | 226.80 | **26.52** | 7.5x |
| 512 | 93.75 | 782.62 | 1,055.83 | 813.14 | **77.09** | 10.2x |

Compiled fit: about **9 us fixed plus 0.133 us per sample** (from 16 and 512: slope 0.133, intercept 9.1; 128 predicts 26.1 against the measured 26.5). Each sample is a four-operator chain with four `sin` calls, a feedback term and a push. The fixed 9 us contains the 5.9 us floor of section 3; the rest (the extra state fields, the block list's allocation) was not decomposed.

**What the audio design should know.**

- **Per-step floor.** A step costs at least about 6 us on the compiled engine even when it does nothing. A step per sample (48,000 steps a second) would spend about 0.28 s of every second on the floor alone: not viable. A block of 64 or more samples per step is: 128 samples (2.67 ms of audio) costs 26.5 us, 1.0% of a core at 375 steps a second; 16 samples costs 3.4% of a core.
- **Per-sample cost grows with voices, not with block size.** One voice is 0.133 us per sample; sixteen voices in one step would be about 2.1 us per sample, so a 128-sample block would take about 280 us of its 2.67 ms (11%). That is an extrapolation, not a measurement: the Program here has one voice, and a voice manager that holds voices in a list was not timed.
- **The tree walker is not an option for audio.** At 128 samples per step it takes 199 us (7.5% of a core) for one voice, and 16 voices would be about 3 ms of a 2.67 ms block.
- **Hash cost grows with the state.** The hash is part of every step: 7.9 us per KB of state on the compiled engine. A state holding the block (128 f64 is 1 KB) adds about 8 us per step; a 10 KB state (a delay line, a wavetable) adds 77 us a step, which is 3% of a 128-sample block's budget but dominates the step. Keep large tables out of the state (in a `param` or a constant) or make them small; a recorded run's hash cost per step is paid whether or not a record is kept.
- **Not measured**: the page's real cost (the audio worklet's hand-off, `Time`'s exact-seconds arithmetic at 1/375 s periods in a long run, events arriving between ticks), jitter of the main thread, and WebKit's wasm tier. These were in node, on one core, with nothing else running but the planners' builds.

## 5. Compile time by hook program (criterion `iw9`)

`node scripts/interp-speed/step-time.mjs compile --samples 9` (runner steady) and the same with `--liftoff` (V8's own tiering, which is what a page gets before tier-up). A fresh runner instance per sample, so the compiler's cache is empty; init only (`--until 0`). Method: the compiler caches by the printed IR, so a second identical run in the same instance skips everything after IR lowering; cold minus warm prices **LIR lowering + encoding + instantiating**. `instantiate` is timed directly around the web layer's `instantiate` import (`web/compiled.js`, `new WebAssembly.Module` plus `Instance`). IR lowering is not cached and so is not in the difference; the `ir` column (the IR interpreter's cold init run) is the upper bound on front end plus IR lowering plus running `init`. Loads: 1.60 3.85 7.71 at the end (22:50).

Steady (`--no-liftoff`), ms:

| Hook program | tree run | wasm cold | wasm warm | cold - warm | of it instantiate | module bytes | ir run |
|---|---|---|---|---|---|---|---|
| minimal holder | 0.26 | 1.15 | 0.66 | 0.48 | 0.054 | 4,621 | 0.66 |
| fm-voices (parity fixture) | 0.25 | 1.20 | 0.72 | 0.50 | 0.051 | 5,527 | 0.62 |
| fm-synth (parity fixture) | 0.26 | 1.18 | 0.68 | 0.50 | 0.055 | 5,359 | 0.74 |
| fm 4-op block of 128 | 0.46 | 1.37 | 0.78 | 0.57 | 0.060 | 6,827 | 0.97 |
| seeded (walker) | 0.28 | 1.26 | 0.77 | 0.50 | 0.052 | 5,883 | 0.67 |
| langplay-sonnet (lisp) | 0.67 | 4.27 | 1.92 | 2.26 | 0.093 | 43,912 | 1.41 |
| langplay-haiku (playground) | 0.71 | 4.51 | 2.16 | 2.34 | 0.099 | 47,505 | 1.40 |
| data-sonnet (sales) | 3.69 | 9.42 | 5.47 | 3.86 | 0.108 | 65,929 | 5.80 |
| data-haiku (sales) | 6.72 | 8.73 | 5.03 | 3.69 | 0.110 | 63,928 | 11.19 |

Tiering (V8 defaults), ms: the same programs, wasm cold 2.0 to 2.5 (FM-shaped), 6.2 and 6.4 (playground legs), 12.7 and 11.5 (data legs); cold minus warm 0.87 to 1.54, 3.8 and 3.9, 6.6 and 6.0; instantiate 0.16 to 0.82, 0.91 and 0.95, 0.22 and 0.22. (Instantiate varies run to run by 5x for the small modules; the sum of the medians is what to read.)

**Caveats.** The instantiate figures look too small for a 44 KB to 66 KB module: V8 compiles wasm lazily by default, so function bodies are compiled at their first call, and that cost lands in the first call of the cold run (inside "cold - warm"), not in the import. The sum "cold - warm" is therefore the figure to quote, and `instantiate` is the module and instance creation only. These are one process in node; a page's V8 or WebKit differs. **WebKit headless was not run:** Safari.app and `safaridriver` are present on this machine, but there is no headless harness in the repo to drive them without a window and Remote Automation enabled, and the brief records WebKit only where available. The compile-time column for the page is therefore node's only.

The stage 2 legs' sources are the leg directories under `scripts/bench-pkg-dogfood/legs/` (packages and data included, through the runner's new `set_sources` export); the FM fixtures and the seeded Program are cut from `crates/wb-run/tests/parity/mod.rs` and `crates/wb-run/tests/seeded/mod.rs`.

## 6. Whole parity scripts on the stage 2 legs

`node scripts/interp-speed/step-time.mjs legs --repeat 10`, load 1.6 to 2.9: each leg's parity script (the log of `crates/wb-run/tests/parity/mod.rs`'s playground and data scripts, run to 3 s) per engine, one cold run then the median of 10 warm. Final hash equal on every engine in every row. Each call re-checks and rebuilds the source, so the figure includes the front end:

| Leg | tree | ir | lir | compiled |
|---|---|---|---|---|
| langplay-sonnet, `lisp` | 0.73 ms | 1.41 | 3.27 | 2.74 |
| langplay-haiku, `playground` | 0.78 | 1.47 | 4.14 | 3.40 |
| data-sonnet, `sales` | 10.54 | 17.66 | 77.15 | 11.90 |
| data-haiku, `sales` | 25.12 | 43.57 | 186.26 | 10.54 |

Compiled is 2.4x to 3.7x slower than the tree walker on the two playground legs (the script is 14 steps of tiny work: the floor of section 3 and the cold compile dominate), about even on data-sonnet and 2.4x faster on data-haiku. The playground's cost is therefore not the compiled engine's to fix at this size; PEG itself (section 1) is where the compiled code earns its keep.

## 7. Corpus, sweep and hooks parity status

Recorded from the done leaves under `hgMskr` (`2V20fm`, `4t2h3R`, `efz4L8`) and re-run here at `bb36f510`:

| Check | Command | Result |
|---|---|---|
| The corpus | `cargo test -p bench-lir --release --test it lower_corpus -- --nocapture` | **264 compile**, 10 not lowered to IR by bench-ir, 1 refused ("constant that traps"); cut-budget runs compiled 613, trapped 613 (was 220 compiled at slice 1's end) |
| The ports | `... lower_ports` | every entry of optics, PEG and calc compiles and agrees (ok) |
| The packages' hooks on the LIR engine | `... lir_packages` | 8 passed; the leg hook tests agree (`hooks compiled 161; refused by form: {}` in the one test that prints it); the leaf's note counts 696 hook runs compiled, none refused, cut budgets included |
| The fast seeds | `... lower_seeds` | **200 of 200** compile and agree |
| The prerelease sweep (one file, as the rules allow) | `cargo test -p bench-lir --release --test it lower_seeds -- --ignored --nocapture` | **5000 of 5000** compile and agree (seeds 1,000 to 6,000), 20.3 s at load 3.7 |
| Hooks parity through real wasm | `cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev`, `touch` its wasm, then `node --test crates/bench-wasm-check/tests/run_parity.test.mjs crates/bench-wasm-check/tests/slice2.test.mjs` | 9 of 9 pass: the seeded scenario's golden text on the compiled, IR and LIR engines; the FM-shaped fixtures and the four stage 2 legs hold the tree's record on every engine at every cut budget; rebuild, drop-under-borrow, refusal and Rng probes; the 14 slice 2 programs |
| wb-run's own | `cargo test -p wb-run` | 228 passed, 3 ignored, 0 failed (plus 9 unit tests) |

**Hooks parity status:** every scripted run's state hashes, emitted records and stop points equal the tree walker's on the IR interpreter, the LIR engine and the compiled engine through real wasm, at the default budget and with each of steps, depth and cells cut one short. The measurements here add one more check of the same thing: in every row of sections 3, 4 and 6 the last step's hash line was equal on all four engines.

## What the backlog's "primitives first" stage should take from this

- PEG's bridge share is about 8% and it is already at 0.95x JS, so no further string or list primitive is needed for it. The one remaining bridged primitive is `chars` (2 calls a statement).
- For hooks, the cost to attack is on the session's per-step path, not in primitives: the layout recomputed per call, the allocator, and reading the state item by item to hash it (`Codec::get` and `Backend::load` per item). Reading a flat list's items as one slice in the hash reader would be the first change; it is about 60% of the 1 MB hash. This is not a primitive, so it is a new leaf, not the "primitives first" stage.
- A step that does nothing is slower compiled than on the tree walker (5.9 against 2.6 us) at every state size above a few bytes. This matters for the page's other Programs (the gallery's Programs mostly do little per tick); whether it matters in practice depends on their step rates, which this leaf did not survey.

## Traps found

- A state's hash is paid on every step, compiled or not, and on the compiled engine costs about 8 us per KB: a Program that keeps a large table in its state pays it every step.
- `step-time.mjs compile` prices LIR lowering, encoding and instantiating only as cold minus warm in one runner instance; a figure from a fresh process for each run would include V8's first-call wasm compile of the runner itself (about 2.5 s in steady mode).
