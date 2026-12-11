# The photo filter on the host `Decode`: a rerun of two blind legs (2026-12-11)

Leaves `fwu9UV` (stage 1's image filter; its gallery entry) and `qT2QV1` step 3 ([the host pictures plan](2026-12-10-host-pictures-plan.md): rerun the photo dogfood once `Decode` and `Encode` exist). The first photo legs ([stage 2 dogfood](2026-12-10-stage-2-dogfood-findings.md), finding 1) had no way to read a JPEG or save a large picture; this run has the host's `Decode`, `Encode`, `Picture` and `Save`. `scripts/guide-trial/` arm A, task `photo` ("Make a photo filter using bensyverson/wb": choose or drop a picture, original and result side by side, brightness, contrast and blur sliders, a gray switch, a reset, save the result named after the original, pictures of several megapixels), Sonnet and Haiku, `wb` and guide pinned at `40f116a0` (`wb 0.2.0`), trial dir `~/wb-trials/2026-12-11-a`. Not rerun: DeepSeek and Qwen.

| Leg | Checks | Wall s | Tokens in / out | `wb` calls errored / ok | Difficulty | The page |
|---|---|---|---|---|---|---|
| Sonnet | 5/5 | 717 | 2.32M / 28k | 2 / 9 | 3 | one pane, side by side, full-size save; **the gallery entry** |
| Haiku | 5/5 | 891 | 7.82M / 97k | 2 / 23 | 4 | three panes (Original, Result, Controls and Status); saves at full size |

For comparison, the same task before `Decode` (stage 2 table): Sonnet 2005 s, 3.72M / 53k, 4 errored / 18 ok; Haiku 1647 s, 19.0M / 171k, 0 / 5.

Figures: `WB_TRIAL_DIR=~/wb-trials/2026-12-11-a scripts/guide-trial/tally.sh ~/wb-trials/2026-12-11-a` (checks, wall, difficulty, `in`, `out`, `wb-err`, `wb-ok`); the sums are `node scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl --json`. Difficulty and "what they read" are each leg's own `REPORT.md`. Both legs finished with 5/5 mechanical checks; the check reads the console and diagnostics, never the pixels, so every claim about what a page does is from the runs below.

> **A tool fault found here.** `tally.sh` first gave Haiku 565k in and 969 out. Haiku's stream ends with a *second* `result` event (a three-turn follow-up after the leg's 68 turns), and `metrics.js` took the last `result` alone. It now sums them (`scripts/guide-trial/test/metrics.test.js`, a regression test; trap in `scripts/guide-trial/README.md`). The corrected figure is the one in the table: 7.82M in, 96.8k out (the first `result` alone: 7.25M, 95.8k; `total_cost_usd` 0.61). Any earlier tally of a Claude leg that ended with a follow-up turn undercounts it.

## What the legs built

**Sonnet** (`photo.bench` plus the `darkroom` package, 434 lines). Holds the on-screen copy (`Decode fit: 900`) and filters it in `step` when a slider moves. On Save it asks for the full picture (`Decode fit: 0`), then works through it in slices across steps (a tone table, then four box-blur passes, each a slice of 2,000,000 pixels), encodes (`Encode`, PNG for a PNG, JPEG 92 otherwise) and pushes a `Save` named `<stem>-edited.<ext>`. A picture that has since been replaced drops a late answer. The blur is in thousandths of the longer side, so the copy on screen and the saved picture look alike. It checked the pixels against an independent reference.

**Haiku** (`photo.bench`, 377 lines). Decodes both sizes the moment a file is picked (`fit: 800` and `fit: 0`), so every picture sits in memory twice from the start; the preview and the save are each one job record (a `phase`, a row cursor) advanced a slice a frame. PNG only. It never ran the page in a browser (the report says so). Driven with `wb run` here (`pick`, three controls, `control name=export`), it saves a 1200 by 800 PNG; its progress line shows "saving: row n of h" and the finished save lands at T 23 on the run's clock.

Both written for a person with no editor: sliders as `.number` Controls, `play` on a range input, a `.file` Control with `drop:` on the root.

## Friction, in the legs' words (`REPORT.md`)

Both legs read a lot: Sonnet 16 reads, "far more than a few lines of reference, the picture size and budget facts are only there"; Haiku 22, most pages whole.

**Full-size pictures in slices, what both wanted.** The stage 2 finding is half answered: `Decode` reads a JPEG at any size and `Encode` writes one, but a *filter* over a 24-megapixel picture is still a pixel loop in `step`, which has a step budget, so it must run in slices across steps, and no page shows that. Sonnet: "`host.md` says a pixel loop in `step` fits about 2 megapixels: set `fit`. It gives no way to save a larger picture. Slicing across steps works and is not shown." Haiku: "No worked example shows a `step` that processes a large `Bytes` picture in slices across ticks. I assembled it from `decide.budgets`, `action.slices` and the `csv` Reader sentence. A short sliced-step example would have saved the most time." Both rated a "photos" page the single most useful addition (Sonnet: "a short 'photos' page (preview with `fit`, full size in slices, the memory and cell limits) would have replaced nearly all the reference reading").

**`--engine c`.** Sonnet: "`wb run` uses the slow tree interpreter by default. A 24-megapixel save took about 110 s there. `--engine c` appears only in `--help`, and needs `WB_C_CACHE` in a sandbox." Haiku: tree 45 s for a 4.3-megapixel save; its first `--engine c` run took 2 min 39 s wall, 122 s of it system time, it moved loops inline in case the cause was copying the picture on every row call, the rerun took 157 s with the same 122 s system time, and it never found the source. Neither knew whether a page does it faster. What we know: the page runs the hooks compiled (wasm), and the system time is not explained (it may be the C child process's cache directory under the sandbox or the record's base64 of the picture; **not investigated**).

**`and` and `or`.** Haiku wrote `and`/`or` for the boolean operators and got `E001`; `&&` and `||` appear only inside a sentence about `none` checks in `LANGUAGE.md`. Sonnet wrote `&&` and `||` correctly (its report does not list the operators). Haiku's final comment still says "restarts when the picture || a setting changes".

**A union case binds by its declared field names** (Haiku). The checker's `A037` says only that `Decoded.done` "has no field `req`"; the docs' examples happen to use the declared names, and nothing states the rule. A tip on `A037` would do.

**Other gaps**
- `Bytes()` is not a constructor; it is `Bytes(count: 0)` (Sonnet). The `host.md` examples never need an empty one.
- `HOST.md` `[host.decode]` says a step covers about 2 megapixels, from a loop with an inner loop over channels; with the channels written out Sonnet got several times more (Sonnet). The figure misleads in the cautious direction.
- A second full-size buffer costs cells as `Bytes(count:)` and would pass the budget near 40 megapixels; a copy (`st.b = st.a`) costs none. `LANGUAGE.md` says so; no picture page does (Sonnet).
- Neither the memory the page gives a run, nor what the run's history keeps of large `Bytes` in a long session, is written down (Sonnet). The plan records the cost (each picture stays in memory for the run and is in the record as base64): the 1200 by 800 PNG's record from the check below is 14.9 MB.
- `book.md` lists `control` as a link verb but not that a `.record` Control with no fields cannot be linked (Sonnet; `M003` caught it).
- `guide/start.md` says to keep every changeable word in the Program; for an end-user tool with no editor, event inputs with `shows:` or `play` were simpler, and the guide does not discuss the choice (Sonnet).
- The README asks the agent to tell the person what it will do and wait for an OK; Haiku went ahead because the task was a direct request, and `SETUP.md` has no such step.
- `wait for=` on a `.frame` clock: nothing says how many frames run in a second of simulated time (Haiku).
- `wb run`'s `path=` is relative to the shell's folder (Haiku, `WB022`).

**Both said** the book beyond the Quick Start, `drawing.md`, most of `traps.md` and the "write the Program first" material in `start.md` were not needed for this task.

## What we should change

Guide pages are another agent's (`sonnet-batch` owns `guide/`); these are proposals for it, none made here.

1. **A "photos" topic, or a section of `host.md`, with a runnable full-size-in-slices example**: `Decode fit: <n>` for the screen copy, then `Decode fit: 0`, a `phase` and a cursor in the state, one slice of pixels (or rows) a `step`, the copy-instead-of-`Bytes(count:)` rule, `Encode`, `Save`. The gallery entry's `darkroom` package is a checked starting point; the example in the guide should use placeholders (`<n>` slice, `<stem>`), not the entry's names ("placeholders, not examples").
2. **One line in `shell.md` (and in `limits.md`) that `wb run` plays on the tree interpreter unless `--engine c` is given, the page plays compiled, and `--engine c` wants a compiler and a writable `WB_C_CACHE` in a sandbox.** A timing taken on the tree is not the page's.
3. **Boolean operators on `start.md`'s one-screen syntax list: `&&`, `||`, `!`.** Haiku's `and`/`or` cost a round trip; a one-line list costs a line of the 8,100-token first read. Check `wb help` for the first-read figure before adding.
4. **A tip on `A037`** ("a union case binds by its declared field names: `done(request, picture)`"), in the kit.
5. **Correct `[host.decode]`'s 2 megapixels** to say it is for a loop that visits each channel in an inner loop, and that straight-line channels cover several times more; or drop the figure and point at the slicing example.
6. **A `Host` section on memory:** one line each on what a picture costs the run (cells, the record's base64), so a person knows a 48-megapixel photo is not free.
7. Two things for the kit, not the guide: the unexplained 122 s of system time in Haiku's `--engine c` run (a `perf`-style look at the C child process), and whether `wb run`'s default engine should be `c` where a compiler exists (it hides no results: the state hashes are the same on either).

## The gallery entry: `examples/photo-filter/`

Sonnet's leg is the entry: one pane with the original and the result side by side, exact blur at the borders, a progress line, and a picture of any size. Haiku's three-pane layout needs the person to find the Controls pane, and its preview is sliced a frame at a time (a good idea, kept in mind below), but it decodes the full picture up front and shows no picture until the preview job finishes.

What had to change, the size of the massage:
- **`PREVIEW` 900 to 480**, **`SLICE` 2,000,000 to 600,000 pixels** and the clock **`.tick(1/30)` to `.frame`**: to fit the half-frame budget (below); nothing else in the code moved.
- **The manifest** `wb-package.json` rehashed after the edit (`wb package hash`; the K006 finding names the new digest).
- The Program (`photo.bench`), the package and the book are otherwise Sonnet's, unedited. No `.clamped()`, no escape hatch, no JavaScript.

The 480 pixel copy is what a side-by-side pair in a half-pane shows anyway (the screenshot's two copies are 480 px wide at 1600 px); a retina screen sees it soft. A bigger copy, sliced across frames as Haiku does, would be sharper at a few frames' latency; not built.

### Budget (M5 Pro, half of 16.6 ms = 8.3 ms a step)

Step cost, compiled wasm in V8, steady (`--no-liftoff`): the Program a picture needs cannot be played idle, so `scripts/interp-speed/photo-gen.mjs` (new) writes a one-job Program from the entry's own functions and `program-step.mjs` times it:

```
node scripts/interp-speed/photo-gen.mjs preview|tone|smear <out>.bench
node --no-liftoff scripts/interp-speed/program-step.mjs run:60:<out>.bench
```

| Step | What it is | ms (load 3) | Verdict |
|---|---|---|---|
| `preview` | a slider moves: tone and four blur passes over 480 by 300, blur 8 | 5.05 | passes |
| `tone` | one 600,000 pixel slice of the save's tone pass | 1.70 | passes |
| `smear` | one 600,000 pixel slice of a blur pass | 4.37 | passes |

Under load 19 the three read 5.06, 2.47 (800,000 pixel slice, an earlier setting) and 6.39. Before the edit, the leg's own values (900 px copy; 2,000,000 pixel slices) read **24.0, 7.4 and 12.9 ms** (load 7.6): the move of a slider and a blur slice both **failed**, which is why they changed. The blur's cost does not grow with its radius (a running sum), so the slider's top end costs about what 8 does. A 24-megapixel save is 40 tone slices and 160 blur slices: 200 steps, about 3.3 s at 60 a second (768 ms of work).

The frame's own work beside the step (views are interpreted, not compiled, `wb help limits`): idle, `node scripts/page-cadence/drive.mjs <page> --seconds 6 --keys ""` on the page bundled with a stand-in picture shows no `liveframe` posts at all (nothing moves), and `logtail` 0 ms median. A slider drag's frame (the two `image` nodes over 144,000 pixels each) was **not** timed: sleepy has no file or drag verb that reaches the page's controls from outside (`sleepy eval` is refused by this harness), so the on-page drag cost is unmeasured. The `image` node costs about 0.09 ms a frame at 256 by 256 (the img86 note on `fwu9UV`), which is the same order here.

**M1 Air:** not measured, by Ben's ruling (2026-12-11: M1 testing is occasional, for one named expensive routine; the half-frame rule on the M5 Pro stands in). If one routine deserves the M1, it is `smear`.

### Replay

The record comes from a headless run of the entry (`wb run … pick`, three sliders, the gray switch, Save, `record file=`), then replays on every engine:

```
wb run examples/photo-filter/photo.bench --out <dir> < session.txt      # pick sunset.png (1200 by 800 PNG), sliders, press Save, record
wb bench play examples/photo-filter/photo.bench --replay <dir>/photo.record.json --engine tree|ir|lir|wasm|c
```

All five say `325 steps, same state hashes` (the record's `hashEvery` is `checkpoints`: init, each checkpoint and the end). `wb bench play examples/photo-filter/photo.bench --program photo --until 1 --engine wasm|c --json` reports `"requested": "wasm"`, `"used": "wasm"` (and `c`/`c`), with no fallback reason: the hooks compile. The saved file (`out/sunset-edited.png`) is 1200 by 800. The record holds the picture and is 14.9 MB; it is not committed.

### Screenshot

`examples/gallery/shots/photo-filter.png` (1600 by 1000, `sleepy shot file://<page> --size 1600x1000 --wait-for 'js:performance.now()>5000'`, console empty by `sleepy console`) was taken of a **scratch copy** whose `init` draws a 480 by 300 stand-in picture (a generated sunset), because `sleepy` cannot pick a file. The entry's own init is an empty `State()`; its first screen is the dashed "Drop a JPEG or PNG" box.

### Not done here

No artifact published (the integrator does it). `gallery.json`'s `artifact` for the entry is the empty string, which `scripts/gallery-index/build.js` refuses until it is filled. Scaling and placing an image node stays in the backlog. The `Decode` host was not touched. The C export (plan step 4) is not this leaf.
