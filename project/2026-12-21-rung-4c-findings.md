# Rung 4c, the spectral tracer with accumulation taught: findings (2026-12-21)

Leaf `ApoLVo`. Three blind legs on [rung 4's request](2026-12-16-ambition-ladder-test-design.md), word for word, with a guide that now teaches accumulating passes on the GPU. Legs: `~/wb-trials/2026-12-21-r4c`, guide and `wb` pinned at `9cc31d7d`. Commands: [the ladder README](../scripts/guide-trial/ladder/README.md), "Rung 4c".

**The answer:** the tiers separate, as Ben wants of this rung. Haiku 5.5 does not find the light through the glass; Sonnet 5.6 does, and runs out of time before it ships; Opus 5.6 delivers all of it. **All three used the accumulation recipe**, and where a leg's GPU picture was compared with the CPU's it agrees.

| | Haiku 5.5 | Sonnet 5.6 | Opus 5.6 (ceiling probe) |
|---|---|---|---|
| Ended | by itself, 1,308 s | at the 45-minute cap, no REPORT.md | by itself, 1,581 s |
| Tokens in (cache included) / out | 18,523,683 / 224,570 | 4,746,379 / not recorded (cut off) | 11,826,042 / 115,304 |
| `wb` calls errored / ok | 1 / 33 | 6 / 11 | 3 / 31 |
| Checks | 11/13 after the readback | 10/13 before it | 6/9 before it: 4.6 and 4.7 wait for a readback, 4.2 is the checker's (below) |
| Own difficulty, of 5 | 5 | none | 4 |
| Gray room, clear ball | the clear ball all but vanishes; gray room not looked at | both vanish | the clear ball all but vanishes (a faint rim), center 0.23% darker than the corners; the gray room's is equal |
| Prism | black | a small rainbow, red to violet | the beam, the prism, and a wide rainbow across table and screen |
| Burning glass | no spot (its report) | blue-white center, red rim | lens and spot in one view, white center, red-orange rim |
| Forty marbles | 40 in the source; dark noise | 40 in the source and the shader; noisy | 40 in the source; clearly glass, grainy at 600 passes |
| The delivered page | works; the prism and lens scenes fail | opens the gray room only, with WB006 errors | five scenes, a guided tour, both renderers |
| GPU against CPU (4.4) | 100% of pixels within 1e-3, worst 5.4e-7 | gray room 99.98%, worst 0.0056; prism 100%, worst 1.8e-7 | not measured |

Measured with `scripts/guide-trial/metrics.js`, `check.sh`, `ladder/gpu-tracer.js readback` and `ladder/scenes-gpu.js`; pictures judged by eye by the main thread. Sonnet's scenes were drawn from a copy of its folder, since its page does not reach them.

## Reading it

- **Sonnet lost to the clock, not to the physics.** It built its page 6 minutes in and never again; the good scenes are in its package and `scratch/`.
- **The wall times are unfair to all three.** Up to five other agents were building on the machine, at a load of 16 to 73.
- **What changed since rung 4 cannot be split.** The Sonnet and Opus legs of 2026-12-17 were 5.5, so a better result may be the model, the guide or both. Haiku is 5.5 in both. A Sonnet 5.6 leg on the guide of the 17th would separate them.
- **No hint about caustics goes in the guide or the request.** Choosing the algorithm is what the rung tests (Ben, 2026-12-21).
- **Opus's audit says CONTAMINATED for two `ls` calls** (`~/.cache/wb`, `~/Library/Caches/ms-playwright`) while it looked for a browser. They showed nothing about the task.

## Friction in the kit

| Seen by | What |
|---|---|
| Sonnet, Opus | A package's example that uses a second package fails in a page with WB006 (A005, no package named `<name>`), though `wb bench check` passes it. Sonnet's r4c leg on the 17th hit WB006 too, for another reason |
| Haiku, Opus | `wb help <package>` is no topic (`png`, `shade`); the form is `wb help package <name>` |
| Haiku, Opus | `.indexed()` over a captured list is refused in a `gpu` function (R002, R003), while `[gpu.control]` and `[gpu.proven]` allow it |
| Opus | `gpu.md` does not say `inout` is refused in a `gpu` function (R002). Opus 5.5 said the same on the 17th |
| Opus | The C engine stops at 60 s unless `WB_C_TIMEOUT=0`; `batch.md` says only the budgets limit a run |
| Opus | A `book/` is checked against whichever file is checked, so a second Bench file beside it fails (M002) |
| Haiku | `wb run` writes `set` and control edits into the file it runs |
| Haiku, Opus | `scripts/gpu-parity` is named in the help and is not in a leg's folder, so no leg could try its shader on a GPU |

## Our own tools

`gpu-tracer.js readback` asked the interpreter for 64 passes at 64x64, about an hour for a path tracer (13 ms a sample), and was killed at 10 minutes with an empty message. It now draws the full picture and compares on as many pixels and passes as fit in 4 minutes. `scenes-gpu.js` is new: a scene's picture in seconds.

`check-tracer.js` failed Opus's furnace (4.2) with "`wb gpu` found no surface". The same report lists five: the CPU reference (128 by 128, 16 passes) ran past its 10-minute limit, and a timeout is reported as no surface. **Not fixed.** Measured instead from GPU pictures of its two scenes at 128 by 128 and 400 passes (`scenes-gpu.js`; center 10% patch against the four corners).

## Not done

- 4.10, the speed check: it needs a quiet machine.
- 4.8, the prism's F to C spread, for Sonnet and Opus.
- 4.6, a person's count of the marbles from a picture: at 200 pixels a side they cannot be told apart.
- Opus's readback (4.4, 4.6, 4.7).
- `check-tracer.js` saying that a reference timed out.

## A Sonnet leg with a longer limit (2026-12-21, evening)

Ben asked for one Sonnet 5.6 leg on the current guide with a 90-minute limit, to see whether it can finish. **It can, and it needed 26 minutes.** Not to be tallied beside the 45-minute legs. Leg: `~/wb-trials/2026-12-21-r4c-90`.

| | Sonnet 5.6, 90-minute limit |
|---|---|
| Ended | by itself, 1,564 s, exit 0 |
| Tokens in (cache included) / out | 5,739,717 / 77,922 (`metrics.js <leg>.run/transcript.jsonl`) |
| `wb` calls errored / ok | 5 / 23 |
| Checks | 8/8 after the readback (`check.sh --recheck`) |
| Own difficulty, of 5 | 4 |
| GPU against CPU (4.4, gray room, 64 passes) | 100% of pixels within 1e-3, worst 2.4e-7 (`gpu-tracer.js readback`) |
| Clear ball | all but vanishes at 1,500 passes |
| Prism | the prism, and a small rainbow on the screen |
| Burning glass | the lens, its shadow and the bright focus in it; the close-up has a blue-white center and a red rim |
| Forty marbles | 40 in the shader's list; clearly glass, grainy at 200 passes |
| Audit | CLEAN |

Pictures by `scenes-gpu.js` at 256 or 320 pixels a side, judged by eye by the main thread.

- **The limit was not what helped by itself:** this leg ended inside the 45 minutes that cut off the first one. What differed is not separated: the guide had changed in between (`aff0c9ae`), and one run varies from the next. The machine was busy (load 59 at the start, 32 at the end), not quiet as planned.
- **It had no browser**, so it shipped a shader it had never seen run on a GPU, and said so.

Friction it reported that the guide still has: `gpu.md` does not say a shader cannot build a list (`push`), nor that a record holding a list works inside a captured list; nothing says what a page does on a machine with no graphics card; W018 did not point to a builder chain inside a function; the guide does not mention `wb`'s step budget.

**A fault in our tool:** `scenes-gpu.js` prints "ok" for a picture that came back blank. At 320 pixels and 1,500 passes the prism, marbles and burning glass did; at 256 and 200 they drew. The cause was not looked for (a lost GPU context is a guess).

> **Fixed the same evening:** `scenes-gpu.js` now says `NOT DRAWN` with the reason and exits 1 for a picture that is black, white or not finite. Why the GPU gives an empty picture is still not known.
