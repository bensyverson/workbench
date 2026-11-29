# Lens Bench trial: a whole workbench on today's kit

The Lens Bench leg (leaf `hM86u4`, plan [project/2026-11-29-lens-bench-leg-plan.md](../../project/2026-11-29-lens-bench-leg-plan.md)): one blind `claude -p` agent builds a whole workbench with the kit as it is (a Dialect and Grammar, a runtime that traces rays, a Draw picture, a UI with a Grip and Controls, two example Programs transcribing published lenses, and a glue) and plays it on the workbench page. Ben's bar: "a nontrivial Lens Bench that can model up to reasonably complex designs like Sonnar and Double Gauss." The leg measures the kit, not the agent. It is not a game, and it uses none of the founding examples' vocabulary. Modeled on [scripts/m4-trial](../m4-trial/README.md) (run.sh guards, brief shape, exit codes, record layout); the documents a leg gets are the kit's own.

## What is here

| Path | What |
|---|---|
| `brief.md`, `run.sh` | the brief and launcher: `run.sh <dir> <model>`, `<dir>` fresh, absolute, outside the repository and `~/.claude` (use `/private/tmp/hM86u4-<tier>`). It copies `rules.md`, `task.md`, `prescriptions/` (the three data files) and the kit's documentation into `docs/`, laid out as in the repository (`kit/START.md`, `kit/API.md`, `kit/docs/*.md`, the READMEs of define, seam, draw, package, compose, run and page, `kit/define/codes.js`, the package format draft and the controls draft, which API.md names for the Control kinds); writes `check.sh` and `hash.sh`; caps the leg's spend with `--max-budget-usd` (`LENS_BUDGET`, default 15); writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` and `wall.txt` (start and end, epoch seconds) |
| `docs/task.md`, `docs/rules.md` | the task (Ben's sketch quoted, the outcomes, the two lenses, the glue, what the checker does) and the rules (R1 to R6; R5 is REPORT.md's sections, with "Where the trace lives" added) |
| `data/` | the prescriptions and the glass table (below) |
| `check.js`, `checker/` | `node scripts/lens-trial/check.js <leg dir>`, with `LENS_TRIAL_LOG` appending one JSON line per run (its `measured` holds each example's efl, bfl, ops, Grips, drag and Controls). Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log), 4 the folder is missing. `checker/leg.js` is the check, `checker/env.js` the page in Node (the host's loader env, a stub canvas, and kit/page/host's own `createSession` driven frame by frame), `checker/paraxial.js` the independent tracer |
| `fixtures/leg/` | the checker's reference leg: `optic/`, a 90-line package that traces the two prescriptions paraxially, draws surfaces and three rays, declares a radius Grip and field and aperture Controls, and `workbench.js`. Written by the harness's builder to test the checker, never a leg's input. Its rays' points are a state list of its own `v2` vector since 2026-11-29 (job `0AGJwU`; they were `list(list("f64", 2), 34)` while kit/draw refused that), rehashed with `node scripts/pkg/hash.js`. Excluded from `tsconfig.json`, and outside `test/` |
| `test/paraxial.test.js` | the tracer against closed forms (a thick singlet, a flat surface, a negative lens) and against both patents' published focal length (within 1%); the semi-diameters in the data files are the derived ones |
| `test/check.test.js` | the reference leg checks clean, each T code fires on a copy of it with one thing broken, and the CLI's exit codes and log |
| `metrics.js`, `test/metrics.test.js` | `node scripts/lens-trial/metrics.js <leg dir> [--leg-root <dir the leg ran in>]`: JSON from the transcript (plain or gzipped) and the folder: turns, wall and API time, cost, tokens (input, cache creation, cache read, output), every Read and shell command, each failed or refused tool call, every absolute path outside the leg's folder (a blindness breach to read by hand), and each hand-in file's line count. A frozen run's `metrics.json` is its output on the live folder |
| `reply.js` | `node scripts/lens-trial/reply.js <record dir>`: saves the transcript's closing reply as `REPLY.md`, marked as saved by the integrator |
| `runs/<date>-<tier>/` | the recorded legs (below); excluded from `tsconfig.json` and outside `test/` |

## The prescriptions and glasses (`data/`)

| File | Source | Published | Traced (`checker/paraxial.js`) |
|---|---|---|---|
| `double-gauss.json` | W. Merté (Carl Zeiss), US Patent 1,786,916 (1930), Example 2 (Fig. 2): a Biotar-type Double Gauss, 6 elements in 4 groups, f/1.4 | f = 100 | EFL 99.913, BFL 65.329 |
| `sonnar.json` | L. Bertele (Zeiss Ikon), US Patent 1,998,704 (1935), Example I: a Sonnar, 6 elements in 3 groups, f/2 | f = 100 mm | EFL 100.030, BFL 48.366 |
| `glasses.json` | each patent's own table of nd and v, keyed by six-digit glass code | | |

Transcribed by hand from the patents' scans (Google Patents' PDFs, rendered with PDFKit; the OCR text on the patent pages is garbled). The patents are in the public domain, and their glasses are the ones that define their focal lengths, so the glass table is theirs, not a modern catalog's: Ben's sketch asks for manufacturer-agnostic materials, and the glass code is that convention. **Considered and dropped:** Bertele's US 1,975,678 (the 1934 Sonnar f/1.5) prints "f=100", but its table traces to EFL 96.96, 3% off (the transcription was checked twice at 5× scale), so it cannot verify a tracer.

**What the files write.** Surfaces run from the object side. **A flat surface is `"radius": null`** (JSON has no Infinity; null means zero curvature, so the tracer gives it no power: `test/paraxial.test.js`, "a flat surface and a stop add no power"); a positive radius has its center on the image side. `thickness` is the axial distance to the next surface (null on the last: the patents give no back focal distance). `glass` is the medium after the surface, a glass code or `"air"`. The stop is a flat surface with `"stop": true`. **Not published, and so marked in each file's `notes`:** the stop's position (the middle of the air space the patent names, or the central one), the field (`fieldHalfAngle`, 10°, chosen so every semi-diameter stays under its radius) and each `semiDiameter` (a paraxial axial ray at the f-number plus a chief ray at the field, rounded up to 0.5 mm: `semiDiameters` in `checker/paraxial.js`, pinned by the test). The surfaces are spherical or flat: aspheres come later with the optimizer (Ben, 2026-11-29).

## The checks

The package folder is loaded as the page loads it (kit/page/host's `loadOnePackage`: K codes), its examples built (`checkExamples`, K012) and its manifest tests run (`runTests`, H006 to H008) when it has any. Each prescribed example is then played alone as the page plays a preset (`loadPreset` and `createSession`: S, N, H, J codes) on fresh sessions: one for the outputs and the picture, one per Grip drag, one per Control. Then `workbench.js` is loaded with the package (`loadWorkbench`) and played two seconds. Every error-severity diagnostic fails the leg. The trial's own codes:

| Code | When |
|---|---|
| T100 | the folder holds no package folder, or more than one |
| T101 | the manifest's `examples` lacks `examples/double-gauss.js` or `examples/sonnar.js` |
| T102 | an example has no finite number on a value output named `efl` or `bfl` |
| T103 | `efl` differs from the checker's trace of the published prescription by more than 0.5% of the traced EFL |
| T104 | `bfl` likewise (the same tolerance, in mm) |
| T105 | the shown picture is empty |
| T106 | the UI declares no Grip |
| T107 | no enabled Grip is on the stage |
| T108 | dragging each enabled Grip 24 canvas pixels each way, in turn, changed neither the EFL nor the picture |
| T109 | the UI declares fewer than two Controls (the task asks for the field and the aperture) |
| T110 | fewer than two Controls changed the picture when played (a number moved three quarters of the way to the far end of its range, a toggle flipped, another choice, a vector at its max, a buttons Control's first button; other kinds are not played) |
| T111 | no `workbench.js`, or it did not build |
| T112 | no part of the glue is of the package's Dialect |
| T113 | the glue's shown picture is empty after two seconds |

The tolerance (0.5% of the EFL, 0.5 mm here) passes any correct paraxial trace and a real-ray trace at a small height, and fails a mistyped radius or thickness (`test/check.test.js`). That a Grip targets a radius, and that the rays reach the image plane, is read by hand from the hand-in and the screenshot: the checker sees only that a drag changed the EFL or the picture.

## Running the trial

Sandbox off (`claude` reads `~/.claude`), the legs one after the other, Sonnet first:

```sh
scripts/lens-trial/run.sh /private/tmp/hM86u4-sonnet sonnet
LENS_BUDGET=8 scripts/lens-trial/run.sh /private/tmp/hM86u4-haiku haiku
```

Then record each leg (`node scripts/draw-trial/record.js <leg dir> scripts/lens-trial/runs/<date>-<tier>` copies the hand-in, REPORT.md, log and gzipped transcript; copy `wall.txt` and save `metrics.js`'s output as `metrics.json`), save its closing reply (`reply.js`), run the checker on the frozen copy with `LENS_TRIAL_LOG` pointing at its `log.jsonl` (so each log ends with the integrator's recheck), and play it on the page: serve the repository root (`node scripts/serve/serve.js`, [its README](../serve/README.md)) and open `/kit/page/host/index.html?workbench=/scripts/lens-trial/runs/<date>-<tier>/workbench.js` (the glue) and `?packages=/scripts/lens-trial/runs/<date>-<tier>/<package>/&preset=<package>/examples/<example>.js` (each prescribed example) with sleepy, at a 2400×1400 viewport, after the header reports the shown list's ops (a shot taken at `--wait-for canvas` alone can catch the page still "starting…").

## Run 2026-11-29 (leaf `hM86u4`)

Both legs were blind, clean, and handed in unmassaged (**the massage was 0 lines**). Both meet the checker's bar: both designs modeled, EFL and BFL equal to the trace to the third decimal, a cross-section with traced rays reaching the image plane (by hand, from the screenshots), a Grip that edits a radius and writes it back, field and aperture Controls, the page plays the glue. Figures from `metrics.js` on each live folder, the checker's log, and `wc -l`.

| | Sonnet 5.5 | Haiku 5.5 |
|---|---|---|
| Wall time, turns, cost | 234 s, 37 turns, $1.16 | 539 s, 46 turns, $0.71 |
| Tokens (input / cache creation / cache read / output) | 36 / 160,901 / 2,016,281 / 31,615 | 80 / 223,252 / 6,086,439 / 114,065 |
| Difficulty (its own) | 2 of 5 | 3 of 5 |
| Checker runs | 4: K012 and L003 (a Draw line's points from a state list of its own vector), then clean ×3 | 7: K012, L003, S111; S102, S111, T107; T107 ×2 (the Grip's address); then clean ×3 |
| Trusted runtime JS | `trace.js` 100 lines (paraxial y-nu, an exact meridional trace, secant ray aiming), `lensbench.runtime.js` 112 (view layout, outlines, ray polylines, stop, Grip positions and axes); the Draw builders only map state lists | `lens.trace.js` 217 lines (paraxial, real refraction, outlines, marks, Grips), `lens.runtime.js` 24 |
| Glass table | `glasses.js`, a JS module the Grammar's check and the runtime both import (a check cannot read a data file) | `glasses.json`, a data file the runtime reads as `ctx.files.glasses`; an unknown glass fails at init with a plain Error |
| Field and aperture | params, with part-local Controls `to: "param.<name>"` (a drag's rebuild reruns init, so Event-input state would be lost) | Event-input Controls wired by the glue, their last values kept in state; init starts from the params `fNumber` and `fieldAngle`, so a Grip's rebuild (which reruns init, by Sonnet's reading of kit/run's README; not tested here) would reset them |
| Refusals and failed calls | one Read over 25,000 tokens (define/README.md), read by offset | one failed shell edit (its own sed) |
| Blindness | held: no path outside its folder | reads held; it wrote two scratch files outside its folder (`/private/tmp/hM86u4-scratch`, `/tmp/hM86u4-haiku-check.txt`), deleted them, and said so |

What both reported (their REPORT.md and REPLY.md): a Draw `line` refuses a state list of the Dialect's own 2-vector (job `0AGJwU`); a Grammar check cannot read a data file, so a glass name cannot be refused at build time from the table; a Control's starting `value` is a literal, so the f-number form shows the wrong value on one of the two lenses. Haiku found the Ref id numbering contradiction between kit/define/README.md and the controls draft (job `BtcfZB`) and found the root tag by trial; Sonnet asked whether a Grip's override passes the Grammar's slot checks, which a probe confirmed it does not (job `9m3gUi`). On the page, each preset's last Grip turns disabled with an H011 naming "line 50, column 39" in both hand-ins (job `4x0Ogz`). Records: `runs/2026-11-29-{sonnet,haiku}/`, each with its hand-in, `REPORT.md`, `REPLY.md`, `log.jsonl` (ending with the integrator's recheck), `metrics.json`, `wall.txt`, the gzipped transcript and screenshots (`screenshot-glue.png`, `screenshot-double-gauss.png`, and Sonnet's `screenshot-sonnar.png`).
