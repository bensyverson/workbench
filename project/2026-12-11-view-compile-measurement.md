# What compiling a view would buy: a measurement (leaf wTLXC1, qwen-view)

> **Integrator's note (2026-12-11):** read the `ui:` rows below as whole-command times, state
> included, not as view cost.

Ben 2026-12-11 leans toward compiling view code and wants data first. This measures the same
view code from two example workbenches, interpreted and compiled, and splits what a real frame
spends where it can. The scripts and their README: [scripts/view-timing/](../scripts/view-timing/README.md).
The trigger finding: stage 1 dogfood (leaf `fwu9UV`) saw coloring 65,536 pixels in a view turn a
6 ms step into a 28 ms frame (the sonnet leg's report, measured in Node on a busy machine).

Machine: this M5 Pro, macOS, 2026-12-11 ~09:00–09:15 −0600, load averages 5–10 during the final
runs (other agents were building; every row below prints the load beside it). Every number is the
median of 7 or 9 runs of a whole `wb` invocation unless it says otherwise; the exact command for
each is `scripts/view-timing/time.mjs`'s row label re-run as
`node scripts/view-timing/time.mjs --runs 7 --only <label>`.

## The tables

### What each number is

`wb bench run <file> <fn> --engine <e>` wall time, one fresh process per run. It contains process
start (8 ms), parse and check, lowering (compiled engines), the run, and the answer's JSON to
stdout. The `noop` rows are the file's floor — start, parse, check and its `let` initializations,
which run on every call — so a run's own time is the row minus `noop` on the same engine.

| Row (median ms) | tree | ir | lir | wasm (wasmi) | c | load |
|---|---|---|---|---|---|---|
| reaction: `noop` (floor) | 93.0 | – | – | – | 315.3 | 6.3 |
| data desk: `noop` (floor) | 10.2 | 10.9 | 10.6 | 10.5 | 29.3 | 6.1 |
| parts: start / rx check / rx lower | 8.0 / 132.6 / 255.7 | | | | | 7.8 |
| parts: dd check / dd lower | 14.4 / 17.1 | | | | | 7.9 |
| **reaction view, interpreted** (`ui:culture`, run ≈ row − noop.tree) | **168.8 (≈76)** | n/a | n/a | n/a | n/a | 7.9 |
| reaction: `colorWork` — the example's `picture`, 65,536 cells, Bytes returned | 153.4 (≈60) | 438.0 | 388.5 | 338.0 | 346.2 | 7.9 |
| reaction: `cultureWorkCall` — the view body, gestures left out | 99.8 (≈7) | 302.7 | 393.8 | 392.3 | 430.4 | 6.9 |
| data desk: **view, interpreted** (`ui:charts`, run ≈ row − noop.tree) | **46.2 (≈36)** | n/a | n/a | n/a | n/a | 7.2 |
| data desk: `deskCompute` — the dashboard's two `compute` passes | 39.6 (≈29) | 69.1 | 202.1 | 54.8 | 71.1 | 7.5 |
| data desk: `deskNodes` — pipeline + node tree, gestures left out | 49.8 (≈40) | 89.3 | 254.1 | 99.1¹ | 121.7 | 7.5 |

¹ at `--depth 100`; at the default 372 the wasm engine prints its fallback note and runs on the IR
interpreter. The C engine's binary is cached by hash; a cold build of `colorWork` costs 987.6 ms
once, which no row above includes (rows 2–9 of the cache hold it).

The `c` and `wasm` floors are per-call harness costs the page does not pay: the C engine spawns a
child and (for reaction) re-runs the file's `let` initializations in it — trimming `seedBig`'s
524,288 pushes to 16,384 drops `rx.noop.c` from 315 to 100 ms; the wasmi engine rebuilds its
module per call. The page's core is a resident session, so its compiled calls do not pay these.

### The calibration: does the timing see a known change?

The same coloring loop at 1x, 4x and 16x the cells, the answer kept as a checksum so the engine
does not carry 4n bytes of output (`rx.colorSum`, median of 9, load 5.2–5.5):

| cells | tree | wasmi | c |
|---|---|---|---|
| 16,384 | 104.0 | 331.9 | 378.7 |
| 65,536 (4x) | 124.1 (+20.1) | 329.4 | 364.2 |
| 262,144 (16x) | 180.9 (+56.8 over 4x) | 355.9 (+26.5 over 4x) | 383.7 (+19.5 over 4x) |

Tree walker: 0.31 µs/cell fitted over the span; 4x the cells costs about 4x the loop time (the
4x step at the dish size, +56.8 ms, is 0.9x the fitted prediction — within the noise and the
cache effects at these sizes). The same check on the data desk's pipeline (`deskComputeN`, tree):
0.06–0.07 ms per added order row, and the two methods agree — 425 rows at 0.068 ms/row predicts
the ≈29 ms `deskCompute` run. On the C engine the per-row slope is under the harness's ±10 ms
noise: compiled, the pipeline's 425 rows are too fast to see through one call's overhead.

With the picture written (not just checksummed), the same shape holds but the returned Bytes blur
it (`colorN`, tree: runs ≈37 / 49 / 187 ms at 1x / 4x / 16x above the floor).

### The loop's per-cell cost, and what compiling it buys

Slopes from the checksum rows above (65,536 → 262,144 segment), and the dish-sized loop they
predict:

| engine | µs/cell | 65,536 cells | vs tree |
|---|---|---|---|
| tree (the walker the page's core runs, natively) | 0.29–0.31 | ≈20 ms | 1x |
| wasm (wasmi, interpreting the compiled module) | 0.14 | ≈9 ms | 2.2x |
| c (compiled C, −O1) | 0.10 | ≈6.5 ms | 3x |

Compiling the pixel loop is worth about 2–3x on this machine, not an order of magnitude: the loop
is memory-bound (a float read, a palette read, a four-byte write per cell) and the tree walker's
per-cell overhead is modest on it. What was catastrophic in the dogfood was not the walker's
speed but whole functions dropping to it — the sonnet leg's `.clamped()` finding. That mechanism
does not reproduce today: `deskNodes` reaches `box`, which calls `.clamped()`, and lowers (exit 0
from `wb bench ir`).

### The real pages, in headless WebKit (the only V8 numbers here)

`scripts/page-cadence/drive.mjs` and `scripts/view-timing/click-drive.mjs` over bundled pages
(release `wb_wasm.wasm`), load 7–10, 6–8 s waits and 4–6 clicks:

| page | op | count | worker time per call | latency to the caller | worker share |
|---|---|---|---|---|---|
| reaction | `liveframe` (draw views as the run moves) | 42.5/s … 33.1/s | median 6–7 ms, p95 10 | 6–7 ms | 24–29% |
| reaction | `logtail` | same rate | median 7 ms | – | 23–24% |
| data desk (`.demand` clock: nothing posts until a click) | `liveevent` after a click on a table cell | 19 in 5.4 s | median 12 ms, max 57 | median 18 ms | 6% |

The frame split, as far as these tools go: a reaction frame at 33/s leaves ≈30 ms between frames,
the worker holds ≈14 ms of it (`liveframe` + `logtail`), so the browser's main thread — DOM
patching, layout, drawing — holds the rest, but **no tool here splits the main thread's part, and
none splits the worker's 7 ms into the view function versus the step, control binding, landing
and diff** (`crates/wb-core/src/live_render.rs` does all of those inside one call). What can be
said: the current reaction view's own work is the small end of the worker's 7 ms — its node
building measures ≈7 ms on the tree walker (`cultureWorkCall`), and the per-pixel coloring is not
in the view at all now; it is in `step`, which the page runs compiled, matching the ≈6 ms step of
the trigger finding. The data desk's 12 ms worker call is the view-dominated case: a click redraws
the dashboard, whose pipeline alone measures ≈29 ms interpreted on this machine (the page's number
is lower because its state was read once at boot and V8 runs the wasm-compiled walker; the exact
split is not measurable with today's tools).

### What refuses to compile

A view **as written** cannot run on a compiled engine today, for one reason: its gesture wiring
names the `ui` block's Controls, and lowering refuses a name that is not a local or constant.
Verbatim, from `wb bench ir` on the measurement copies (the examples' own code, verbatim):

- data desk `dashboard` (the `open` Control of `pick(open)`, at byte 24151):
  `` `wb bench ir` cannot lower `dashboard`: unsupported: a name that is not a local or constant @0:24151..24155. ``
- reaction `cultureCtl` (the `paints` Control of `send(paints, …)` / `drag(paints, …)`):
  the same message at `@0:10996..11002`.

Strip the gesture attributes and the same bodies lower and run on every engine with byte-identical
answers (`cultureWorkCall`, `deskNodes` — the tables above). And there is no compiled view path in
the CLI even to try: `wb bench run <file> ui:<entry> … --engine c` prints exactly what `--engine
tree` prints — the `ui:` form ignores the flag and always runs the tree walker
(`crates/wb-commands/src/bench.rs`, `run_ui`), checked here by output equality.

Before any of it was timed, `scripts/view-timing/equivalence.mjs` ran every function on every
engine and compared sha-256 of the answers: all eleven checks agree, and the two `ui:` views agree
with and without `--engine c`.

## What this does and does not show

**Does:**

- On these two views the node building is the small part. The `ui:` rows (data desk ≈36 ms,
  reaction ≈76 ms) are **not** the cost of a view call: each includes computing the state the view
  reads (reaction `init` colors the whole dish, ≈60 ms; the data desk row includes its ≈29 ms of
  `compute`). A reaction frame in the page is a 6–7 ms worker call in all.
- The lowerable parts of both views compile and run 2–3x faster per unit of work (pixel loop:
  0.30 → 0.10 µs/cell; the data desk's pipeline slope disappears under the harness's per-call
  overhead, so its compiled speedup is unmeasured here, bounded above by the pipeline's whole
  ≈29 ms interpreted run; the C engine's medians spread ±10 ms with one-off seconds on outliers).
- The per-pixel disaster of the trigger finding has already been fixed in the example by moving
  the coloring into `step` (compiled on the page), and the `.clamped()` whole-function fallback
  that made the sonnet leg's page take seconds no longer reproduces.
- A real view as written cannot be compiled today: Controls in gesture wiring refuse lowering,
  and the `ui:` CLI path ignores `--engine` entirely.

**Does not:**

- Say what the browser gains. `--engine wasm` in the native `wb` is **wasmi, a wasm interpreter**
  (`crates/wb-cli/src/main.rs` builds `bench_wasmi::compiler()`), so its rows are evidence of
  module-build cost and wasmi's speed, not of V8's. The only V8 numbers are the headless-WebKit
  page rows, and they measure the whole worker call, view included but not isolated.
- Measure the page's resident-session compiled speed. Every compiled row here is a one-shot
  process that pays spawn, (re)build and `let` re-initialization the page never pays.
- Split a frame's main thread (DOM patch, layout, drawing), or split the worker's per-call time
  into the view function versus step, binding, landing and diff. Both splits need instrumentation
  that does not exist; saying so is part of the result.
- Generalize the data desk's ≈29 ms pipeline: it is 425 CSV rows. It scales at ≈0.06–0.07 ms/row
  interpreted; a bigger desk scales the interpreted part linearly, and what a compiled part would
  do to it is unmeasured.

## The recommendation

**The data does not yet justify building view compilation for these two shapes, and if the kit
compiles views anyway, the first work item is not the compiler — it is the Control reference.**

- The reaction view has nothing left to gain: its per-pixel work already runs compiled in `step`,
  its own node building is ≈7 ms, and compiling the pixel loop again would buy ≈2–3x of a number
  that is no longer in the view. The current design (keep per-pixel work in `step`, as
  `guide/topics/limits.md` says) is validated by this measurement.
- The data desk's view is pipeline-dominated (≈29 of its ≈36 ms run), the pipeline lowers today —
  but the view around it does not: every real view wires gestures to Controls, and that is the one
  construct lowering refuses. Compiling views without solving Control references compiles almost
  no real view; with them solved, the measured upside is the pipeline's share, 2–3x of ≈29 ms
  per click at this data size, less on the page's faster interpreter than the native tree walker.

Options passed over, and when I would take them instead:

1. **Do nothing (the status quo + limits.md guidance).** What the data supports today. Pick this
   unless a view appears whose hot part cannot live in `step`.
2. **Compile views by making `run_ui`/`live_render` prefer a compiled engine when the body
   lowers, falling back with a note like `--engine wasm` already does.** Cheap to try once
   Control references lower or the host binds gestures after compilation; the measurement says the
   payoff is ≈2–3x of the compute share per view call. Do this when a per-pixel view that cannot
   live in `step` shows up, or when desks grow past a few thousand rows.
3. **Compile the whole view including gesture wiring.** The largest change and the smallest
   measured upside here: node building is the cheap part on both views (≈7 ms reaction; part of
   the data desk's ≈36). Not supported by this data.
4. **A middle path worth taking regardless:** make `wb bench run`'s `ui:` form honor `--engine`
   (today it silently ignores it), so any compiled-view work is testable with the same verb as
   everything else.

A measurement gap to close before a build decision: the page's in-worker view cost isolated from
step, binding and diff (timer hooks in `live_render.rs` would do it), and a resident-session
timing mode for the compiled engines. Without those, "what compiling views buys in the page"
rests on extrapolation, which is exactly what this leaf was asked not to do.
> **Ruled (Ben, 2026-12-12), job `wTLXC1`:** do not compile views. Compile the actual computation and keep the view a light layer on top: per-pixel and other heavy work stays in `step`, which `guide/topics/limits.md` already says. The measured gain from compiling a per-pixel loop is 2 to 3 times, not an order of magnitude, and a view as written cannot lower (its gesture wiring names ui Controls).
