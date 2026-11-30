# Handoff: stage 3 is closed; `compose()` is gone

*2026-11-30, session 23 (main thread; implementers and reviewers all Sonnet, at Ben's word). Picks up after [the previous handoff](2026-11-30-handoff-stage-3-core-built.md). This session's commits are `05e993b..8b3eb50`, plus this file's.*

## Needs Ben's eyes

1. **A package's `required` input stops its own example playing alone** (S113, so a preset or manifest test of it fails). Recommended: let an example run alone with the input unfed, as a warning. Passed over: leaving it and only saying so on the package page (done), which suits if such a package should never be tried alone. [Findings](2026-11-30-built-workbench-language-dogfood-findings.md).
2. **Presets refuse a Program named like a generated view** (`page`, `state`, `text`, `editor`) or with a hyphen (issue `A0zEY7`). Recommended: the preset gives the part a safe name. Passed over: teaching authors the reserved names.
3. **Stage 5** (`a8HRUF`) waits on questions 2 and 3 of [the direction doc](2026-11-29-workbench-in-workbench-direction.md), "Open with Ben".

Still open, each "not yet": a Control on a family member (explained to Ben this session; no ruling); one-line `each` wiring; an Event delay with a length; tab labels. Ruled this session: **add `"stretch"`** (built).

Decisions the integrator made, each open to overruling:

- The test of a user part named `page` was deleted, since the language refuses the name. Passed over: hand-patching a record, which suits if such records had to load.
- `wb-param` and `wb-edit` mark an element, so they work in a stacked view (the draft is corrected).
- Camera, lens, roll, workbench, seams, why, picture-path and feasibility harnesses are frozen rather than moved. Move one only to rerun it.
- `uuskMX` A (S301 lost for a page Control read as a value) was left open through the retirement.

## What landed

- Tests and `kit/run` moved off `compose()` (`f7d2eee`); the host, `wb` and examples load through `run`, with `hits` (`ef57494`, review fix `5ddf87d`).
- `"stretch"` (`e1cc725`).
- `kit/compose` deleted; docs teach the workbench file; record reference in `kit/workbench/record.md` (`cbee99e`, review fix `4b898bd`).
- The built-kit dogfood harness and six legs (`43f666e`, `8b3eb50`).

## Review

All kit code had an independent Sonnet review, except the review fixes themselves (read by the integrator; `5ddf87d` had no fresh verifier). Not reviewed: the dogfood harness (`43f666e`) and the page sentences of `43f666e` and `8b3eb50`.

## Not checked

The new loader in Safari proper, touch, the upload pickers and the "built, not run" state. No workbench was written around the gauge legs' packages. The new `kit/API.md` text and `record.md` were read by legs only as far as their tasks went.

## Next

`job orient` points at `a8HRUF`, which needs item 3. Without it: the open issues from this session, `78lfSX` (stale diagnostics after an Apply that cannot run), `A0zEY7`, `6Kx0gT`, `MWuHx1`, `09sxTq`, `o1Wo9E`, `eIZY93`, `mOJeQR`, `l0Usdc` (source still shown as "glue"), `FR5M4c`, `Sf565S`, `ubawD0`, `jPhc1c`; and the CPU tier decision `wCaxl0`.

## Prerelease and suite

At `8b3eb50`: `npm run test:prerelease` 46 pass of 46, 74 s; `npm test` 4,338 pass, 0 fail, 29 skipped, 15 s.

## Loose ends

All worktrees and branches are removed. The session's commits are pushed.
