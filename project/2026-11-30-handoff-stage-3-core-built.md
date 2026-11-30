# Handoff: replay fixed, `wb` can show a run, and stage 3's core is built

*2026-11-30, session 22 (main thread; implementers, reviewers and verifiers all on Sonnet, at Ben's word). Picks up after [the previous handoff](2026-11-29-handoff-reviews-fixes-and-stage-2-closed.md). This session's commits are `6a78ec8..ecf2800`, plus this file's.*

## Needs Ben's eyes

Open from [the paper dogfood](2026-11-30-workbench-language-dogfood-findings.md), neither blocking:

- **An edge that stretches each axis.** Recommended: add `"stretch"` beside `"fit"`. A blind leg wrote `"fit"` expecting a stretch, and nothing would have told it.
- **A Control on a family member** (one limit per dial). Recommended: not yet.

Still open from session 21, both "not yet": should the glue wire an `each` family in one line; should an Event delay take a length.

Integrator decisions, each open to overruling:

- `page` is refused as a Dialect and package name (D007, K002). Passed over: knowing the built-in page by its object.
- A top-level function that the module reassigns anywhere, or any with a direct `eval` in the file, no longer vouches for a helper (B012). Stricter than before, so that line-1 write-back works. Passed over: a run-time capture with column correction.
- While a held Program is broken, none of the holder's checks run, the workbench's included. Passed over: judging the sound parts, as `compose()` does.
- `wb run --state/--tap` were built before the draft's `check`, `show`, `help`. `check` also plays every package example.
- In the workbench language: a part named like a generated view is S102; a part with no views inside a tree is S405; a workbench as a part is S102; a malformed edge key is B004. A workbench is known by its Grammar, not its Dialect (the draft is corrected).
- No paper rerun after the five page fixes: the built dogfood (`E58Kx2`) runs the same tasks.

## What landed

- **Replay and the judge:** `LFvLbI`, `rORBjT`, `fweVro`, and `Tk4WMZ` (found by the review, older). Replay now applies one stamp's inputs in the live order.
- **`wb`:** `run --state/--tap/--at`, `check`, `show`, `help` (`d2d24a2`, fixes `95b0cd4`).
- **Write-back and `page`:** `MUg1QY`, `INaY4P` (`b295a9f`).
- **Stage 3:** the six paper legs; the check API (`40eb11a`: kit-owned Grammar, `held(ctx)`, a view's `hits`); `kit/workbench` with its page tree (`28e7985`, `ecf2800`). `kit/compose` still stands, and nothing outside tests imports `kit/workbench`.

## Review

All code landed this session had an independent review or a fresh verifier. The review's own quick fixes (`95b0cd4`, `ecf2800`) were read by the integrator only.

## Next, in this order

1. `WuWzxK`: move `kit/run`'s and `kit/define`'s tests and `kit/run`'s imports off `compose()`.
2. `KqqQ6G`: the host loads a workbench file and a preset through `run`. These two can run in parallel. Read the notes on `G6DvDO` and issue `uuskMX` (F) first.
3. `im0eJC` retires `compose()`, then `E58Kx2` dogfoods the built language.
4. `uuskMX` (A) wants a decision before the retire leaf: S301 is lost for a page Control read as a value.

## Issues filed and left open

`dQjMId` (S101 to S116 mean two things), `BRMjlB` (a glue importing a package with no runtime does not load), `OOdtKV`, `bupSTA`, `oXbX71` (`wb` lows), `ENVk6v` (static block `var`), `2dmv0F` (a hand-logged frame breaks replay; recommended: refuse it), `uuskMX` (`kit/workbench` lows). Not built from the `wb` draft: `recipes`, `version`, and the draft's own dogfood of the verb names.

## Prerelease and suite

`npm run test:prerelease` at `ecf2800`: 46 tests, 46 pass, 0 fail, 70 s. `npm test` there: 4,512 pass, 0 fail, 29 skipped, 24 s.

## Loose ends

- All worktrees and their branches are removed.
- `wb` was not tried on a published page. The write-back change was not checked in a browser.
- `kit/API.md` and `kit/START.md` still teach `compose()`; the retire leaf changes them.
