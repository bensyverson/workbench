# M4 trial: two Dialects from separate sessions, composed

> **Frozen 2026-11-29** by [the view-is-the-web deletion plan](../../project/2026-11-29-view-is-the-web-deletion-plan.md): this trial's game has a Draw output, a canvas stage and a layer, all being deleted from the kit. Its records (`runs/`, `massaged/`) are untouched.
>
> - **Last commit at which its tests passed:** `de27674a564442762601535e0c4b15dead7d7158` (the whole suite green, 4,013 tests). To run it again: `git checkout de27674a564442762601535e0c4b15dead7d7158`, then `npm test` (or `node --test scripts/m4-trial/test scripts/m4-trial/tests-dogfood/test`).
> - **Removed:** `test/check.test.js` (14), `test/layer.test.js` (17), `tests-dogfood/test/tests-dogfood.test.js` (4), 35 tests in all, and `checker/layer-leg.js` (it called `pageView`). `check.js` lost its `--role layer` and its import of `layer-leg.js`; `run.sh layer` and `layer-docs.js` stay as written, but `run.sh layer` now sets up a leg that `check.js` cannot check. The Trap in kit/compose/README.md that named `test/layer.test.js` went with it.
> - `run.sh` and `docs/` are left as they were. The table below describes the harness as it was.

M4's closing dogfood trial (leaf `IhJ35P`), the M4 pattern as Ben put it on 2026-11-24: "I have a DSL at bensyverson/mydsl and one on disk; use both to do XYZ". A relay of three blind `claude -p` sessions on the real kit, with no stand-ins: a **game author** writes, from scratch, a grid game Dialect package of their own design (a Draw output, a defineUI Draw stage, a PNG data file, the page's pad as an Event input); a **score author**, in a separate session and without seeing the game, writes a score-and-timer Dialect package; a **composer**, given both hand-ins as their authors left them, writes the glue (and a root package to layer the two pictures) for one stated task, a timed game on the workbench page. The findings are in [project/2026-11-26-m4-trial-findings.md](../../project/2026-11-26-m4-trial-findings.md).

Modeled on the draw-list trial ([scripts/draw-trial](../draw-trial/README.md)): the same run.sh guards, brief shape, exit codes and record layout. Unlike it, the documents an agent gets are the kit's own (`kit/START.md`, `kit/API.md` and the pages they point an author to), not a trial packet, and the checker is the workbench page's own loader on the real kit.

## What is here

| Path | What |
|---|---|
| `brief.md`, `run.sh` | the brief and launcher: `run.sh game\|score <dir> <model>`, `run.sh compose <dir> <model> <game-leg> <score-leg>`. `<dir>` must be fresh, absolute, outside the repository and `~/.claude` (use `/private/tmp/IhJ35P-<leg>`). It copies `rules.md`, the role's task as `task.md`, and the kit's documentation into `docs/`, laid out as in the repository so relative links between the copied pages hold (`kit/START.md`, `kit/API.md`, `kit/docs/*.md`, the READMEs of define, seam, draw, package, compose, run and page, `kit/define/codes.js`, and `project/2026-11-25-package-format-draft.md`); writes `check.sh` and `hash.sh` (`scripts/pkg/hash.js`); the game leg also gets `sprites.png`; a compose leg gets the one package folder of each author leg, as that leg left it. `run.sh layer <dir> <model> <game-leg> <score-leg>` is the layer legs' setup (below): a compose leg with `task-layer.md` as its task, its compose README stripped of the answer by `layer-docs.js`, and `check.sh` running `--role layer` |
| `docs/` | `rules.md` (R1–R7: what to read, the hand-ins, imports, no invented API, REPORT.md's sections), `task-game.md`, `task-score.md`, `task-compose.md`, and `task-layer.md` (the layer dogfood's compose task: layering is built in per the draft, no package of the composer's own, read long docs by offset) |
| `run-tests-dogfood.sh`, `tests-dogfood/` | the tests dogfood (leaf `mxxKTa`): `run-tests-dogfood.sh game\|score <dir> <model>` sets up an author leg as `run.sh` does. Its docs are the kit's own (the tests are in them since leaf `ceE4ib`), its task adds `task-tests-<role>.md` (tests required, no harness; required only to try the design, since tests are optional, Ben 2026-11-27), and its `check.sh` runs `tests-dogfood/check.js --role <role> <pkg>`: the author check, which runs the manifest's tests on the real kit (kit/page's `runTests`: K002, K020, K021, H006–H008), plus trial-only T030/T031 (until `ceE4ib` it ran them in a simulator, `sim.js`, a patched kit copy). `mutate.js` runs a package's tests (the folder checker's) against a one-line runtime mutant; `scan.js` lists a leg's commands. Findings: [project/2026-11-27-tests-dogfood-findings.md](../../project/2026-11-27-tests-dogfood-findings.md); records: `runs/2026-11-27-tests/` |
| `make-png.js` | `node scripts/m4-trial/make-png.js <out.png>`: the game leg's sprite sheet, 32 by 16, two 16-by-16 cells (a figure, a gem), the same bytes every time; `fixtures/sprites.png` is its output |
| `layer-docs.js` | `node scripts/m4-trial/layer-docs.js <leg>/docs/kit`: the layer leg's doc set is the kit's own, as it is, minus two subsections: it drops `compose/README.md`'s "The M4 trial's glue, with a layer" and the anchored-edge draft's "The M4 trial's HUD, anchored" from the leg's copy (never the repository's), each up to the next heading, because they hold this task's answer with real names and the panel's offset (leaf `JBkhsf` added the second, which the anchor dogfood reuses). Exits 1 when either subsection is missing. (Before the build it patched draft-era docs; leaf `KYpY7Q` replaced that) |
| `check.js`, `checker/` | `node scripts/m4-trial/check.js <package dir> --role game\|score`, `node scripts/m4-trial/check.js <leg dir> --role compose --given <game package> --given <score package>`, with `M4_TRIAL_LOG` appending one JSON line per run. An author leg runs the package's manifest tests after its examples (kit/page's `runTests`; none is clean: tests are optional) and the log line gains `tests: { run, passed }`. Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log, so a blind leg sees no repository paths), 4 a folder is missing. `checker/env.js` is the page in Node: kit/page/host's loader env (modules from `data:` URLs), a Canvas 2D stub that counts calls, and a `createPage` driven frame by frame at 60 frames a second. `--role layer` (same `--given`) is the layer leg's: `checker/layer-leg.js` loads, builds and plays the folder on the real kit as the compose leg does, with kit/compose's built-in layer, adds the leg's own codes (below), and prints each layer as the kit made it (`note:` lines: its seam, page box and each input's conversion). **Until layer-build** (leaf `pQKgWN`, 2026-11-27) it was a stand-in, `checker/layer-draft.js`, that recorded the draft's calls, judged them by the draft's rules (codes printed `(draft)`), and played the shown layer's bottom producer alone; the layer dogfood's legs were checked by it, and the stand-in is gone |
| `test/layer.test.js` | the layer checker on the recorded game and score hand-ins: kit/compose/README.md's rewrite of the M4 glue checks clean and draws (the layer's list is the level's ops, then the panel's moved by the `.frame` edge), the kit's refusals and the leg's own codes reach the leg, and the three recorded layer legs build and play (`Draw<72>`, `Draw<72>`, `Draw<82>`) |
| `test/check.test.js` | the CLI's exit codes and log, each leg's codes on the draw trial's massaged hand-ins (which load and play, but are not this trial's game, score or composition), run.sh's guards, and the recorded hand-ins (below) checking clean |
| `runs/<date>/{game,score,compose}/` | the recorded legs: hand-in, `REPORT.md` (the leg's own), `REPLY.md` (its closing reply, saved by the integrator), `log.jsonl`, gzipped transcript (`node scripts/draw-trial/record.js <leg-dir> <record-dir>` copies them) |
| `screenshot.png` | the compose leg's hand-in on the workbench page (WebKit, headless, `sleepy shot` with a key-hold script injected) |

`runs/` imports `kit/define` and `kit/compose` by their bare names, so it is excluded from `tsconfig.json` and kept out of `test/` ([the define-trial Traps](../define-trial/README.md#traps)).

## The checks

Every leg is loaded the way the workbench page loads it ([kit/page/host](../../kit/page/host/README.md)'s `load.js`): kit/package's `loadPackage` (K codes), kit/compose's check and build (S codes), kit/run and kit/page (N and H codes). Every K, S, N, H and LOAD diagnostic of error severity fails a leg. The trial's own codes:

| Code | Leg | When |
|---|---|---|
| T002 | author | the manifest lists no example |
| T003 | author | the Dialect has no Draw output |
| T004 | game | the UI has no `stage: { draw }` |
| T005 | game | no image with a PNG data file |
| T006 | game | the UI declares no Control on an Event input (until leaf `aWrZQr`, 2026-11-27: no Event input with exactly the D-pad's seam) |
| T007 | author | no value output |
| T008 | author | no runtime |
| T009 | author | game: no Event output (a pickup); score: no Event input (a scoring event) |
| T010 | author | game: playing each declared Control in turn did not change the picture (until leaf `aWrZQr`: holding ArrowRight 1 s, then ArrowDown 1 s); score: the picture did not change between the first and third second |
| T011 | all | the shown list was empty at a sample |
| T012 | game | no `drawImage` call on the stub canvas |
| T020 | compose | no `workbench.js`, or the composition did not build |
| T021 | compose | no part of the game's, or of the score's, Dialect |
| T022 | compose | `page.out.pad` is not wired to a game part |
| T023 | compose | no wire from a game part to a score part |
| T024 | compose | the shown part does not take both pictures (a Draw output of each wired into it, or is one of them) |
| T025 | compose | the shown picture drew no image |
| T026 | compose | after 30 s of the pad script (right, down, left, up, 3 s each, repeated), the score parts' state equals a run's with no input |
| T027 | compose | a given package is missing or changed (file for file against the author leg's folder) |

An author leg plays each example as a one-part composition and shows the part. The game's has each Control its UI declares on an Event input wired from `page.out.<control>` to the input of its name, as the page wires a part played alone; after a second untouched, the checker plays each Control in turn (`playControls`): a buttons Control on screen, each button held alone for a second (the record the page host's on-screen form sends, so a Control with no keys is played too), and any other kind by each key code it declares, a second each (one with no keys is not played). Until leaf `aWrZQr` it took only an input with the D-pad's seam and held ArrowRight, then ArrowDown, so a game whose own Control named other buttons or keys failed T006 or T010 though it played; the score leg runs 65 s (`M4_TRIAL_SCORE_SECONDS` shortens it, for the tests). An author leg's structural codes do not stop the play, so a leg sees every problem at once; a K012 from `checkExamples` does.

**The layer leg's checks** (leaf `teBNYM`; on the real kit since leaf `pQKgWN`). The kit's own codes, the layer's included (kit/compose/README.md, "Layers": S101, S102, S111, S204, S251, S404 and S401 followed through a layer), then the leg's own: T030 a package folder beside the two given ones (layering is built in); T031, a warning for review, a glue literal equal to a producer's declared or built Draw max, a layer's sum or the bottom frame's extent, or a string holding `Draw<`; T032 the shown thing is not a layer of both pictures; T033 the score's picture is under the game's. T020–T023, T025–T027 and T011 are the compose leg's, on the shown layer's picture. Until leaf `pQKgWN` the checker could not draw a layer and checked the bottom producer's picture alone, so the dogfood's hand-ins were also read by hand against the draft.

## Running the trial

The author legs run in parallel, then the compose leg on their hand-ins (sandbox off: `claude` reads `~/.claude`):

```sh
scripts/m4-trial/run.sh game /private/tmp/IhJ35P-game sonnet
scripts/m4-trial/run.sh score /private/tmp/IhJ35P-score sonnet
scripts/m4-trial/run.sh compose /private/tmp/IhJ35P-compose sonnet /private/tmp/IhJ35P-game /private/tmp/IhJ35P-score
```

**Run 2026-11-26** (Sonnet 5.5 at every leg; $2.55 in all). The game leg (run 1: 27 turns, 188 s, $0.83) never got clean: T006 compared the page pad's seam text with the input's parsed seam, a checker defect, now fixed (kit/seam's `compareSeams` decides) with run 1's hand-in as its regression test; that hand-in checks clean unchanged. The score leg (22 turns, 102 s, $0.56) was clean from its second check. The compose leg, on game run 1 and score as they were left (16 turns, 77 s, $0.54), was clean at its first check: a 30-line `workbench.js` and a 70-line root package, `overlay/`, that layers the two pictures. Game run 2, the allowed rerun on the fixed checker (22 turns, 105 s, $0.62), was clean at its first check. **The massage was 0 lines**: the compose hand-in loads and plays on the workbench page as handed in (`screenshot.png`: a scripted 1.2 s hold of right picks up two gems, and the HUD reads `SCORE 2`). `diff -r` of the composer's `gemgrid/` and `scoretimer/` against the authors' hand-ins is empty (T027 checks it too). Records: `runs/2026-11-26/{game-run1,game-run2,score,compose}/`.

To see it on the page, serve the repository root and open `http://127.0.0.1:8765/kit/page/host/index.html?workbench=/scripts/m4-trial/runs/2026-11-26/compose/workbench.js`.

**The layer dogfood, 2026-11-27** (leaf `teBNYM`; three blind Sonnet 5.5 legs on the layer draft, given the 2026-11-26 game run 1 and score hand-ins as the composer got them; $0.89 in all):

```sh
R=scripts/m4-trial/runs/2026-11-26
scripts/m4-trial/run.sh layer /private/tmp/teBNYM-1 sonnet $R/game-run1 $R/score   # and teBNYM-2, teBNYM-3, in parallel
node scripts/seams-trial/summary.js scripts/m4-trial/runs/2026-11-27-layer/leg1 scripts/m4-trial/runs/2026-11-27-layer/leg2 scripts/m4-trial/runs/2026-11-27-layer/leg3 --skip-last
```

Each leg was clean at its first check (11, 12 and 14 turns; 48, 49 and 69 s; $0.30, $0.26 and $0.33), rated the task 1 of 5, used the `.show(<output>, <output>)` shorthand and wrote no package: **the massage was 0 lines**. What they guessed and what the draft changed are in [project/2026-11-27-layer-dogfood-findings.md](../../project/2026-11-27-layer-dogfood-findings.md). Records: `runs/2026-11-27-layer/leg{1,2,3}/`, each log ending with the integrator's recheck on the fixed checker (hence `--skip-last`).

**The layer rerun, 2026-11-27** (leaf `KYpY7Q`; the compose task on the built-in layer, the real kit's docs unedited but for the compose README's answer subsection, and the real checker; one Sonnet 5.5 leg and one Haiku 5.5 leg, never Opus). `run.sh layer /private/tmp/KYpY7Q-<n> sonnet|haiku $R/game-run1 $R/score`, as above. Both were clean at their first check (Sonnet 16 turns, 49 s, $0.46; Haiku 29 turns, 106 s, $0.05), wrote no package, typed no ceiling, and asked again for an anchored frame edge: [project/2026-11-27-layer-rerun-findings.md](../../project/2026-11-27-layer-rerun-findings.md). Records: `runs/2026-11-27-layer-rerun/{sonnet,haiku}/`, each log ending with the integrator's recheck (hence `--skip-last`). `run.sh` takes leg folders in any form: it once wrote them relative into `check.sh`, which a leg (it runs inside its own folder) could not resolve.

**The anchor dogfood, 2026-11-27** (leaf `wCDTzk`; one Sonnet 5.5 and one Haiku 5.5 panel leg on the anchored-edge draft, and a Haiku paper leg that is not a game; $0.47 in all). The panel legs are `run.sh layer` with `M4_TASK_FILE=<abs path>/scripts/m4-trial/docs/task-layer-anchor.md` (new: `run.sh` copies that file as `task.md` instead of `docs/task-<role>.md`; the file is `task-layer.md` plus a paragraph asking for the draft's anchor). The checker refuses `anchor` (S257, the draft is not built), so the legs were checked by hand. The paper leg's task, reference, rules and brief are in `anchor-dogfood/`. Findings: [project/2026-11-27-anchor-dogfood-findings.md](../../project/2026-11-27-anchor-dogfood-findings.md); records: `runs/2026-11-27/anchor-{layer-sonnet,layer-haiku,paper-haiku,paper-haiku-run1-leaked}/`.

**The tests rerun, 2026-11-27** (leaf `aWrZQr`, the package-tests stage's closing trial; three blind author legs on the real kit after declared Controls, never Opus; $1.60 in all). `run-tests-dogfood.sh game /private/tmp/aWrZQr-game-sonnet sonnet`, `… game /private/tmp/aWrZQr-game-haiku haiku`, `… score /private/tmp/aWrZQr-score-sonnet sonnet`, then `node scripts/seams-trial/summary.js <the three> --skip-last`. First the task was brought up to the kit: `task-game.md` no longer gives the retired pad's seam (the package says how a person steers, pointing at kit/API.md's defineUI and compose's "The page"), `task-tests-game.md` drops "the pad, at least", and the checker plays whatever Controls a package declares (`playControls`, T006 as "no Control on an Event input"; above). During the run T030 was found to fire beside a K011 or K014 while the manifest listed tests that never ran; it now fires only for a manifest that lists none. All three were clean with their tests passing in the checker (game Sonnet `cavern`: 27 turns, 127 s, $0.72, rated 2, 3 of 3 tests, clean at check 2; game Haiku `gridgame`: 42 turns, 232 s, $0.39, rated 3, 5 of 5, clean at check 4; score Sonnet `roundkeeper`: 17 turns, 94 s, $0.49, rated 1, 3 of 3, clean at check 1), none wrote a harness (`tests-dogfood/scan.js`), **the massage was 0 lines**, and 8 of 9 one-line mutants were killed (`tests-dogfood/mutate.js`). Both game legs first wrote a `demand` clock, which never steps a part run alone and says nothing (11 H006s and a T010 each), and neither could read a Control's declaration (the kind table is only in the controls draft, which a leg's docs lack): [project/2026-11-27-tests-rerun-findings.md](../../project/2026-11-27-tests-rerun-findings.md). Records: `runs/2026-11-27-tests-rerun/{game-sonnet,game-haiku,score-sonnet}/`, each log ending with the integrator's recheck (hence `--skip-last`), each `REPLY.md` saved by the integrator.

## Massage for declared Controls (2026-11-27, leaf `FhnOhO`)

[Declared Controls](../../project/2026-11-27-controls-draft.md) retired the kit's own pad (`PAGE_CONTROLS`), defineUI's `inputs` and `emits`, and the manifest's `elements`, and raised `KIT_VERSION` to 0.5. Every fixture and run record a test loads was massaged to the new API; run records no test loads stay as handed in. Sizes are `git diff --numstat` against `b115e90` (lines added / removed); a manifest's count includes its rehash (`node scripts/pkg/hash.js <dir>`).

| File | Size | What |
|---|---|---|
| `runs/*/{game-run1,game-run2,compose,…}/gemgrid/gemgrid.ui.js (9 files), runs/2026-11-27-tests/game-3/gemmaze/gemmaze.ui.js` | +7 / −0 each | the pad the kit used to provide, declared as the package's own buttons Control on its four-direction input (`pad`; `move` in game-run2), with a grid and arrow and WASD keys: these games declared no Control, since the kit gave every page a pad |
| `runs/*/*/wb-package.json (25 manifests)` | +1–2 / −1–2 each | `"kit": "0.5"`, and the gemgrid and gemmaze UIs' rehash |
| `checker/legs.js` | +8 / −5 | the trial's own D-pad seam named in the checker (it read the kit's `page.out.pad.seam`); the game is played through `page.out.<its pad input>`; T022 takes any page wire into the game |
| `checker/layer-leg.js` | +1 / −1 | T022 takes any page wire into the game |
| `checker/env.js` | +2 / −0 | the checker's page is unlocked before it plays (a page whose Controls take keys starts locked) |
| `test/check.test.js` | +6 / −1 | the T006 case also drops the copied maze's pad Control (it would no longer fit the changed input, U016); the T022 case expects the kit's new S120 warning |

The massaged runs are every run a test loads: 2026-11-26 game-run1, game-run2, score, compose; 2026-11-27-layer leg1 to leg3; 2026-11-27-layer-rerun sonnet and haiku; 2026-11-27 anchor-layer-sonnet and -haiku; 2026-11-27-tests game-3, score-1, score-2. The edits were made by `controlsMassage` (scripts/seams-trial/real.js). The size is the finding: every game hand-in relied on the kit's pad and had to gain a 7-line declaration; nothing else in them changed.

## Traps

- **A blind `claude -p` leg that `cat`s a long document reads it back from `~/.claude/.../tool-results`, outside its folder, breaking "read nothing outside"** → tell the leg in its brief to read long documents with the Read tool by offset. (confirmed 2026-11-26)
