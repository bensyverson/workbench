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

Nothing was timed on the M1 Air; the records were not replayed across engines; no gallery entry; the limits
text is unchanged. Time the legs' pages, rebuilt, now that the faults are fixed.
