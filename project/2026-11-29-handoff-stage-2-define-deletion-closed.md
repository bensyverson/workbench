# Handoff: stage 2's kit/define half is built and reviewed, and the deletion is closed

*2026-11-29, end of session 19 (main thread and implementers on Sonnet, first reviewers on Opus). Picks up after [the previous handoff](2026-11-29-handoff-deletion-cut-stage-2-begun.md). This session's commits are `4b2546d..1ac276e`, plus this file's.*

## Needs Ben's eyes

1. **Carried, still unanswered:** nine questions in [the stage 3 draft](2026-11-29-workbench-dialect-draft.md), six in [the shared values draft](2026-11-29-shared-values-in-a-match-draft.md), five in [the judging-an-edit draft](2026-11-29-judging-an-edit-draft.md), and the integrator decisions listed in the previous handoff.
2. **The piano roll by hand** ([findings](2026-11-29-piano-roll-leg-findings.md), steps in `scripts/roll-trial/README.md`): drag Sonnet's handle with a real mouse, scroll with a trackpad, try Haiku's range input. The legs were played only in headless WebKit.
3. **A design question the legs raise:** should a drag on something that lives only in the run have a checked way in a `render` view? Without one, one leg used a custom element no check runs, and the other shipped a broken control that passes.
4. **Decisions made this session**, each open to overruling:
   - The first build of a several-Program file judges nothing about `$`; the build that knows the returned Program does. Passed over: judging on the first build and rebuilding on refusal.
   - A `oneOf` whose `handle()` forms differ only in `of` is D011. Passed over: deferring the choice to analysis; pick it if one argument must take a handle from either of two namespaces.
   - `ctx.warn`, not a severity on `ctx.error`.
   - `run` never calls a file's code again to word a message.
   - A frame-tagged `to` member is refused (B022). Passed over: showing it works; pick it when a family must carry frame values.
   - Opus for first reviews, reading "Sonnet implementers" as covering implementers only.

## What landed

- `48e0c57`: the held-Program fixes (`kKo27z`) after a three-way finish of the cut-short review; a fresh verifier found nothing serious.
- `d996e83`: `G30fik`. `4af8281`: `kNNhEd` (port families) and the fix of `d996e83`'s review (a hang: `run` called a file's code again with `$` answering 0).
- `4b2546d`, `c215da3`, `a1bb9e5`, `ad8566a`, `3269380`, `1ac276e`: the deletion's last three leaves, the piano roll harness, both legs and their findings. The view-is-the-web deletion is closed.

## Review

- **Reviewed by a fresh agent:** `5f2922a`, `48e0c57`, `d996e83`, `4af8281`.
- **Unreviewed, review first next session:** `4b2546d`, `c215da3`, `a1bb9e5`, `ad8566a` (the integrator read their production diffs; `ad8566a`'s harness was not read) and `scripts/roll-trial/probe.js` (`1ac276e`, no tests, `@ts-nocheck`). All are retirements or trial tooling.

## Next, in this order

1. **`CXuRtt` then `7tfJ5N`** (wires, then run; one Sonnet agent, `kit/compose` then `kit/run`). Read `CXuRtt`'s two notes first: `compose` throws or misleads on family handles today, with red probes in `kit/define/test/families-review.test.js`. Quote "a run is a pure function of the composed record, the params and the log" and PART_FIELDS.
2. Then `2bYFNq` (the host) and `6fLk0v` (the built-kit dogfood, run by the integrator).
3. `G6DvDO` (the workbench Dialect) can be detailed now that the deletion is closed; it still waits on stage 2 and on Ben's nine questions.

## Issues filed this session

`aNW5sa` and `AR9Y50` (held Programs, leftovers), `sMnirn` (families), `uBmNVF` (`compose` doubles a held part's diagnostic), `t1nUsZ` (a readout's dead `element` key), `sKaZ3u` (docs and messages the legs tripped on), `boKst7` (a hand-in can pass every check and not work).

## Prerelease and suite

`npm run test:prerelease` at `4af8281`: 38 tests, 37 pass, 1 skipped (the known matcher hang), 71 s. Only tests, trial scripts and docs changed after it. `npm test` at `1ac276e`: 4,129 tests, 4,098 pass, 0 fail, 31 skipped (red probes with their issues), 22 s.

## Loose ends

- `kit/define/grammar.js` is still over 900 lines and owed a split.
- `node scripts/judge-cost/measure.js` still throws (noted on `Viagv7`; not touched).
- All worktrees are removed.
