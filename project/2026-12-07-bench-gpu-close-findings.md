# bench-gpu: the close findings

*2026-12-07, leaf `AB2Tus` (gpu67), the close of `4Czla0` ([the bench-gpu plan](2026-12-07-bench-gpu-plan.md)). Measured on `a23ba0d6` plus this leaf's test-only and doc changes, on `Apple GPU` (vendor `Apple Inc.`, WebGL 2.0, through WebKit, float readback yes: `node scripts/gpu-parity/cli.js renderer`).*

## What was built

A `gpu (<P>) -> <R>` function type and a slot check (`bench_ir::check_gpu_slots`, R001 to R009); `crates/bench-gpu`: a verified GPU LIR (Y001 to Y010), the lowering from Bench IR with the proof pass that admits some trapping operations, aggregates (records, tuples, enums, unions, optionals, lists with a `max`) and captures as uniforms, a GLSL ES 3.00 emitter with a line map and uniform table (a framed `main` for the surface), and the parity comparison (`bench_gpu::compare`); the `shade` package; the `surface` node and `web/gpu.js`; `wb gpu`; the pixel debugger's seam; and the browser parity script `scripts/gpu-parity/`. The READMEs of [bench-gpu](../crates/bench-gpu/README.md), [bench-ir](../crates/bench-ir/README.md) and [gpu-parity](../scripts/gpu-parity/README.md) are the detail.

## What this leaf closed

| Item | State | Command |
|---|---|---|
| `[decide.gpu]` final | "provisional" and "draft" dropped from the rule, Q5's line, the section titles "GPU functions" and "A GPU surface", and the stale "does not check yet" bullets (aggregates and the proofs are built) | `grep -n "decide.gpu\|(draft)" kit/bench/MODULES.md kit/bench/VIEWS.md` |
| `decide.gpu` leaves PENDING | `PENDING` is empty; one passing and four refusing tests (R001, R002, R004, R007) in `crates/bench-ir/tests/it/decide_gpu.rs`, which `coverage_modules.rs` reads by path | `cargo test -p bench-check --test it coverage_modules -- --nocapture`; `cargo test -p bench-ir --test it decide_gpu` |
| Every refusal code has a test naming it | R001 to R004 and R006 to R008 in `bench-gpu/tests/it/refusals.rs`; R005 (retired) by `the_retired_r005_is_never_made` (new); R009 in `bench-ir/tests/it/gpu_slots.rs`; Y001 to Y010 in `bench-gpu/tests/it/verifier.rs` | `grep -rlE 'Code::R00[0-9]\|"R00[0-9]"' crates/*/tests`; `grep -rlE 'Rule::Y0[0-9]{2}' crates/bench-gpu/tests`; the test names are in the bench-gpu README, "Tests" |
| The `[gpu.*]` ids | **not** made bold rules (the brief named only `decide.gpu`): parked, [the backlog](backlog.md) "The `[gpu.*]` ids as rules" | |
| Parked items | five backlog entries, each with its un-park trigger: images and samplers, multi-pass and accumulation, WGSL and compute, a uniform buffer past R008, `u8` `u16` `i16` | `grep -n "^## 2026-12-07: " project/backlog.md` |

**The audit found two gaps and one drift.** R005 (retired) had no test; the new test holds that the number is taken and nothing in the crate makes it. **R009**, the slot check's code for a function value it cannot follow, was in the bench-ir README and its tests but not in MODULES.md's codes table or the bench-gpu README's: both have it now, and MODULES.md's table says R005 is retired. The audit's method: every `Code::R0nn` and `Rule::Y0nn` in `crates/*/src` (R001 to R009 and Y001 to Y010) must appear in a test file, checked by the greps above, then each hit read to see that it asserts the code and not only mentions it.

## The parity figures

`node scripts/gpu-parity/cli.js check` (release `wb`: `cargo build --release -p wb-cli`; sandbox off, since sleepy launches WebKit through macOS services), run 2026-12-07 on the renderer above, **every case within the kit's figure of 1e-3 per component with alpha exactly 1**. Worst per case:

| Case | Grid, param sets | Worst difference |
|---|---|---|
| `noise` (`shade`'s `vnoise` and `fbm`) | 64, 3 | 1.8e-5 |
| `lens` (a captured `[Optic max 16]`) | 64, 3 | 0 (under 5e-7) |
| `chart` (Lens Bench's test chart, 12 rays a pixel) | 64, 3 | 6.4e-5 |
| `swirl` | 150, 3 and 74, 3 | 0 (the picture is piecewise constant) |
| `bulge` | 150, 3 | 0 |
| `domain-warp` | 132x90, 9 | 2.18e-4 |
| `domain-warp-stress` (figure overridden to 1e-2 with its reason) | 132x90, 6 | 5.181e-3 |
| `coverage` | 64x48, 3 | under 1e-6 |

`node scripts/gpu-parity/cli.js faults`: 13 of 16 planted faults in the emitted GLSL caught, the control within the figure, and the three that escape each carry their reason (`red-nudged-small`: 5e-4 is under the figure; `frame-origin-dropped`: swirl's frame starts at the origin; `mediump`: this GPU runs it as 32-bit). **The stress case is the one figure left unexplained**: 5.181e-3 is the number the JS kit recorded in the M2 findings, so the overshoot is not new and its cause is still not established (a fused multiply-add on this GPU is one candidate). It measures the GPU, not the lowering: the IR interpreter and the test-only GPU-LIR interpreter agree bit for bit in `cargo test -p bench-gpu`.

**Criterion `0y5` (the fields examples, rewritten as Bench, render within tolerance of the interpreter): passes.** The fields sketches are `examples/fields-live/` (`fields.bench` swirl, `bulge.bench`, `domain-warp.bench`, `coverage.bench`); the JS sketch's image half is parked.

## Size, and Ben's question 1

`cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `gzip -9 -c target/wasm32-unknown-unknown/release/wb_wasm.wasm | wc -c`, on `a23ba0d6`: **2,436,897 bytes** (`SIZE` held 2,340,726, so +96,171, +4.1%; that is everything landed since the last record, not bench-gpu alone). bench-gpu's own share was measured when it first linked: +53,455 (2,034,481 to 2,087,936, +2.6%, leaf `mgp1Vd`), under the plan's estimate of +60 to 200 KB. `crates/wb-wasm/SIZE` and its README now record the figure. The core passed 2 MB before bench-gpu was linked and 2.2 MB since without it.

**Question 1 (accept the one module, or split the editor and run instances when bench-gpu lands) has no recorded answer**: the handoffs of sessions 60 to 66 and the plan do not hold one. The one module stands in practice, under Ben's ruling (2026-12-07) of no size work until the first finished workbench and one targeted pass after it, so the question is subsumed by that pass, not answered. It should go to Ben in that form: bench-gpu is a small part (about 2% of the core) of a core past 2.4 MB, and the split would be for the whole editor, not for the GPU.

## What the dogfood changed

The blind legs ([the dogfood findings](2026-12-07-actions-audio-gpu-dogfood-findings.md), section 3) read the drafts of the `gpu` function and the `surface` node and wrote three tasks (a patchwork texture, Lens Bench's per-pixel view, a plot). What reached the text and the tools:

- **Float to integer stayed three steps** (floor, clamp, convert), with a worked example in `[gpu.whole]`, the `shade` package's cell helpers and the proof pass admitting `int(floor(<x>).clamped())`; no one-expression conversion. No leg called the route unnatural once read; the range-typed `let` was the odd part.
- **The `gpu` word** read as natural at a builder field; a lambda bound to a `let` needs the type, now said in `[gpu.surface]`.
- **The surface's rectangle and `y` up** were clear; `(x, y)` is the least corner, now said in `[gpu.surface-attrs]`.
- **Params as uniforms** (`f32(<param>.value)`) were clear to every leg, and a view that captures `f32` locals (not the param) was the shape that served.
- **The gaps the legs met as predicted** (`f32 in`, `.clamped()`, R007 on `int(<x>)` and on `vnoise` and `fbm`, R002 on a list capture) are the leaves this close follows: `proof`, `aggregates` and `shade`. The size of the massage the legs needed is in the dogfood findings; the table above is what is built.

## What is left

- The `[gpu.*]` ids as bold rules with their own tests (backlog).
- The five parked items (backlog).
- The stress case's unexplained 5.181e-3.
- Question 1 for Ben, with the size pass.
