# The page's own panel work grows with the run's age; load on the machine tips it over

*2026-12-01, session 32, leaf `WKYOcb`. Why the published slice listed many "the run fell behind wall time" (N001) notes. Measured only; no product code changed.*

**Short answer.** The page redraws its **trace charts** every 100 ms from every point since the run began, closed panes included, so that work grows without bound. On a quiet machine, runs of up to 10 minutes had almost no long frames. The long frames in these runs came late in long runs and under other load. Program step cost is not the cause. A sandboxed frame in view and clicked ran at full rate; one scrolled out of view was throttled to a frame every 10 s, which counts as one slowdown per absence. Whether this is what Ben saw is **not established**: the real claude.ai artifact was not observed.

## Method

[`scripts/stall-probe`](../scripts/stall-probe/README.md): the published folder built by `scripts/slice-artifact/build.js`, timing spans patched into the temp copy, run in headless WebKit (`sleepy` 0.2.0, 1280x800, 60 frames a second, `performance.now` stepping by 1 ms). "Framed" is `<iframe sandbox="allow-scripts allow-same-origin">` of another origin. A **long frame** is a gap over 1/15 s.

> **Note (2026-12-08, session 76):** `scripts/stall-probe` and the `slice-artifact` build it ran were deleted with the JS gallery; both are at the tag `js-gallery-final`.

**Calibration** (`measure.js inject-span inject-task inject-render --seconds 20`): each of the three kinds of injected stall, 9 times, gave 9 long frames, 9 driver-capped frames and an N001 counting 9. An injected span was named; a task between frames read as `(busy outside the spans)`; a heavy repaint read as `(idle: the frame came late)`. So **"idle" does not mean "throttled"**. A `--bare` run (no spans, 20 s) had no long frames, as the instrumented one had.

**Load.** Other agents ran `npm test` on this machine throughout (about 28 s of heavy CPU each; load average up to 19). From 12:08:48 CST the processes and load were sampled every 5 s. A long frame counts as "under tests" if a `node --test` process was seen within 5 s of it. The sampler and that classification were scratch scripts and are not kept.

## Observed

### Survey, left alone, 10 minutes

| Run (`measure.js … --seconds 600 --bucket 60`) | Long frames | Of them under tests | Share of run under tests |
|---|---|---|---|
| `idle` | 38 (33 mostly trace charts) | unknown for 37 (before the sampler); 1 quiet, at 586 s | tests ran about 12:05–12:09, the run's last four minutes or more |
| `idle --frame visible` | 63 (44 mostly trace charts) | 61; 2 quiet, at 580 and 595 s | 54% |
| `neither` (no trace charts, no why text) | **0** (longest gap 27 ms) | none | 17% |

- Every driver-capped frame was a long frame, and the page's own N001 agreed within the way it groups adjacent ones (38 capped, "36 times").
- **Trace chart time per display frame** rose in a straight line, in the quiet stretches too: about 0.35 ms in minute 1, 0.9 in minute 2, 1.5 in minute 3 (`panes --frame visible`, 11% under tests, 0 long frames), and 6.4 in minute 10 (`idle`). The panels draw about every sixth or seventh frame, so one draw cost roughly 40 ms at minute 10. The largest single draw seen was 115 ms (under tests).
- Survey has **12 trace charts**. [`session.js`](../kit/page/host/session.js)'s `snapshot` adds a point per chart per display frame to a `SeriesStore` with no window; [`main.js`](../kit/page/host/main.js)'s `panels` then copies, scans and strokes every point of every chart. At minute 10 that is about 36,000 points a chart.
- **The why text** is the second growing cost: `run.why()` copies the whole input log (a frame entry per frame) each draw, 0.6 ms per frame (about 4 ms a draw) at minute 10, with no rebuild to explain. After edits the why text itself also grows (0.7 ms per frame in minute 3 of `edit`).
- **Everything else stayed flat and small**: the Program's step, state commit, hash, checkpoint, diagnostics list, views and tiles each averaged under 0.2 ms a frame. With both panel costs off, the heartbeat saw almost no main-thread hold of 5 ms or more.

### Ordinary use, 3 minutes each (`keys edit panes --seconds 180`)

| | Long frames, unframed | Long frames, framed |
|---|---|---|
| `keys` (driving) | 4 | 1 |
| `edit` (Apply every 5 s) | 14 | 4 |
| `panes` (all open) | 1 | 0 |

All 24 were under tests. The differences between columns and rows follow how much of each run was under tests (24% to 81%) and are **not** evidence about framing or editing. Rebuilding on Apply cost at most 8 ms in one frame in the spans measured; the async part of a build is not in a span.

### Framing and other workbenches

| Run (`node scripts/stall-probe/measure.js …`) | Frames | Long frames |
|---|---|---|
| survey, `idle --seconds 600 --frame visible` (clicked for real) | 60 a second, as unframed (16.7 ms mean in minutes 1 and 2) | in the table above |
| survey, `noclick --seconds 45 --frame visible` (framed, started by a script, never interacted with, not focused) | **30 a second** (33.3 ms) | 0: under the cap |
| survey, `idle --seconds 45 --frame offscreen` (framed, scrolled out of view, never interacted with) | **one every 10 s** | all 3; T advanced 0.2 s in 30 s; one N001, "has not caught up" |
| `idle --seconds 60 --workbench render` (pins and a tag, not a game) | 60 a second | 0; 2 trace charts |
| `idle --seconds 60 --workbench lens` (an optics bench, not a game) | 60 a second | 0; **no** trace charts, its state having no number outside a list |

So WebKit throttles a frame out of view hard. A run of capped frames is one slowdown however long it lasts, so this adds **one** to the count each time the page goes out of view and comes back, not many. The 30-a-second run is consistent with WebKit throttling a cross-origin frame nobody has interacted with; focus and interaction were not separated. The two non-game runs last one minute, too short to show growth. Both ran on the repository's kit and examples copied beside the built page, which publishes only survey.

> **Fixed 2026-12-01 (leaf `BJBqFL`):** `afterNow` now works in exact rationals ([`instant.js`](../kit/page/instant.js)), tested over every millisecond to 600,000. The next section describes the fault as found.

### A second fault found on the way (not fixed)

One framed `keys` run threw `an input stamped 323/10 is not after the last instant run, 323/10`, listed by the page. [`page.js`](../kit/page/page.js)'s `afterNow` computes `(Math.floor(T * 1000) + 1) / 1000`, and `32.3 * 1000` is `32299.999999999996`, so it returns 32.3, T itself. `node -e 'console.log((Math.floor(32.3*1000)+1)/1000)'` prints `32.3`. The same holds for 5,907 of the first 600,000 millisecond values of T. A key or Control input logged at such a T throws and is lost. It is not a cause of N001.

## Not observed

- **The real claude.ai artifact**, its frame's attributes and content security policy, and whatever else that tab is doing.
- Safari itself, Chromium, the desktop or mobile apps, Low Power Mode, a slower machine.
- **A hidden tab or window.** The headless page always reported `visible`. From the code ([`driver.js`](../kit/run/driver.js)), a tab that gets no frames while hidden gives one capped frame on return, so one slowdown per visit; this was not run. An unfocused page was seen only in the two framed short runs above.
- **Runs over 10 minutes.** A 25-minute run was planned and cancelled to end the session. Extrapolating the straight line (not observed), one panel draw would pass 1/15 s somewhere around 15 to 20 minutes on this machine, after which many draws would each cost a slowdown, on a quiet machine too.
- Trace charts off **alone** (only with the why text off), and a quiet repeat of the 10-minute runs: both cancelled with it. So the split between the two panel costs rests on span times, and the quiet-machine long-frame count on the quiet stretches above.
- Memory and garbage collection. The series, input log and state hashes all grow; the heap was not measured. Whether `Math.min(...xs)` in [`views.js`](../kit/page/host/views.js)'s `chart` throws on a long enough series was not tried.

## What to try in the real artifact (no developer tools)

1. Reload the artifact, click to start, and leave it in view with nothing else busy. Copy the header's status (it shows `T … s`) and the N001 line ("N times, S s in all") at about 1, 5, 10 and 15 minutes.
2. Reload and note that the count starts over.

| What you see | What it points to |
|---|---|
| Few or none at first, then faster and faster; a reload clears it | the growing panel work (this finding) |
| A steady stream from the first minute, whatever the age | something about that machine or the artifact's frame: not reproduced here |
| The count goes up by about one each time you come back to the tab, or scroll the artifact back into view | the browser throttling a page that is not shown, which is expected |
| Bursts while the machine or other tabs are busy | load, which the growing work leaves less room for |

## Recommendation

> **Done 2026-12-01 (leaf `i3JLFj`):** items 2 and 3 as written, and item 1 as a decimation of the whole history rather than a window; the figures are in the leaf's report and [the host README](../kit/page/host/README.md). `Math.min(...xs)` in `chart` does throw on a long series (a RangeError past about 125,000 arguments in Node) and is replaced by a loop.

Make both panel costs independent of the run's age (not done here):

1. **Bound the trace history**: keep a fixed window or a fixed number of points per chart (decimating if the whole history must show).
2. **Do not draw charts for a closed Traces pane**, as the State pane already does.
3. **Build the why text only when the builds changed**, so an idle run does not copy its log ten times a second.

Then rerun `measure.js idle --seconds 1500` on a quiet machine: trace and why time per frame should be flat. File the `afterNow` rounding as its own bug, with a regression test at T = 32.3.
