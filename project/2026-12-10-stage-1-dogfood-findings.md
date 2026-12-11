# Stage 1 dogfood: reaction-diffusion at 256x256 (2026-12-10)

Leaf `fwu9UV`. Of the three stage 1 tasks, the image filter and CHIP-8 were built for real by the
[stage 2 dogfood](2026-12-10-stage-2-dogfood-findings.md) (CHIP-8 at full speed on Ben's M1 Air), so only
reaction-diffusion ran: `scripts/guide-trial/` arm A, task `reaction`, `wb` and guide pinned at 96254f6a,
trial dir `~/wb-trials/2026-12-10-reaction`.

| Leg | Checks | Wall s | Tokens in / out | `wb` calls errored / ok | The page in a browser |
|---|---|---|---|---|---|
| Sonnet | 5/5 | 2609 | 16.0M / 97k | 4 / 42 | draws; painting by a Grip |
| Haiku | 5/5 | 2621 | 14.6M / 120k | 3 / 43 | **blank square** |
| Qwen | 5/5 | 2163 | 20.8M / 89k | 6 / 104 | **blank square** |

Figures: `WB_TRIAL_DIR=<trial dir> scripts/guide-trial/tally.sh <trial dir>`; shots are each leg's `shot.png`.
All three rated the task 4 of 5. `check.sh` passed two pages that show nothing: it reads the console and
`wb run`'s diagnostics, not the pixels.

> **2026-12-11:** the last column is the pages as shipped. Rebuilt from `36663959` (all three kit faults
> fixed), all three draw in headless WebKit with a clean console; see "Rebuilt, replayed and timed".

## Kit faults

1. **An image in a framed view's svg draws nothing in a browser**, while `wb run` draws it (`CfGv7s`).
2. **A record drag delivers nothing**, headless and from pointer events, the guide's pendulum included
   (`nXI40k`; all three legs).
3. **`.clamped()` has no compiled form**, so one use runs the code interpreted with no message from `check`,
   `run` or `bench play` (`gCkOXd`; Sonnet and Qwen).

> **Same day: all three are fixed** (`fc159b56` faults 1 and 2, `9c207ee1` fault 3). Haiku's page, rebuilt
> on `fc159b56`, draws its picture in headless WebKit. The legs were not rerun.

## Guide and docs

- No page says what a step costs, so "can it step 65,536 cells a frame" is found by measuring. Qwen's
  figure: one pass is about a million counted steps and 45 ms on wasm. Sonnet's page: a median 28 ms a frame
  at 10 iterations in Node on a busy machine. Not re-measured here.
- The pixel recipe and `gpu.md` lead to `surface`, which cannot show state; `image` is only in the reference
  (Sonnet, Haiku).
- Nothing says what a `.tick` run does when a step outlasts its period (Haiku, Qwen).
- `expect text=` fails on a single Program, though `shell.md` and `testing.md` show it (Haiku, Qwen).
- `List<T>(<n>, <f>)` in `[decide.core-signatures]` does not parse (Qwen).
- The guide's trial tree links outside itself (`scripts/interp-speed/` and others): `assemble.sh` warns of 12.

## Not done

> **2026-12-11:** the replay, the gallery entry and the limits text are done (below). Nothing was timed on
> the M1 Air, and per Ben (2026-12-11) that is not outstanding work: M1 testing is occasional, for one named
> expensive routine, and budgets are judged on the M5 Pro, more than half the frame failing.

## Rebuilt, replayed and timed (2026-12-11)

Pages: `~/wb-trials/2026-12-10-reaction/rebuilt-36663959/` (`sonnet.html`, `haiku.html`, `qwen.html`, the
gallery rewrite `gallery.html`, and `replay/` with the logs and records). `wb` and core from `36663959`
(`scripts/release-wb/build.sh`, then `wb bundle <program>.bench --out <page>.html`). Shots by `sleepy shot`
after a few seconds of run: Sonnet's dish with five growing squares, Haiku's four spots (stretched: its
frame has no `in <unit>`), Qwen's scattered seeds.

**Replay.** All three records give the same state hashes on every engine, and `wb bench play … --json` says
each engine asked for is the one used (no fallback).

```
wb bench play <program>.bench <leg>.log.json --until <T> --engine tree --record <leg>.record.json
wb bench play <program>.bench --replay <leg>.record.json --engine ir|lir|wasm|c
```

| Leg | Program file | T | Steps | tree, ir, lir, wasm, c |
|---|---|---|---|---|
| Sonnet | `src/reaction.bench` | 1 | 61 | same hashes |
| Haiku | `work/gray-scott.bench` | 1 | 61 | same hashes |
| Qwen | `program.bench` | 5 | 101 | same hashes |

Only Qwen left a log; Sonnet's and Haiku's were written for this pass (paints, pause, clear, restart or
preset events).

**Step cost**, hooks alone, wasm in V8: `node --no-liftoff scripts/interp-speed/program-step.mjs
<program>:<rate>:<file>[:<package dir>]`. **Frame cost**, the run worker's `liveframe` (step and views) in
headless WebKit: `node scripts/page-cadence/drive.mjs <page> --seconds 8 --keys ""`, median / p95 ms.
**Rate**: `node scripts/page-cadence/rate.mjs <page> '/Iteration ([0-9]+)/'`. M5 Pro, 18 cores, other agents
building throughout: 1-minute load 6 to 42, so each cell gives the range seen.

| Page | Clock, half-period budget | Step ms | Frame ms, median / p95 | Verdict |
|---|---|---|---|---|
| Sonnet | `.frame`, 8.3 ms | 6.1 to 7.1 | 28 to 42 / 33 to 49 | **fails**: 145 iterations/s at load 14, of 600 asked |
| Haiku | 1/60 s, 8.3 ms | 3.0 to 3.4 | 5 to 7 / 7 to 12 | passes |
| Qwen | 1/20 s, 25 ms | 8.3 to 12.1 | 0 / 7 to 10 (most frames take no step) | passes |
| Gallery rewrite | `.frame`, 8.3 ms | 6.0 to 9.1 | 6 to 7 / 7 to 10 | passes, with little to spare; 462 iterations/s of 480 at load 8, 246 at load 32 |

- **A view is not compiled** (`bench-ir` lowers no `ui` entries), and no page of the guide said so. Sonnet's
  view colored 65,536 pixels, so a 6 ms step became a 28 ms frame. With that loop in `step` the same dish
  runs at 6 to 7 ms. Haiku and Qwen colored in `step`.
- Qwen's frames waited a median 326 to 507 ms for their answer while their own work was 0 to 7 ms, with
  `livemeasured` calls about 15 a second. Cause not looked at.

  > **2026-12-11 (leaf uFSS9p): the wait was the measuring tool's, not the page's.** The figure came from
  > `scripts/page-cadence/drive.mjs`, whose instrument paired each answer with a post by message id alone — but the
  > page runs two workers (the editor core's and the run worker's) with independent id counters, so a `liveframe`
  > post could match a later `logtail` answer from the other worker (348 such id collisions in an 8 s window).
  > Paired per worker, the same page's frames answer a median 6 to 7 ms (p95 8 to 9, max 21 to 26 over five runs,
  > ~40 posts/s, load average about 5) while their own work is 0 to 7 ms — as published above. The artifact shows
  > on the 36663959 rebuild and on a page bundled from today's tree alike; the frames never waited. Fixed in
  > `scripts/page-cadence` (posts and answers tagged with their worker; `cadence-stats.js`, with a test): answer
  > latency figures from `drive.mjs` before 2026-12-11 may be inflated. The FM synth's published latency row is
  > unchanged by the fix (pull p95/max 10/13 against the table's 8/14, one run, load 6.8).
- **The one routine worth an M1 Air check**, if any: the gallery page's step (`react` and `picture` in
  `examples/reaction-diffusion/packages/reaction/reaction.bench`), `rebuilt-36663959/gallery.html`.

## Gallery entry

`examples/reaction-diffusion/`, Sonnet's leg rewritten (published private; the index is not republished).
What had to change, which is the size of the massage:

- The drag ring and its two params are gone: a record drag paints the dish (checked with pointer events in
  headless WebKit: drag and click both add V).
- The 512 px `style` hack is gone: a framed view with a unit frame. The kit's 2:1 view box
  (`web/host.css`) gives the square dish only half the pane's width.
- Pixels are made in `step`, the palette once at build; `.clamped()` comments removed; 10 iterations a frame
  became 8, for the budget.

The image filter of stage 1's three tasks still has no gallery entry (its legs are in
[stage 2](2026-12-10-stage-2-dogfood-findings.md)).

## Limits text

Neither a limits block in `guide/start.md` nor `wb help limits` existed: [the limits
note](2026-12-08-workbench-limits.md) proposed wording that was never chosen. Now `guide/topics/limits.md`
(`wb help limits`) says what is out, what is in that a model might refuse, and what fits in a frame, and
`start.md` has two sentences that point at it. The first read is 8,036 tokens by the guide test's estimate
(gate 8,100).
