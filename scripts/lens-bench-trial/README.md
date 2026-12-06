# Lens Bench Kit trial: a blind leg builds a Lens Bench on today's kit

Leaf `p4oZnc`, rung 1 of [the pressure ladder](../../project/2026-12-01-post-slice-pressure-ladder.md). One blind `claude -p` agent, given only the kit's documentation, a task, rules and a checker, builds a Lens Bench: a Dialect package (a lens as a sequence of surfaces, a glass catalog as a JSON data file the runtime reads, the imaging area as a param), a cross-section view, a second view that draws an x/y chart, and a workbench file that docks them. It replaces the frozen [scripts/lens-trial](../lens-trial/README.md), whose harness predates a workbench file (`kit/workbench`) and the host's loading of one. The leg measures the kit, not the agent: its difficulty is feedback on the design ([the dogfood ruling](../../CLAUDE.md)). Never run with Opus (Sonnet, plus at least one Haiku). **The harness has not run a leg yet**; the integrator runs them.

## What is here

| Path | What |
|---|---|
| `brief.md`, `run.sh` | the brief and the launcher: `run.sh <dir> <model>`, `<dir>` fresh, absolute, outside the repository and `~/.claude` (use `/private/tmp/p4oZnc-<tier>`). `LENS_SETUP_ONLY=1` sets the folder up and starts no agent. It copies `task.md`, `rules.md`, `prescriptions/` and the kit's documentation into the folder, laid out as in the repository (`docs/kit/START.md`, `API.md`, `workbench/README.md` and `record.md`, the READMEs of define, seam, package, run, page/host, view and panel, `define/codes.js`, `docs/*.md`), writes `check.sh`, `hash.sh` and `wb.sh`, caps spend with `--max-budget-usd` (`LENS_BUDGET`, default 15) and writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` and `wall.txt` |
| `docs/task.md`, `docs/rules.md` | what a leg is given: Ben's sketch quoted word for word, the requirements, the two lenses, the glue, what the checker does; rules R1 to R8, and R5's REPORT sections |
| `data/` | the prescriptions and the glass table, copied from the frozen trial (below) |
| `check.js`, `checker/` | `node scripts/lens-bench-trial/check.js <leg dir>`. `leg.js` is the check; `env.js` the page in Node (the loader's env and kit/page/host's own `createSession`, driven by frames); `paraxial.js` the independent tracer; `reads.js` what is read off a page; `chart.js` what makes markup an x/y chart; `scan.js` the network and Node built-in tripwire; `mutate.js` the catalog mutation; `dock.js` the page tree's reading; `codes.js` the codes |
| `fixtures/ref/` | the checker's reference leg: a 7-file package `bench/` (real meridional rays, a ray-fan chart, `glasses.json` read as `ctx.files.glasses`, a `sensor` param, a docked `workbench.js`). Written by the harness's builder to test the checker, **never a leg's input**. Excluded from `tsconfig.json` |
| `fixtures/variants.js` | test support: a copy of the reference leg with text edits applied and the package rehashed |
| `test/` | `leg.test.js` (the reference passes, sixteen broken copies each fail with the code that names them), `prerelease/cli.prerelease.js` (exit codes, printed lines, the log; run by `npm run test:prerelease`), `units.test.js` (chart, scan, mutation, dock), `setup.test.js` (`run.sh`'s folder, the blindness rules, the verbatim sketch, the README's codes), `paraxial.test.js` (the tracer against closed forms and both patents) |

## Usage

```sh
LENS_SETUP_ONLY=1 scripts/lens-bench-trial/run.sh /private/tmp/p4oZnc-sonnet sonnet   # set up, read it, start nothing
scripts/lens-bench-trial/run.sh /private/tmp/p4oZnc-sonnet sonnet                     # sandbox off: claude reads ~/.claude
LENS_BUDGET=8 scripts/lens-bench-trial/run.sh /private/tmp/p4oZnc-haiku haiku
node scripts/lens-bench-trial/check.js <leg dir>                                      # recheck a hand-in
LENS_BENCH_LOG=<record dir>/log.jsonl node scripts/lens-bench-trial/check.js <record dir>   # and log it
```

Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log), 4 the folder is missing. `LENS_BENCH_LOG` appends one JSON line per run (`ok`, `codes`, `diagnostics`, `measured`: each example's efl, bfl, chart facts, Grip drag, sensor and Controls, and the glue's page tree). `LENS_BENCH_FUZZ=<n>` sets the fuzzer's interactions (default 120, `0` skips it); `check.sh` does not set it, so a leg and the integrator's recheck both fuzz 120.

## The checks

The package folder is loaded as the page loads it (kit/core's `loadOnePackage`: K codes), its examples built (`checkExamples`, K012) and its manifest tests run (H006 to H008) when it has any. Each prescribed example is then played alone as the page plays a preset (`loadPreset` and `createSession`) on fresh sessions: one for the outputs and the views, one per Grip drag, one for the sensor, one per Control. Then `workbench.js` is loaded (`loadWorkbench`), its composed `layout` read and the glue played two seconds. The kit's fuzzer (`fuzzWorkbench`, seed 1) runs on each example and the glue. Every error-severity diagnostic fails the leg. The views are **render views only**: the checker calls their functions on what the page hands them and reads the markup (the kit's render check runs when each loads, so its W codes arrive as host diagnostics); a custom element is not run by any Node check, so it would hide the chart from this checker (the task and rules ask for render views and the UI of a leg that declares an element view fails to be read as a chart: T215).

| Code | When |
|---|---|
| T200 | the folder holds no package folder, or more than one |
| T201 | the manifest's `examples` lacks `examples/double-gauss.js` or `examples/sonnar.js` |
| T202 | an example has no finite number on a value output named `efl` or `bfl` |
| T203 | `efl` differs from the checker's trace of the published prescription by more than 0.5% of the traced EFL |
| T204 | `bfl` likewise (the same tolerance, in mm) |
| T205 | no `workbench.js`, or it did not build |
| T206 | no part of the glue is of the package's Dialect |
| T207 | the glue's page tree has no tabs holding two views of the package |
| T208 | the glue's page tree has no split |
| T209 | the glue's page tree places no Controls panel (the generated `controls` view, or a panel view of the package) |
| T210 | the package holds no JSON data file with the glass codes the two prescriptions use |
| T211 | the glass catalog is not read from the data file: scaling its numbers changed neither `efl` nor `bfl` |
| T212 | the UI declares fewer than two render views |
| T213 | the UI declares no Grip, or no view is handed an enabled one |
| T214 | dragging each Grip in its view changed neither the EFL nor what the views are handed |
| T215 | no view besides the cross-section draws an x/y chart: too few points, no svg, or no second view |
| T216 | the chart has no axes or no labels |
| T217 | the chart does not change when a Grip is dragged or a Control is played |
| T218 | the example's Program declares no param named `sensor` |
| T219 | setting `sensor` changed neither the EFL nor what the views are handed |
| T220 | no Control changed what the views are handed when played |
| T221 | a module reaches the network or uses a Node built-in |
| T222 | the kit's generated fuzzer found a failure; the message is `formatFailure`'s, with the seed and the shortest prefix |
| T223 | the two lenses' charts are the same markup, so the chart is not computed from the lens |

The T2xx range is this harness's: the frozen trial's T1xx numbers are not reused (T105 to T113, T115 to T118 there mean other things). A chart is: an `<svg>`; one `polyline` or `path` of at least 8 coordinate pairs, or at least 8 `circle`s; at least 2 axis-like elements besides the data (`line`, `rect`, a further `polyline` or `path`); at least 3 `text` elements with something in them (`chart.js`'s `CHART_MIN_POINTS`, `CHART_MIN_AXES`, `CHART_MIN_LABELS`). The cross-section is the view a Grip is handed in; the chart is the other view that draws the most points. "Changed what the views are handed" is the state, each placed view's reads and Grips, against a page nobody played at the same instant, as in the frozen trial. T211 scales every number in every `.json` file of the package by 1.04 (`mutate.js`), rehashes the manifest, and plays `examples/double-gauss.js` on the copy: a runtime that reads the catalog from the file gives another EFL or BFL, or fails to run (also a read); a table copied into a module gives the same. T221 is a text scan with comments blanked (`scan.js`): a tripwire, not a sandbox.

**What the checker does not see:** that a Grip targets a radius, that the rays reach the image plane, that the chart is the right chart, that the page is legible, and that the stop is where the prescription puts it. Those are read by hand, from the hand-in and a screenshot of the page (serve the repository root with `node scripts/serve/serve.js`, [its README](../serve/README.md), and open the page host with `?workbench=` the leg's glue, as the frozen trial's README does).

## The prescriptions and glasses (`data/`)

Copied from `scripts/lens-trial/data/` (the frozen trial's README, "The prescriptions and glasses", says what each number is and what is derived): `double-gauss.json` (US 1,786,916, Example 2: EFL 99.913, BFL 65.329 traced), `sonnar.json` (US 1,998,704, Example I: EFL 100.030, BFL 48.366 traced), `glasses.json` (each patent's own table, by six-digit glass code). `checker/paraxial.js` is the independent y-nu tracer; `test/paraxial.test.js` pins it. A flat surface is `"radius": null` in these files; a Grammar has to say it some other way (the reference leg writes 0).

## Traps

- **A leg's checker run is 0.5 s on the reference** → the whole of `npm test`'s share of this folder is about 4 s (about 20 checker runs). Keep new variants to one `check()` each, and `fuzzSteps: 0` in them (the reference test fuzzes 30, the CLI test sets `LENS_BENCH_FUZZ=0`). (confirmed 2026-12-01)
- **A glue that shows a bare part is docked if the package's UI layout is** → the page tree expands a part's own `layout`, so T207 to T209 read the composed tree, not the glue's text; the broken test shows one view alone. (confirmed 2026-12-01)
- **A leg's docs name `examples/lens` and "a wide cross-section (Lens Bench)"** → `kit/page/host/README.md` (given, since API.md sends an author to it) says so in prose; no worked file is given and the link dangles, but it is a hint at the answer. Reword that page before a rung's legs count as blind. (confirmed 2026-12-01)
- **API.md's link to the view contract draft is left dangling on purpose** → the draft discusses Lens Bench designs; R1 tells a leg a link outside `docs/` is not there. (confirmed 2026-12-01)
- **A node:test file in a folder named `test` runs, helpers included** → `fixtures/variants.js` lives beside `fixtures/ref/`, not in `test/`. (confirmed 2026-12-01)
