# Camera trial: a new application glued from two languages

> **Frozen 2026-11-30** (leaf `KqqQ6G`): the page's host loads a workbench file (`kit/workbench`) and no `compose()` glue, and a preset refuses an example whose Program's name is not an identifier (`double-gauss`). Both legs have run, and what a leg is taught and checked on is the glue. Its records (`runs/`) are untouched.
>
> - **Last commit at which its tests passed:** `05e993b`. To run it again, or to recheck a record: `git checkout 05e993b`, then `npm test` (or `node --test scripts/camera-trial/test/*.test.js`).
> - **Removed:** `test/check.test.js` and `test/setup.test.js` (each runs the live kit). `test/trace.test.js` and `test/wavelength.test.js`, which import only the checker's own tracer, stay.
> - The checker, `run.sh`, the briefs, docs and fixtures are left as they were, untested. The text below describes the harness as it was.

The reduced Virtual Camera leg's harness (leaf `SqEvWV`, for the view contract's dogfood, leaf `AQdd7m`; [the view contract draft](../../project/2026-11-29-view-contract-draft.md), "The dogfood"). One blind `claude -p` agent is given a finished, frozen Lens Bench package and builds a second package of its own (a scene and a camera) and the glue between them: the lens leaves the Lens package as data on a typed wire, the camera traces the scene through it on the CPU to a film image, each source at its own wavelength, both packages' views sit on one page, and a radius changed in the lens changes the film. It is the stage's proof (Ben, 2026-11-29: "an end-to-end working workbench environment which proves we can easily glue DSLs together to create new applications") and the dogfood's non-game leg. The leg measures the kit, not the agent. Modeled on [scripts/lens-trial](../lens-trial/README.md): the same run.sh guards, brief shape, exit codes and record layout.

**No leg has run yet.** This is the harness; the main thread runs the legs.

## What is here

| Path | What |
|---|---|
| `lens/lensbench/` | the frozen Lens package: the Lens Bench trial's Sonnet hand-in of 2026-11-29 plus a `lens` value output (each surface with its index and its Abbe number), and with a declared web view of the cross-section in place of its Draw stage ([lens/README.md](lens/README.md) has the diff, the port's meaning and the view). A leg gets a copy and may not edit it. Its view is the one worked view a camera leg sees |
| `brief.md`, `run.sh` | the brief and launcher: `run.sh <dir> <model>`, `<dir>` fresh, absolute, outside the repository and `~/.claude` (use `/private/tmp/AQdd7m-camera-<tier>`). It copies `task.md`, `rules.md`, `checks.json`, the frozen package as `lensbench/`, and the kit's documentation into `docs/`, laid out as in the repository (`kit/START.md`, `kit/API.md`, `kit/docs/*.md`, the READMEs of define, seam, package, compose, run, page and page/host, `kit/define/codes.js`, the package format draft, the controls draft and the view contract draft: every page `kit/API.md`'s Views section links, which `test/setup.test.js` holds it to); writes `check.sh` and `hash.sh`; caps the leg's spend with `--max-budget-usd` (`CAMERA_BUDGET`, default 15); writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` and `wall.txt`. `CAMERA_SETUP_ONLY=1` sets the folder up and starts no agent |
| `docs/task.md`, `docs/rules.md` | the task (Ben's Virtual Camera sketch quoted and reduced, what the leg is given, what it builds, the one formula for a glass's index at a wavelength, the `film` output, the glue and the page, the check glues, what the checker does) and the rules (R1 to R8; R7 is REPORT.md's twelve sections). Neither holds a line of kit code: the kit's documentation teaches the syntax, the views included |
| `data/checks.json` | the three check scenes (each source at the d line), the film, the lens they use and the radius edit; and the chromatic pair, one point at 430 nm and at 680 nm through a single uncorrected lens given surface by surface, with a film of its own. A leg gets it as `checks.json`, and the checker reads the same file |
| `check.js`, `checker/` | `node scripts/camera-trial/check.js <leg dir>`, with `CAMERA_TRIAL_LOG` appending one JSON line per run (its `measured` holds each check's wire, lens, film statistics and the trace's). Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log), 4 the folder is missing. `checker/leg.js` is the check, `checker/trace.js` the independent tracer (with `indexAt`, the task's formula, and `atWavelength`); the page in Node is the Lens Bench trial's `checker/env.js` |
| `fixtures/leg/` | the checker's reference leg: `camera/`, a package of about 250 lines (point lights and discs, each with a wavelength; a film; a `lens` value input; an exposure in `expose.js` that follows the task's formula; and since leaf `twJXv2` a declared film view, `camera-film.js`, which colors each cell from the state's own red, green and blue lists), the five check glues and a `workbench.js` that places the lens's view beside the film's. Written by the harness's builder to test the checker, never a leg's input. Excluded from `tsconfig.json`, and outside `test/` |
| `test/trace.test.js` | the tracer against closed forms: a thick singlet's back focal length, Snell's law at a flat surface, where a point's image lands (Gauss's equation between the principal planes), a defocused point's geometric blur, a disc's image, the film statistics |
| `test/check.test.js` | the reference leg checks clean, and each T code fires on a copy of it with one thing wrong (a camera that ignores wavelength is T217); a view's read that does not lower is listed; the CLI's exit codes and log |
| `test/wavelength.test.js` | the formula's terms as numbers, and a singlet's focus moving by about f / vd between the F and C lines |
| `test/setup.test.js` | the frozen package passes the Lens Bench trial's checker in view mode, its `lens` output is the published Double Gauss with each glass's Abbe number, and its view is handed the state's geometry and a Grip per curved surface; `run.sh`'s folder and its docs; the task and rules name what the checker reads, the formula included |

Metrics, the saved reply and the record of a leg are the Lens Bench trial's tools: `node scripts/lens-trial/metrics.js <leg dir>`, `node scripts/lens-trial/reply.js <record dir>`, `node scripts/draw-trial/record.js <leg dir> scripts/camera-trial/runs/<date>-<tier>` (`scripts/camera-trial/runs` is already excluded from `tsconfig.json`).

## What the harness found: a lens crosses a wire with today's seams

Building the reference leg answered the leaf's open question before any leg ran. **Yes: a bounded list of surface records leaves the frozen package's state as a value output and arrives in another package's runtime, with no change to the kit.** Reproduce with `node --test scripts/camera-trial/test/check.test.js` (the reference leg), or `node scripts/camera-trial/check.js <a folder holding fixtures/leg's files and lens/lensbench>`.

- **The producer.** `ports.out.lens: { seam: "list<{ radius: f64@mm, thickness: f64@mm, index: f64, semi: f64@mm, stop: bool }, 24>", from: "prescription" }` over a state `list(struct({ … }), 24)` passes kit/define's pairing (D027) and every example builds.
- **The consumer.** A value input with the same seam and `required: true` (or `default: []`; both build) reads in the runtime's `step` as `inputs.lens`, an array of plain records. No `type:` was needed.
- **The wire.** `.wire(<lens>.out.lens, <camera>.in.<input>)` plans three quantity conversions (`[].radius`, `[].thickness`, `[].semi`, lensbench.mm to the camera's frame). **The glue must relate the two packages' millimeters**: without `.frame(<lens>.frame.mm, <camera>.frame.<frame>, { scale: 1, offset: 0 })` each field is S251, "the field '[].radius' is a quantity in lensbench.mm; lens takes a quantity in camera.mm, and no frame path joins them", with the fix printed. That is the seams working as ruled (frames never unify by name), and it is the one line of glue a leg must find.
- **A changed radius arrives.** A rebuild of the lens part with `surface#0:0` overridden (what a Grip's drag logs) changes the `lens` output, and the camera's next step reads the new list: the film follows (`test/check.test.js`, the reference leg's `edit`).
- **The trap: two demand parts never start.** The frozen package's clock is `{ demand: true }`. A camera on a demand clock beside it does not step until a person's first input: kit/run says so ("A run of demand parts has no instant until its first such input: a part steps first there, not at 0"), and the film stays as `init` left it, which cannot see the lens (`init`'s ctx has no inputs). The reference camera therefore ticks (1/10 s) and exposes only when `inputs.$rev.<input>` changes. The checker's T208 names this. Whether a leg finds it from the documentation is something the legs measure; **it is the most likely place a gluing leg loses time**, and a candidate for a kit change (a demand part wired to a value output could step once at 0).
  > **Corrected 2026-11-29 (issue `EVZck1`), after both legs had run:** the trap is gone from the kit. A run whose parts are all on demand now makes one instant at 0, so a camera on a demand clock beside the lens is exposed at its first frame and again when the lens changes (film total 1.976e-6, then 1.717e-6 after a radius goes from 83.6 to 60: the same figures as the ticking reference). The reference camera still ticks, as the legs met it; T208 stays as the check for a film left dark, and its fix line no longer blames the clock. The quoted kit/run sentence is retired there.
- **Where the lens data had to come from.** The hand-in's state held the glass by name; the port needed the index, which the runtime had in hand and the state did not (the glass table is a JS module; an output lambda that looked glasses up was not tried). So the frozen package's state grew a field. A package not written to be glued to may keep its numbers in a shape a seam cannot offer without a runtime change: that was the leaf's stated risk, and it cost one state field and one line here.

Not probed: a `list` of records nested in a record; a list longer than 24; the cost of a 4096-number list in state at a frame clock (the reference's 1536-cell film at a 1/10 s tick, exposed only on a change, shows no diagnostic).

## The checks

`lensbench/` is compared with `lens/lensbench/` file by file; the leg's own package is loaded as the page loads it (kit/page/host's `loadOnePackage`: K codes), its examples built and its manifest tests run. Each glue `checks.json` names is loaded with both packages (`loadWorkbench`: S and LOAD codes) and played one second on a host session; then `workbench.js`, two seconds. Every error-severity diagnostic of the kit or the page fails the leg. The trial's own codes:

| Code | When |
|---|---|
| T200 | the folder holds no `lensbench/`, or not exactly one other package folder |
| T201 | a file of `lensbench/` was changed, added or removed (the leg is then not loaded or played) |
| T202 | a file of the leg's package is a byte-for-byte copy of a frozen package's file |
| T203 | a check glue is missing, or did not build with no diagnostic of its own |
| T204 | a check glue does not compose exactly one part of `lensbench` and one of the leg's package |
| T205 | no wire carries the lens part's `lens` output into an input of the camera part |
| T206 | the check's lens is not the prescribed one (its `efl` or its stop's opening differs by 0.01 mm or more) |
| T207 | the camera part has no value output named `film` holding `cols × rows` finite numbers of at least 0 |
| T208 | the film is all zeros after one second |
| T209 | the film's center of light is more than 0.5 mm from the trace's |
| T210 | the film's RMS blur radius differs from the trace's by more than 20%, or 0.4 mm if that is more |
| T211 | after the radius edit, the film is value for value what it was |
| T212 | after the radius edit, the film does not match the trace of the changed lens (center or blur, the same tolerances) |
| T213 | no `workbench.js`, or it did not build |
| T214 | `workbench.js` has no lens part whose `lens` output is wired into a camera part |
| T215 | `workbench.js`'s camera part offers no `film`, or the film is all zeros after two seconds |
| T216 | `workbench.js`'s layout places no view of the lens part, or none of the camera part (one each) |
| T217 | the chromatic pair's two films are the same value for value: both wavelengths were traced at one index |

A view's read that does not lower for a glue's Program is the kit's own code (U023, an L code), listed by the loader at the leg's UI module (kit/page/host's README, "Loading").

**The trace and the tolerance.** For each check the checker reads the lens from the lens part's own `lens` output (the frozen package is trusted, and verified unedited first), moves each index to the source's wavelength (`atWavelength`), traces the scene `checks.json` describes through it (`checker/trace.js`: exact rays in three dimensions, an 81 by 81 grid of rays over the front opening per source point, a disc as a grid of points), rasters them onto the check's 48 by 32 film, and compares statistics computed the same way from both films: the center of light and the RMS radius about it. The films are never compared cell by cell, and the scale is free, so a leg's sampling and its units are its own. The three scenes at f/2.8 (`node scripts/camera-trial/check.js` on the reference leg prints them as notes): a point at 10 m lands in one cell row (blur 0.36 mm, which is the 0.75 mm cell's own width); a point at 0.7 m is out of focus (blur 1.59 mm); a 250 mm disc at 4 m images 4.43 mm wide. The radius edit (the first surface, 83.6 to 60 mm) takes the sharp point's blur from 0.36 to 3.68 mm. The reference camera, whose rays are a sunflower of 1500 and whose surface math is written another way, agrees with the trace within 0.06 mm on every figure.

**The radius edit** is made as the page makes a Grip's: the lens part is rebuilt with the argument overridden (`loaded.rebuild(<part>, <params>, { args: { "<part>.surface#<n>:0": <radius> } })`) and the record logged as a `rebuild` input (`run.inputNow`). That is the session's own path for a custom element's `wb-edit` (kit/page/host/session.js), taken here directly because the session's element route edits only the shown part.

**Wavelengths and the chromatic pair** (leaf `twJXv2`, part 4; Ben, 2026-11-29: "That's a key element of lens design"). The `lens` port carries each glass's `index` (nd) and `abbe` (vd; 0 for air, meaning no dispersion), and the task states one formula for the index at a wavelength, a two-term Cauchy fit through the d, F and C lines: n(λ) = A + B/λ², B = (nd − 1) / (vd × (1/λF² − 1/λC²)), A = nd − B/λd². The `film` output stays one number per cell, so the statistics above still apply.

**The Double Gauss cannot show it on this film.** It is corrected for color: its paraxial back focus is 65.122 mm at 486.1 nm and 65.412 mm at 656.3 nm (0.29 mm apart), and on the 0.75 mm cells of the check film the sharp point's blur is 0.375 mm at 486.1 nm against 0.326 mm at 656.3 nm at f/2.8, and 0.375 against 0.367 at f/1.4. Over the film distances tried (65.4 to 67 mm) the two differ by 0.05 mm or less, but for one, 66.0 mm at f/2.8, where the blue point falls inside a single cell (0.128 against 0.374, a difference of 0.25 mm that is the grid's, not the lens's). None reaches the 0.4 mm tolerance. So the pair has a lens of its own: a stop and one biconvex element of the densest flint in the frozen package's table (689312, vd 31.2; R ±135 mm, 9 mm thick, f = 99.3 mm) at f/1.6, the film 94.6 mm behind it, a point at (150, 100) mm and 10 m. The checker's trace: **at 430 nm, center (−1.55, −1.05) mm and RMS blur 2.62 mm; at 680 nm, center (−1.54, −1.07) mm and blur 1.34 mm.** The tolerance bands (20% or 0.4 mm) do not meet, 2.10 to 3.14 against 0.94 to 1.74, so no one film passes both checks: a camera that traces at the d line's index gives 1.6 mm for both (the trace at 587.6 nm: 1.615), fails the blue check (T210) and gives the two the same film (T217). The reference camera gives 2.63 and 1.34. Reproduce with `node scripts/camera-trial/check.js <a folder holding fixtures/leg's files and lens/lensbench>`, which prints each as a note; the Double Gauss figures are that tracer's `expose` on `atWavelength` of the lens part's output.

**What the seams made of dispersion.** Nothing refused it: `abbe: f64` beside `index: f64` in the record of the list seam, and both packages build. Three things to know. (1) Neither number has a unit or a meaning a seam can check: `index` is "at 587.6 nm" and `abbe` 0 is "no dispersion" only in the port's note, and the formula that joins them is in the task, not on the wire; a seam cannot say "a function of wavelength". (2) A consumer whose record lacks a field the producer sends still wires with no diagnostic: the reference camera's input had no `abbe` when the port gained it, and every check built and ran (with the d-line index for every color). So a leg that forgets `abbe` in its input's seam hears nothing from the kit; T217 is what catches it. (3) A lens as a function of wavelength would be the honest type, and a record of fit coefficients is what a wire can carry today.

## Read by hand

The checker cannot see a page, and some rules are not a program's to judge. A reviewer reads, from the hand-in, REPORT.md and a screenshot:

- **Two packages' views on one page** (the bar): the lens's view and the leg's film view, placed by `workbench.js` (T216 checks the layout places one of each; that each draws is read from the page). Play it as below.
- **The film's color**: a cell lit by a blue source looks blue, one lit by a red source red. The checker reads no color.
- **A radius dragged in the lens's view changes the film image on the page.** The checker proves the data path (T211, T212); the page proves the view follows.
- **The trace is real** (R5): rays refracted at every surface, at the task's formula's index. A single ideal lens of the same focal length may pass T209 and T210 on these three scenes (not tested); read the leg's trace.
- **No lens numbers in the leg's package** (R4), and no read of a Lens Program: T201, T202 and the kit's own import check (K007) catch the mechanical cases only.
- **What the element holds that belongs in state** (the draft's question; REPORT.md's section 4).

## Before the legs run: done (leaf `twJXv2`)

The two things the harness's leaf left, both waiting on the view prototype, are done.

1. **The frozen package has a declared view.** The prototype's page places only declared views, so the package's Draw stage and Draw output are gone and `lensbench-section.js` draws the state's geometry as SVG ([lens/README.md](lens/README.md)). Played in a browser beside the reference camera's film view: `/private/tmp/claude-501/-Users-ben-git-workbench/4c0af21b-8cbf-446f-8baa-b9daaedb0769/scratchpad/twJXv2-lens-view-beside-film-view.png` (the session's scratchpad, so it may not outlive the session: retake it with the command under "Running the trial" on a folder holding `fixtures/leg`'s files and `lens/lensbench`).
2. **The docs a leg gets** hold every page `kit/API.md`'s Views section links (the view contract draft was missing), and T216 checks that `workbench.js` places a view of each part.

## Running the trial

Sandbox off (`claude` reads `~/.claude`), the legs one after the other, Sonnet first:

```sh
scripts/camera-trial/run.sh /private/tmp/AQdd7m-camera-sonnet sonnet
CAMERA_BUDGET=8 scripts/camera-trial/run.sh /private/tmp/AQdd7m-camera-haiku haiku
```

Then record each leg (`node scripts/draw-trial/record.js <leg dir> scripts/camera-trial/runs/<date>-<tier>` copies both package folders, `workbench.js`, REPORT.md, the log and the gzipped transcript; **copy `checks/` and `wall.txt` yourself**, since record.js knows neither, and save `node scripts/lens-trial/metrics.js <leg dir>`'s output as `metrics.json`), save its closing reply (`node scripts/lens-trial/reply.js <record dir>`), run the checker on the frozen copy with `CAMERA_TRIAL_LOG` pointing at its `log.jsonl` (so each log ends with the integrator's recheck), and play it on the page: serve the repository root (`node scripts/serve/serve.js`, [its README](../serve/README.md)) and open `/kit/page/host/index.html?workbench=/scripts/camera-trial/runs/<date>-<tier>/workbench.js` with sleepy at a 2400×1400 viewport. The page finds a glue's packages in the folders beside it named by its imports (kit/page/host's README), which is how a record is laid out. The reference leg has been played in a browser once (leaf `twJXv2`: sleepy at 2400×1400, both views drawn, no diagnostics); a drag in the lens's view was exercised on the element alone (synthetic pointer events: preview, preview, commit, in frame coordinates) and through the session in Node, not by a person's pointer on the composed page.
