# Camera trial: a new application glued from two languages

The reduced Virtual Camera leg's harness (leaf `SqEvWV`, for the view contract's dogfood, leaf `AQdd7m`; [the view contract draft](../../project/2026-11-29-view-contract-draft.md), "The dogfood"). One blind `claude -p` agent is given a finished, frozen Lens Bench package and builds a second package of its own (a scene and a camera) and the glue between them: the lens leaves the Lens package as data on a typed wire, the camera traces the scene through it on the CPU to a film image, both packages' views sit on one page, and a radius changed in the lens changes the film. It is the stage's proof (Ben, 2026-11-29: "an end-to-end working workbench environment which proves we can easily glue DSLs together to create new applications") and the dogfood's non-game leg. The leg measures the kit, not the agent. Modeled on [scripts/lens-trial](../lens-trial/README.md): the same run.sh guards, brief shape, exit codes and record layout.

**No leg has run yet.** This is the harness; the main thread runs the legs.

## What is here

| Path | What |
|---|---|
| `lens/lensbench/` | the frozen Lens package: the Lens Bench trial's Sonnet hand-in of 2026-11-29 plus a `lens` value output ([lens/README.md](lens/README.md) has the diff and the port's meaning). A leg gets a copy and may not edit it |
| `brief.md`, `run.sh` | the brief and launcher: `run.sh <dir> <model>`, `<dir>` fresh, absolute, outside the repository and `~/.claude` (use `/private/tmp/AQdd7m-camera-<tier>`). It copies `task.md`, `rules.md`, `checks.json`, the frozen package as `lensbench/`, and the kit's documentation into `docs/`, laid out as in the repository (`kit/START.md`, `kit/API.md`, `kit/docs/*.md`, the READMEs of define, seam, draw, package, compose, run, page and page/host, `kit/define/codes.js`, the package format draft and the controls draft); writes `check.sh` and `hash.sh`; caps the leg's spend with `--max-budget-usd` (`CAMERA_BUDGET`, default 15); writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` and `wall.txt`. `CAMERA_SETUP_ONLY=1` sets the folder up and starts no agent |
| `docs/task.md`, `docs/rules.md` | the task (Ben's Virtual Camera sketch quoted and reduced, what the leg is given, what it builds, the `film` output, the glue and the page, the check glues, what the checker does) and the rules (R1 to R8; R7 is REPORT.md's twelve sections). Neither holds a line of kit code: the kit's documentation teaches the syntax, the views included |
| `data/checks.json` | the three check scenes, the film, the lens they use and the radius edit; a leg gets it as `checks.json`, and the checker reads the same file |
| `check.js`, `checker/` | `node scripts/camera-trial/check.js <leg dir>`, with `CAMERA_TRIAL_LOG` appending one JSON line per run (its `measured` holds each check's wire, lens, film statistics and the trace's). Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log), 4 the folder is missing. `checker/leg.js` is the check, `checker/trace.js` the independent tracer; the page in Node is the Lens Bench trial's `checker/env.js` |
| `fixtures/leg/` | the checker's reference leg: `camera/`, a package of about 170 lines (point lights and discs, a film, a `lens` value input, an exposure in `expose.js`), the three check glues and a `workbench.js`. Written by the harness's builder to test the checker, never a leg's input. It has no view: the checker reads none. Excluded from `tsconfig.json`, and outside `test/` |
| `test/trace.test.js` | the tracer against closed forms: a thick singlet's back focal length, Snell's law at a flat surface, where a point's image lands (Gauss's equation between the principal planes), a defocused point's geometric blur, a disc's image, the film statistics |
| `test/check.test.js` | the reference leg checks clean, and each T code fires on a copy of it with one thing wrong; the CLI's exit codes and log |
| `test/setup.test.js` | the frozen package still passes the Lens Bench trial's checker and its `lens` output is the published Double Gauss; `run.sh`'s folder; the task and rules name what the checker reads |

Metrics, the saved reply and the record of a leg are the Lens Bench trial's tools: `node scripts/lens-trial/metrics.js <leg dir>`, `node scripts/lens-trial/reply.js <record dir>`, `node scripts/draw-trial/record.js <leg dir> scripts/camera-trial/runs/<date>-<tier>` (`scripts/camera-trial/runs` is already excluded from `tsconfig.json`).

## What the harness found: a lens crosses a wire with today's seams

Building the reference leg answered the leaf's open question before any leg ran. **Yes: a bounded list of surface records leaves the frozen package's state as a value output and arrives in another package's runtime, with no change to the kit.** Reproduce with `node --test scripts/camera-trial/test/check.test.js` (the reference leg), or `node scripts/camera-trial/check.js <a folder holding fixtures/leg's files and lens/lensbench>`.

- **The producer.** `ports.out.lens: { seam: "list<{ radius: f64@mm, thickness: f64@mm, index: f64, semi: f64@mm, stop: bool }, 24>", from: "prescription" }` over a state `list(struct({ … }), 24)` passes kit/define's pairing (D027) and every example builds.
- **The consumer.** A value input with the same seam and `required: true` (or `default: []`; both build) reads in the runtime's `step` as `inputs.lens`, an array of plain records. No `type:` was needed.
- **The wire.** `.wire(<lens>.out.lens, <camera>.in.<input>)` plans three quantity conversions (`[].radius`, `[].thickness`, `[].semi`, lensbench.mm to the camera's frame). **The glue must relate the two packages' millimeters**: without `.frame(<lens>.frame.mm, <camera>.frame.<frame>, { scale: 1, offset: 0 })` each field is S251, "the field '[].radius' is a quantity in lensbench.mm; lens takes a quantity in camera.mm, and no frame path joins them", with the fix printed. That is the seams working as ruled (frames never unify by name), and it is the one line of glue a leg must find.
- **A changed radius arrives.** A rebuild of the lens part with `surface#0:0` overridden (what a Grip's drag logs) changes the `lens` output, and the camera's next step reads the new list: the film follows (`test/check.test.js`, the reference leg's `edit`).
- **The trap: two demand parts never start.** The frozen package's clock is `{ demand: true }`. A camera on a demand clock beside it does not step until a person's first input: kit/run says so ("A run of demand parts has no instant until its first such input: a part steps first there, not at 0"), and the film stays as `init` left it, which cannot see the lens (`init`'s ctx has no inputs). The reference camera therefore ticks (1/10 s) and exposes only when `inputs.$rev.<input>` changes. The checker's T208 names this. Whether a leg finds it from the documentation is something the legs measure; **it is the most likely place a gluing leg loses time**, and a candidate for a kit change (a demand part wired to a value output could step once at 0).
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

**The trace and the tolerance.** For each check the checker reads the lens from the lens part's own `lens` output (the frozen package is trusted, and verified unedited first), traces the scene `checks.json` describes through it (`checker/trace.js`: exact rays in three dimensions, an 81 by 81 grid of rays over the front opening per source point, a disc as a grid of points), rasters them onto the check's 48 by 32 film, and compares statistics computed the same way from both films: the center of light and the RMS radius about it. The films are never compared cell by cell, and the scale is free, so a leg's sampling and its units are its own. The three scenes at f/2.8 (`node scripts/camera-trial/check.js` on the reference leg prints them as notes): a point at 10 m lands in one cell row (blur 0.36 mm, which is the 0.75 mm cell's own width); a point at 0.7 m is out of focus (blur 1.59 mm); a 250 mm disc at 4 m images 4.43 mm wide. The radius edit (the first surface, 83.6 to 60 mm) takes the sharp point's blur from 0.36 to 3.68 mm. The reference camera, whose rays are a sunflower of 1500 and whose surface math is written another way, agrees with the trace within 0.06 mm on every figure.

**The radius edit** is made as the page makes a Grip's: the lens part is rebuilt with the argument overridden (`loaded.rebuild(<part>, <params>, { args: { "<part>.surface#<n>:0": <radius> } })`) and the record logged as a `rebuild` input (`run.inputNow`). That is the session's own path for a custom element's `wb-edit` (kit/page/host/session.js), taken here directly because the session's element route edits only the shown part.

## Read by hand

The checker cannot see a page, and some rules are not a program's to judge. A reviewer reads, from the hand-in, REPORT.md and a screenshot:

- **Two packages' views on one page** (the bar): the lens's view and the leg's film view, placed by `workbench.js`. Play it as below.
- **A radius dragged in the lens's view changes the film image on the page.** The checker proves the data path (T211, T212); the page proves the view follows.
- **The trace is real** (R5): rays refracted at every surface. A single ideal lens of the same focal length may pass T209 and T210 on these three scenes (not tested); read the leg's trace.
- **No lens numbers in the leg's package** (R4), and no read of a Lens Program: T201, T202 and the kit's own import check (K007) catch the mechanical cases only.
- **What the element holds that belongs in state** (the draft's question; REPORT.md's section 4).

## Before the legs run

Two things this leaf could not do, both waiting on the view prototype (another agent's, in kit/define, kit/compose and kit/page/host):

1. **The frozen package's view is a Draw stage** (`stage: { draw: "view" }`), as handed in. If the prototype's page places only declared views, the frozen package needs one (a `views` entry and an element module) before it is copied to a leg, and `lens/README.md`'s diff grows by it. If the page can place a Draw stage beside a view, nothing changes.
2. **The docs a leg gets** are listed in `run.sh`. When the prototype's author documentation lands, check that every page `kit/API.md` sends an author to for views is in that list, and add a T code for what a program can then check (that the leg's UI declares a view, and that `workbench.js` places a view of each package).

## Running the trial

Sandbox off (`claude` reads `~/.claude`), the legs one after the other, Sonnet first:

```sh
scripts/camera-trial/run.sh /private/tmp/AQdd7m-camera-sonnet sonnet
CAMERA_BUDGET=8 scripts/camera-trial/run.sh /private/tmp/AQdd7m-camera-haiku haiku
```

Then record each leg (`node scripts/draw-trial/record.js <leg dir> scripts/camera-trial/runs/<date>-<tier>` copies both package folders, `workbench.js`, REPORT.md, the log and the gzipped transcript; **copy `checks/` and `wall.txt` yourself**, since record.js knows neither, and save `node scripts/lens-trial/metrics.js <leg dir>`'s output as `metrics.json`), save its closing reply (`node scripts/lens-trial/reply.js <record dir>`), run the checker on the frozen copy with `CAMERA_TRIAL_LOG` pointing at its `log.jsonl` (so each log ends with the integrator's recheck), and play it on the page: serve the repository root (`node scripts/serve/serve.js`, [its README](../serve/README.md)) and open `/kit/page/host/index.html?workbench=/scripts/camera-trial/runs/<date>-<tier>/workbench.js` with sleepy at a 2400×1400 viewport. The page finds a glue's packages in the folders beside it named by its imports (kit/page/host's README), which is how a record is laid out. This harness has played the reference leg only in Node (the host's loader and session), never in a browser.
