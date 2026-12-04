# Where a gallery workbench's time goes, before any Rust port

*2026-12-04, leaf `7soE7c` (spike `Gu9g76`). Measured only; no tracked file changed. The question: Ben is weighing moving the kit (about 56k lines of plain JS) to Rust compiled to one `.wasm`, for speed. Before that, where does time actually go for lens-bench, fm-synth, grotesk and playground (`examples/gallery`), headless and in the page?*

## Short answer

**A Rust/wasm core would speed up very little that a person waits for.** The scheduler, hashing and package step code take **1 to 6%** of loading these four workbenches, and about **15%** of a clocked workbench's frame. That frame is about **0.13 ms** headless, against a 16.7 ms display frame. Even a 10x faster core saves under 0.02 ms a frame and at most about 13% of a load.

The time people actually wait for goes somewhere else. **When a workbench loads, and on every committed edit, the render check builds the whole workbench file again once for each value a view can send:** 806 builds for grotesk and 257 for fm-synth. Inside each build, kit/define reads a JS stack trace for every builder call, to record where in the author's file the call was made. That is **82 to 86%** of grotesk's load (counting everything those builds call). In headless WebKit a grotesk commit holds the page for **370 to 440 ms**, and its load holds it for 430 to 720 ms. Previews (dragging, not yet released) cost 5 to 15 ms of JS and rendering, of which the core is under 1%.

**Two JS fixes would each buy more than a port:**

1. Judge view sends without rebuilding the workbench once per value.
2. Read call sites more cheaply.

In `wb`, one more problem makes every build about **18x** slower (11 ms against 0.6 ms): its modules load from `data:` URLs, so every stack frame carries the whole module text.

All four gallery workbenches declare `.clock("none")`, so they have no steady-state frames. "Wall time per simulated second" does not apply to them. For a clocked case I used `examples/survey`.

## Method

- **Headless:** `node scripts/wb/wb.js run <workbench>`. Then a scratch driver (`7soE7c-drive.mjs`, now in [scripts/frame-profile](../scripts/frame-profile/README.md)) calls kit/wb's `open` (load, build, render check) and `play` in-process, timed with `performance.now`. It profiles each phase with `node:inspector` (`Profiler.start`/`stop`, 200 µs sampling). It wraps `loaded.rebuild` to count builds. A second copy of the kit, in scratch, changes one thing: `scripts/wb/env.js`'s `makeUrl` writes each module to a temp file and returns a short `file://` URL in place of a `data:` URL. That is how the page's short `blob:` URLs behave.
- **Whole-process profiles:** `node --cpu-prof --cpu-prof-interval 100 scripts/wb/wb.js run examples/gallery/<w>/workbench.js`. Self time is grouped by kit folder, with inclusive time for named functions (`7soE7c-agg.mjs`, `7soE7c-groups.mjs`).
- **Page:** `sleepy` 0.2 (headless WebKit, 1600x1000), on `node scripts/serve/serve.js 8791` serving the repository, opened at `/kit/page/host/?workbench=/examples/gallery/<w>/workbench.js`. A page-world script injected at document start does three things:
  - wraps `requestAnimationFrame`, to time every rAF callback (the run plus view work);
  - posts a `MessageChannel` message at the end of each frame's callbacks. Its delay is the main-thread rendering after the callbacks (style, layout, paint);
  - runs a 1 ms `setTimeout` heartbeat. Gaps over 20 ms are tasks outside rAF (build, check).

  Edits set an `<input>`'s value and dispatch `input`, which is a preview, or `input` then `change`, which is a commit.
- **Calibration** (page): a 200 ms busy loop read as a 207 ms heartbeat gap, and a 30 ms busy rAF callback read as 30 ms. The heartbeat's floor is about 9 to 10 ms (WebKit clamps timers), so a gap under 10 ms means nothing. `performance.now` steps by 1 ms. In-process profiles reconcile with wall time: grotesk `open` sampled 2,616 ms and timed 2,642 ms. Whole-process profiles at 100 µs inflate stack-heavy code: grotesk took 6.4 s profiled against 3.9 s unprofiled. So read their shares, not their milliseconds.
- **Load on the machine:** other agents ran Rust builds and test suites throughout. `vm.loadavg` was 7 to 24 during these runs: 10.4 at the first `wb run`, 17 to 24 during the page loads, 6.9 to 17.7 during the profiles. Absolute times can be 2x off. Grotesk's `open` ranged from 0.93 to 2.96 s in the short-URL copy across runs. Shares and counts are stable. Rerun quiet before quoting any absolute figure.

## Headless: load and play

Wall time, in-process, warm (the kit already imported). Reps 2 and later of `7soE7c-drive.mjs examples/gallery/<w>/workbench.js --reps 4 --rebuilds 5`, load average 9 to 17.

| Workbench | `open` (load, build, render check) | `play`, instant 0 (run, views, view check) | one `loaded.rebuild` (`data:` URLs) | same, short `file:` URLs | builds during one `play` |
|---|---|---|---|---|---|
| lens-bench | 54–62 ms | 23–25 ms | 12.5 ms | 1.2 ms | 3 |
| fm-synth | 239–251 ms | 207–215 ms | 9.4 ms | 0.3–0.5 ms | 257 |
| grotesk | 2,311–2,498 ms | 2,232–2,237 ms | 11.0 ms | 0.6–0.7 ms | 806 |
| playground | 37 ms | 6–7 ms | 7.5 ms | 0.3–0.4 ms | 0 |

With short URLs, grotesk's `open` falls to 931–1,041 ms and fm-synth's to 181–246 ms. That figure comes from running the same command on the scratch copy, `7soE7c-drive-copy.mjs`. Whole `wb run` process: lens-bench 0.34 s, fm-synth 0.74 s, grotesk 3.91 s, playground 0.26 s (`/usr/bin/time -p node scripts/wb/wb.js run examples/gallery/<w>/workbench.js`).

**Param edits headless.** `--edits 20 '%T:sonnar.param.fnumber=%V' 2,2.8,4,5.6,8`: lens-bench costs 14 ms an input. `--edits 5 '%T:regular.param.stem=%V' 60,84,100,120`: grotesk costs 1,425 ms an input, or 570–590 ms with short URLs. Almost all of it is `wb`'s view check judging each send again after every param change (below). The page does not run that check on every frame.

### Where `open` goes, by owner

Self time from `Profiler` on `open`. The first column of each pair is the first `open` with `data:` URLs (`--prof … -ph`, `open0`). The second is a warm `open` with short URLs (`-short`, `open1`). "Core" means kit/run, build, interp, lir, ir, emit, seam and harness. "Builder" means kit/define. "Load" means kit/parse, vendor (acorn), lower, workbench, package and core. "Views" means kit/view, panel, page and wb. "Engine" means GC, the VM and Node internals: module compile, and V8's stack formatting `defaultPrepareStackTrace`.

| Share of `open` | lens-bench | fm-synth | grotesk | playground |
|---|---|---|---|---|
| core | 5.7 / 6.3% | 1.2 / 0.7% | 1.7 / 1.8% | 6.7 / 4.4% |
| package code (runtimes, kernels, render functions) | 9.6 / 7.8% | 11.1 / 1.1% | 1.0 / 0.8% | 6.1 / 5.7% |
| **could move to Rust/wasm (sum)** | **15 / 14%** | **12 / 2%** | **3 / 3%** | **13 / 10%** |
| builder (kit/define, runs the author's JS) | 16.6 / 7.1% | 44.0 / 50.7% | 68.1 / 62.2% | 8.5 / 1.3% |
| load pipeline | 35.9 / 59.1% | 15.5 / 16.4% | 6.4 / 7.8% | 43.9 / 52.9% |
| views and page | 14.9 / 8.3% | 7.2 / 6.2% | 2.3 / 2.9% | 12.4 / 15.3% |
| engine (GC, VM, module compile, stack formatting) | 17 / 11% | 21 / 25% | 21 / 25% | 24 / 20% |
| *inclusive: the render check* | 45 / 35% | 78 / 84% | 88 / 92% | 27 / 28% |
| *inclusive: whole-file rebuilds inside it* | 8 / 9% | 56 / 72% | 82 / 86% | 0 / 0% |
| *inclusive: kit/define reading stacks* | 3 / 2% | 34 / 54% | 56 / 49% | 0 / 0% |

Reproduce: `node scripts/frame-profile/7soE7c-drive.mjs examples/gallery/<w>/workbench.js --rebuilds 5 --prof <dir>`, then `node 7soE7c-groups.mjs <dir>/open0.cpuprofile`.

Package code can move only if it is lowered: by the no-JS-escape-hatch ruling it should be, eventually. kit/define cannot move as it stands. It runs the author's builder functions, which are JS, and it finds their call sites by reading JS stack traces.

## Clocked frames: survey, for contrast

`node --cpu-prof scripts/wb/wb.js run examples/survey/workbench.js --for 300`: 18,000 frames at 60 Hz. The run took 2.49 s against 0.27 s for `--for 4`, so about **0.13 ms a frame, or 7.6 ms per simulated second**, view check included.

| Share of the profile | |
|---|---|
| views (kit/view `markup.js` and `gestures.js`: `wb`'s view check parsing each frame's markup) | 55% (62% with kit/page and wb) |
| kit/run (scheduler, `replan`, `part`, `run-api`, `members`, `wires`) | 7.5% |
| kit/build `key.js` (`text`, `stateHash`: hashing) | 6.8% |
| package code (the step) | 1.9% |
| GC and VM | 12% |
| **could move to Rust/wasm (core and package)** | **about 17%, about 22 µs a frame** |

This agrees with [the stall findings](2026-12-01-stall-findings.md), measured in the page: the step, state commit, hash and checkpoint each averaged under 0.2 ms a frame. What grew there was the page's trace charts and its why text, both JS panel work.

## The page (headless WebKit)

A real browser was driven. `sleepy` is installed (Playwright and Puppeteer are not, and none was installed). This is WebKit only: Chrome (V8) was not measured.

### Cold load

Three sequential loads each, a fresh session per load (the server sends `no-store`). Load average 15 to 24.

| Workbench | Requests: kit modules + package files + CSS | last module response | longest hold (the build and render check) | first rAF (first frame) |
|---|---|---|---|---|
| lens-bench | 300 + 32 + 1 | 124–194 ms | 65–107 ms | 243–392 ms |
| fm-synth | 300 + 34 + 1 | 125–199 ms | 210–343 ms | 375–611 ms |
| grotesk | 300 + 35 + 1 | 124–200 ms | 431–719 ms | 613–1,015 ms |
| playground | 300 + 38 + 1 | 124–175 ms | 42–53 ms | 215–285 ms |

`performance.getEntriesByType("resource")` with the buffer raised to 10,000. **The default buffer of 250 entries truncates the count.** The 300 kit modules are `script` entries, one request each (no bundle). The package files are `fetch` entries.

On localhost, fetching and evaluating 300 modules takes about 125 to 200 ms. That is 20 to 55% of the time to first frame for lens-bench and playground, and 15 to 20% for grotesk. Over claude.ai's artifact host each request has real latency, so this share will be larger there. That was **not measured**.

### Frames and edits

Measured with `7soE7c-edit.js` via `sleepy eval --session … --file`, on 5 to 8 edits each. All four workbenches have no clock. While idle, the page's rAF callbacks average 0.06 to 0.36 ms and its rendering 0.11 to 0.19 ms.

| Edit | event handler | rAF JS (run + views) | rendering after rAF | hold outside rAF |
|---|---|---|---|---|
| lens-bench, f-number param slider, preview (`input`) | 3–5 ms | 2–4 ms | 3–7 ms | under 10 ms (none seen) |
| lens-bench, f-number in a view, commit (`change`) | 3–4 ms | 4–6 ms | 2–7 ms | 24–32 ms |
| fm-synth, operator ratio in a view, commit | 2–4 ms | 8–52 ms | 7–13 ms | 81–147 ms |
| grotesk, cap-height slider, preview | 2–3 ms | 7–8 ms | 1–4 ms | under 10 ms |
| grotesk, cap-height slider, commit | 2–3 ms | 22–29 ms | 1–6 ms | **372–439 ms** (one of 5 under 10) |
| playground, source text edit (`input`) | 1–4 ms | 1–3 ms | 2–5 ms | under 10 ms |

A commit writes the text back and reloads it. That rebuilds and runs the render check again (kit/core `editor.js` `reload`, then `load.js`'s render check). So a commit's hold is the load's build-and-check hold again, without the module fetch. A JSC profiler was not available, so the in-page split of that hold is **inferred** from the Node profile of the same code path (`open`), not measured.

## Answers

### What a Rust/wasm core could take, and what it would buy

The share a core could take is s. The end-to-end gain at a core speedup k is 1 − 1/((1−s) + s/k).

| Case | s (core + package code) | 2x | 5x | 10x |
|---|---|---|---|---|
| clocked frame (survey, headless 0.13 ms) | about 17% | −8.5% (11 µs) | −14% (18 µs) | −15% (20 µs) |
| clocked frame in the page (16.7 ms budget; run under 0.5 ms) | under 3% of the frame | not visible | not visible | not visible |
| gallery preview edit (5–15 ms) | under 1% | none | none | none |
| grotesk load or commit (430–720 ms hold) | about 3% | −1.5% (about 8 ms) | −2.4% | −2.7% (about 15 ms) |
| fm-synth load | 2–12% | −1 to −6% | −2 to −10% | −2 to −11% |
| lens-bench, playground load | 10–15% | −5 to −7% | −8 to −12% | −9 to −13% |

**What stays in JS whatever we do:**

- the DOM and its rendering;
- the views (kit/view markup into the DOM, panels);
- the editor and the page host;
- the 300-module host's own loading;
- kit/define for as long as authors write builders and packages in JS.

On these workbenches that is 85 to 99% of what a person waits for. A wasm core also adds costs: its own download and compile, and calls across the JS/wasm boundary for every builder call and snapshot.

### Top 5 hot spots

Ranked by what a person waits for: gallery load and commit. Shares are of grotesk's `open` unless noted.

| # | Function, file | Share | Why |
|---|---|---|---|
| 1 | `judgeSends` → `unbuildable` / `refusalOf` ([element-events.js](../kit/page/host/element-events.js):75–95) → `out.rebuild` → `partAgain` ([load.js](../kit/core/load.js):315), from `renderDiagnostics` ([view-check.js](../kit/page/host/view-check.js):94) | 82–86% inclusive in grotesk, 56–72% in fm-synth | the render check judges each value a view can send by running the whole workbench file again. Its cache key is the build stamp, so every param change or reload throws the cache away |
| 2 | `outsideFrames` ([site.js](../kit/define/site.js):28): `new Error().stack` with `stackTraceLimit` 100, V8's `defaultPrepareStackTrace`, and the `FRAME` regex | 49–56% inclusive in grotesk, 34–54% in fm-synth. Within `data:` URLs the regex alone is 30% | a stack string is built and parsed for every builder call (`callSite`, `chainedSite`). Under `data:` URLs each frame carries the whole base64 module, so a build costs 11 ms in place of 0.6 ms |
| 3 | `matchShape` ([shapes.js](../kit/define/shapes.js):284) | 14–15% self | shape matching of builder arguments, run again on each of the 806 rebuilds |
| 4 | `element`, `name`, `decode` ([markup.js](../kit/view/markup.js):29–85) and `gestureOf`/`pageAttrs` ([gestures.js](../kit/view/gestures.js):66–143) | 55% of a clocked headless frame (survey) | `wb`'s view check parses each frame's markup string. The page parses markup into the DOM too |
| 5 | acorn ([acorn.mjs](../kit/vendor/acorn/acorn.mjs)) and `walkNodes` ([module.js](../kit/parse/module.js):40) | 15–27% of the first `open` for lens-bench and playground | each package's sources are parsed at load (packages scanned, examples given their scope) |

Next in line: `text` and `stateHash` in kit/build `key.js` take 6.8% of a clocked frame (hashing: the clearest port candidate), and kit/run takes 7.5%.

### JS-side fixes that buy more than a port

1. **Stop rebuilding the whole workbench file once per value a view can send.** Options: judge a send lazily, when it is first sent; keep the answers across reloads, keyed by text and value, not by build stamp; judge by write-back's own type and Grammar bounds first, and rebuild only for what those cannot decide; or run the check off the main thread or in idle time. This would cut up to 82–86% of grotesk's load and most of its 370–440 ms commit hold. Measuring that fix is its own leaf.
2. **Cheaper call sites in kit/define.** On V8, use `Error.prepareStackTrace` or `Error.captureStackTrace` with structured call sites, not a formatted string scanned by regex. Lower `stackTraceLimit` from 100 to the depth actually needed. Or capture a site only when a diagnostic needs one. This is half of grotesk's build time even with short URLs.
3. **`wb` and tests: load modules from short URLs, not `data:` URLs.** One change in scratch (`file://` temp files in `env.js`) cut a build from 11 ms to 0.6 ms and grotesk's `open` from about 2.3 s to about 1 s. Any test that loads through `scripts/wb/env.js`'s `ENV` probably pays the same; I did not measure the suite.
4. For clocked workbenches over long runs, the [stall findings](2026-12-01-stall-findings.md)' unbounded trace-chart series and why text still apply. They are JS panel work, not core work.

## Not measured, and caveats

- **Chrome (V8) in the page was not measured.** Only WebKit was. In Node, V8's stack formatting is a large share of each build, so in Chrome grotesk's load and commit may hold longer than in WebKit.
- **The split of a page hold by module** comes from Node's profile of the same code, not from a JSC profile.
- **The artifact host's latency for 300 module requests** was not measured.
- **A port's own costs** (wasm download and compile, boundary crossings) were not measured.
- **Absolute times ran under heavy load** (load average 7 to 24). Treat every millisecond as within 2x. Counts (806 and 257 builds, 300 modules) and shares are what to rely on.
- **The headless figures include `wb`'s per-frame view check**, which the page does not run every frame. So `play` with inputs overstates a page edit.

## Scripts

The scratch scripts (`7soE7c-drive.mjs`, `7soE7c-agg.mjs`, `7soE7c-groups.mjs`, `7soE7c-inject.js`, `7soE7c-edit.js`, `7soE7c-loadfacts.js`) were written to the session's scratch folder, per the leaf's brief, and are not in the repository. Each is under 80 lines and described in *Method*. To keep them re-runnable, file them as `scripts/frame-profile/` (README and Traps). One trap from this run: the WebKit resource-timing buffer stops at 250 entries, so raise it before counting a page's requests.
