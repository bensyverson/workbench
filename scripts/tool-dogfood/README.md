# Tool dogfood: a blind leg writes a tool package

Blind `claude -p` legs on the built `defineTool` ([kit/API.md](../../kit/API.md#definetool-a-package-that-is-a-tool); the paper legs are at the end of [the tool package draft](../../project/2026-11-30-tool-package-draft.md)). Leaf `rB2mvJ`. **No leg has run yet.** Do the pages teach how a tool is declared, packaged, previewed, imported and placed? The leg is told none of it.

```sh
scripts/tool-dogfood/run.sh "$(mktemp -d)/leg" bench <sonnet | haiku>                          # sandbox off
TOOL_TRIAL_SETUP_ONLY=1 scripts/tool-dogfood/run.sh "$(mktemp -d)/leg" bench <sonnet | haiku>  # set up, start no agent
node scripts/tool-dogfood/record.js <leg dir> <sonnet | haiku>                                 # after a leg run by hand
```

`TOOL_TRIAL_BUDGET` caps a leg's spending (default $15).

## The task, and what a leg is given

`bench` ([task.md](task.md)): a studio (music, no game, not the survey) whose list holds two warnings at a line of its file (two S126: [given/workbench.js](given/workbench.js); the runs recorded before 2026-12-03 saw an S120 too, a code auto-wiring retired). The leg writes a tool package that shows the most serious one in full with the counts and a press that shows its line, imports it and places it.

[setup.js](setup.js) writes `task.md`, [`rules.md`](rules.md), `workbench.js`, the packages `loops`, `transport`, `tone` and `drums` (the [workbench language dogfood](../workbench-language-dogfood/README.md)'s), `docs/kit/` (that packet's pages, and `panel/README.md`, which API.md links for a panel's props), `check.sh` and `hash.sh`. The brief is that packet's built one. `check.sh` runs from `<dir>.kit`, a copy of the kit and its tools. No example, test, project document or reference is in either; a test holds that nothing there declares a tool.

[check.js](check.js) prints `wb check workbench.js`, then for each folder of the leg's with a manifest `wb check <folder>` and `wb preview <folder> <view>` for every view. Its own lines are `(check.sh)`: a given package changed (G001), no package of the leg's (G002), `workbench.js` not importing one (G003), a report heading (G004).

`reference/` is the harness's own solution, never copied to a leg; [prerelease/](prerelease/tool-dogfood.prerelease.js) shows `check.sh` passes it and fails broken ones.

## Records

`runs/<date>-bench-<model>/`: the hand-in (`workbench.js`, the tool package, `REPORT.md`; a given package only if changed), `check.txt`, `log.jsonl` (every run of the check, with the leg's files as they were), `observed.json`, `metrics.json`, `brief.txt`, `REPLY.md`, the transcript.

`observed.json` ([observe.js](observe.js), from the text alone) has `first` (the first check run) and `last`. Per package: `imported` (`named`, `default`, `namespace`, `none`), `placed`, `handedToPart`, the manifest's `entry` keys, `reads`, `acts`, and each view's `panel` and `previews` names; and `givenLinesKept`.

## What could tilt a leg

- **`first` is the first run of `check.sh`**, not the first thing written: a leg may run `wb` itself before it. Read the transcript.
- **A default import is told** only `The requested module '<module>' does not provide an export named 'default'`, which names neither the package nor the form.
- **The check teaches**, as in the built legs: a view with no previews is told W011 and its fix.
- **A pass says little.** No press is made and no page opened, so a wrong `send`, a wrong "most serious" or a view with no room passes. Read the previews, and open the studio on the workbench page.
- **Every warning is a warning at one line.** Errors exist only in the leg's own previews.
- **`claude -p` still reads the user's own `~/.claude/CLAUDE.md`**, as every harness here does.

The findings of the legs of 2026-11-30: [project/2026-11-30-tool-dogfood-findings.md](../../project/2026-11-30-tool-dogfood-findings.md).
