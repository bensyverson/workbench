# Handoff: families wire and run, `wb run` plays a workbench, and an edit is judged on a settled run

*2026-11-29, end of session 20 (main thread, implementers and reviewers on Sonnet). Picks up after [the previous handoff](2026-11-29-handoff-stage-2-define-deletion-closed.md). This session's commits are `4577588..372f741`, plus this file's.*

## Needs Ben's eyes

Nothing is waiting. Ben answered every open design question this session ("Yes to all recommendations"), ruled the judge's repair after row P7, and ruled the lab draft's four questions. Integrator decisions, each open to overruling:

- The lab library is `kit/wb/`, not the draft's `kit/lab/`.
- N002 and N018 refuse the whole step and stop the part, as past any port's max. Passed over: dropping only the bad member's records; pick it if one member must never stop the others.
- A `to` record is filled as the step ends, not at delivery. A wire from a `declared` output orders nothing.
- The judge landed as one behavior change after a moves-only split, not one change per draft recommendation.

## What landed

- Families: wiring and running (`a006144`, fixes `cb43150`). A file of several Programs loads on the page and edits write into held calls (`c93a0e8`, `7eeaf93`).
- The matcher measures each argument and keeps only depth counts (`5257f4e`, `b376f9a`).
- `wb run <glue>`: `node scripts/wb/wb.js run <glue>.js` (`a02fada`).
- The judge: scheduler split (`6895e5c`), then settle, fork, and `inputNow` asking before it moves (`372f741`).
- Docs and messages from the piano roll legs (`e1cac1d`); lost `defineUI` coverage restored (`d0b176c`).
- The [lab draft](2026-11-29-lab-api-and-cli-draft.md), ruled, its build filed under `JOTT1f`.

## Review

- **Unreviewed, review first next session:** `372f741` (fail-closed runtime: C1 to C5 in the judging draft) with `6895e5c` (moves), then `a02fada` (before `1tWNzK` builds on it).
- Reviewed by a fresh agent: last session's unreviewed commits (nothing serious), `a006144`, `c93a0e8`, `5257f4e`. `b376f9a` had a fresh verifier, which found it incomplete (`rTCZhf`).
- Read by the integrator only: the review fixes `cb43150` and `7eeaf93`.

## Next, in this order

1. The reviews above.
2. `EtATgS`: write-back can rewrite the wrong literal (it never checks which file a call was made in). Older than this session; the worst open defect.
3. `1tWNzK` (member, file, line, fix on run diagnostics), then mention `wb` in `kit/START.md` and `kit/API.md`.
4. `6fLk0v`, the stage 2 dogfood, with `wb run` as the legs' check. Read `nUxZkw` first: on the page a holder takes Programs only of its own package until stage 3.
5. `3agJf5` (the judge's load-time cost, and stop building future-stamped edits).

## Issues filed this session

`lzkmOJ`, `YJ2Yau`, `D2DeV2`, `Zu4SlP`, `JmVtOr` (a reorder leaves declared outputs stale; needs a decision), `ArRK1e` and `crTHbJ` and `rTCZhf` (matcher), `nUxZkw`, `EtATgS`, `w04fKx`, `EWZCld` (replay does not compare params).

## Prerelease and suite

`npm run test:prerelease` at `372f741`: 41 tests, 41 pass, 87 s. `npm test` there: 4,246 pass, 0 fail, 21 skipped, 24 s (35 s while agents ran).

## Loose ends

- `wb` was not tried on a published page; `npm link` was not run.
- The page changes of `c93a0e8` were not tried in a real browser.
- All worktrees are removed.
