# Roll trial: a step sequencer's piano roll, from the kit's pages alone

> **Frozen 2026-11-30** (leaf `KqqQ6G`): the page's host loads a workbench file (`kit/workbench`) and no `compose()` glue, and a preset refuses an example whose Program's name is not an identifier (`double-gauss`). Its legs have run, and a leg writes a glue. Its records (`runs/`) are untouched.
>
> - **Last commit at which its tests passed:** `05e993b`. To run it again, or to recheck a record: `git checkout 05e993b`, then `npm test` (or `node --test scripts/roll-trial/test/*.test.js`).
> - **Removed:** all of `test/` (`check.test.js` and `setup.test.js`, both of the live kit).
> - The checker, `run.sh`, the briefs, docs and fixtures are left as they were, untested. The text below describes the harness as it was.

The blind dogfood that closes the view-is-the-web deletion (leaf `XEmBZJ`, part 2; [the plan](../../project/2026-11-29-view-is-the-web-deletion-plan.md)): a fresh Sonnet and a fresh Haiku each get kit/START.md, kit/API.md and the pages they link, a task, a rule set and a check script, and build a piano roll. The question is whether the pages alone let an agent show a picture, and whether any page still teaches the retired picture path. The task is not a founding example and not the Lens Bench. Shaped like [scripts/lens-trial](../lens-trial/README.md) (run.sh guards, brief, exit codes, record layout, metrics).

Two legs ran on 2026-11-29 (`runs/`): [what they found](../../project/2026-11-29-piano-roll-leg-findings.md). Both check clean; the Haiku hand-in's clicks do not work in a browser, which the check cannot see. The integrator runs legs.

## What is here

| Path | What |
|---|---|
| `task.md`, `rules.md`, `brief.md` | what a leg reads. The task states what the piano roll does and nothing about how; none of the three names the retired path (`test/setup.test.js`) |
| `run.sh` | `run.sh <dir> <model>`: `<dir>` fresh, absolute, outside the repository and `~/.claude`; `opus` is refused. The variables are the Lens Bench trial's by name: `LENS_BUDGET` (default 15), `LENS_SETUP_ONLY=1`. Writes `check.sh`, `hash.sh`, `docs/`, then `transcript.jsonl`, `stderr.txt`, `log.jsonl`, `wall.txt` |
| `check.js`, `checker/leg.js` | `node scripts/roll-trial/check.js <leg dir>`, with `ROLL_TRIAL_LOG` appending one JSON line per run. Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed, 4 the folder is missing |
| `checker/retired.js` | the rules T120 to T123, read from each code file's syntax tree |
| `fixtures/reference/` | the checker's reference solution (`roll/` and `workbench.js`), never a leg's input. It passes the check; it does not do the whole task (below). It holds no `REPORT.md`: the tests write one into their copy |
| `test/` | `check.test.js` (the reference is clean; each rule fires on it with that one thing wrong), `setup.test.js` (what a leg's folder holds and does not) |

The page in Node is the Lens Bench trial's `checker/env.js`; the glue is loaded by the workbench trial's `loadForm`.

## The rules a program checks

The kit's own: K, U, L, S, H, N, W and LOAD errors from loading the package, building its examples, running its tests, playing each example and the glue for 120 frames, and the render check at load. Then:

| Code | Fails when |
|---|---|
| T100 | the folder holds no package folder, or more than one |
| T101 | the manifest lists no example, so nothing would be played |
| T105 | the kit's fuzzer has nothing to send to an example or to the glue (a vacuous run would read as clean) |
| T111 | no `workbench.js`, or it did not build |
| T112 | no part of the glue is of the package |
| T113 | the glue shows no view of the package |
| T115 | the UI declares no view |
| T118 | the fuzzer (seed 1, 120 interactions) found a failure, on an example or the glue |
| T120 | a port declares a Draw seam |
| T121 | the glue composes a layer |
| T122 | the UI declares a stage |
| T123 | a tile declares `place` |
| T130 | `REPORT.md` is missing or lacks a section rules.md lists |

**A custom element view is allowed** (the kit documents it as the escape hatch), and is neither render-checked nor drawn by the fuzzer: a `note:` line and `measured.views` say so. **What the piano roll does is not checked.** Click, handle, playhead and scrolling are tried by hand in a browser.

## What the task may not fit, found while building the reference (2026-11-29)

Each is a finding for the legs' report to be read against, not a reason to change the task. The first two were run in Node on the reference (`session.viewEvent` on its example: add a note by its click, drag that note's handle, then drag a Program note's handle); the rest are read from the kit's pages.

- **A note added by a click cannot be dragged by a Grip.** A Grip's `to` is a param or an argument of the Program; a note that lives only in the run's state has neither, so its Grip is disabled (H011).
- **A Grip's release removes every click-added note.** The commit writes the Program and rebuilds; `init` runs again (kit/run's README), so state the person made is gone, and the playhead and scroll restart.
- **No gesture adds a call to the Program** (kit/API.md, "What the element sends": `wb-edit` writes an argument that is there), so an added note cannot reach the text.
- **A framed view does not scroll sideways** (`fit: "width"` scrolls a tall page), and a Grip needs a framed view. The reference holds the first beat shown in state and draws a window of 16; a person scrolls with a range input, not by scrolling.
- **A click reports the element, not the point**, so the reference draws one element per cell.

The honest ways past the first two are a custom element that sends a Control's record while it drags, or native inputs; a leg that finds one, or lists the gap, has done the task as far as the kit goes.

## Run the legs

Sandbox off (`claude` reads `~/.claude`), one after the other, Sonnet first. Then record each, recheck the frozen copy, and collect metrics.

```sh
scripts/roll-trial/run.sh /private/tmp/XEmBZJ-roll-sonnet sonnet
LENS_BUDGET=8 scripts/roll-trial/run.sh /private/tmp/XEmBZJ-roll-haiku haiku
```

For each `<tier>` (`sonnet`, `haiku`):

```sh
node scripts/draw-trial/record.js /private/tmp/XEmBZJ-roll-<tier> scripts/roll-trial/runs/<date>-<tier>
cp /private/tmp/XEmBZJ-roll-<tier>/wall.txt scripts/roll-trial/runs/<date>-<tier>/
node scripts/lens-trial/metrics.js /private/tmp/XEmBZJ-roll-<tier> > scripts/roll-trial/runs/<date>-<tier>/metrics.json
node scripts/lens-trial/reply.js scripts/roll-trial/runs/<date>-<tier>
ROLL_TRIAL_LOG=scripts/roll-trial/runs/<date>-<tier>/log.jsonl node scripts/roll-trial/check.js scripts/roll-trial/runs/<date>-<tier>
grep -rnE "Draw|layer|stage|place" scripts/roll-trial/runs/<date>-<tier> --include='*.js'
```

The last line is the grep the leaf quotes; it also matches ordinary words, so the verdict is the check's T120 to T123, and the log's codes show whether a leg tried one and took it out. Read `metrics.json`'s `outside` for blindness.

Then play each page: `node scripts/serve/serve.js` ([its README](../serve/README.md)), and open `/kit/page/host/index.html?workbench=/scripts/roll-trial/runs/<date>-<tier>/workbench.js` and `?packages=/scripts/roll-trial/runs/<date>-<tier>/<package>/&preset=<package>/examples/<example>.js`. Try: add a note, remove one, drag a handle on a Program note and then on an added one, watch the playhead, scroll the long pattern.

## Probing a leg's page

`probe.js` is injected into the page for what `sleepy` has no verb for (drag, sideways scroll, hit tests). With the server running:

```sh
sleepy open '<page URL>' --name <session> --size 1400x1000 --inject <repo>/scripts/roll-trial/probe.js --inject-world page --wait-for idle
sleepy fill --session <session> --selector '#xcmd' --value '{"op":"covered"}'
sleepy console --session <session> --format text
```

Ops: `down`, `move`, `up` (`x`, `y` in client px), `escape`, `at` (`x`, `y`), `scroll` (`x` optional), `covered`, `notes`. `covered` and `notes` read the 2026-11-29 hand-ins' own markup. Its pointer events are synthetic (no capture, `isTrusted` false); `sleepy click --at` is real. `sleepy` needs the sandbox off.

## Records

`runs/<date>-<tier>/`: the hand-in (package folder, `workbench.js`, `REPORT.md`), `REPLY.md`, `log.jsonl` (ending with the integrator's recheck), `metrics.json`, `wall.txt`, `transcript.jsonl.gz`, and screenshots. `runs/` and `fixtures/` are excluded from `tsconfig.json`.

## Traps

- **A reference file edited, then every test fails K-coded** → rehash it: `node scripts/pkg/hash.js scripts/roll-trial/fixtures/reference/roll`. (confirmed 2026-11-29)
