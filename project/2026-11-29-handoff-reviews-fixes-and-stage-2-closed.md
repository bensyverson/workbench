# Handoff: the reviews, the write-back and replay findings, run diagnostics, and stage 2 closed

*2026-11-29, end of session 21 (main thread; implementers and reviewers all on Sonnet, at Ben's word). Picks up after [the previous handoff](2026-11-29-handoff-families-run-wb-and-judge.md). This session's commits are `b751c00..b65838f`, plus this file's.*

## Needs Ben's eyes

Two questions from [the built dogfood](2026-11-29-built-holder-dogfood-findings.md), both with "not yet" recommended, and neither blocking:

- Should the glue wire an `each` family in one line, and refuse a member fed by a Program not named like it?
- Should an Event delay take a length?

Integrator decisions, each open to overruling:

- Write-back refuses a call made in another file than the text. Passed over: editing that file, if package code should be editable from the page.
- `wb` reads only a package's listed files, as the page does. Passed over: warning on unlisted files, if authors need to hear of them.
- `wb` follows a listed link only inside the kit repo (a glue in it) or the glue's folder. Passed over: any link (right for a server that follows any), or the glue's folder only.
- File and line of a run diagnostic are found in `kit/wb`, not `kit/run`, which holds no files.
- A user's part named `page` is theirs; only the built-in page part is left out. Passed over: reserving the name.

## What landed

- Reviews of the judge (`1943138`) and `wb run` (`b751c00`), each with fixes.
- `EtATgS` write-back (`0cd8f79`, follow-ups `46a0842`).
- `1tWNzK` run diagnostics with place and fix, N019, `run.stopped`, `wb` in START.md and API.md (`72b125f`, review fixes `59b642d`).
- `6fLk0v`, so stage 2 is closed: six blind legs, all clean (`dd88f56`, `b65838f`).

## Review

- **Unreviewed, review first next session:** `46a0842` (write-back counting across held Programs, import columns: fail-closed) and `dd88f56`'s page-part filter in `kit/page` and `kit/wb`.
- Read by the integrator only: the review fixes `b751c00` and `59b642d`.
- `1943138` had a fresh verifier: sound.

## Next, in this order

1. The review above.
2. `LFvLbI` and `rORBjT`: replay differs from live (older than this session; probes in each issue). The worst open defects. `fweVro` is a third, narrower judge hole.
3. `n7MhDc` (`wb show` first: no dogfood leg could see what a run did).
4. `G6DvDO`: detail stage 3 from the workbench Dialect draft.

## Issues filed this session

`tqx3G8` (fixed), `XUaJpg`, `fweVro`, `TGsy0r`, `u7LcwD`, `JCykxt` (those three fixed), `yReIAA`, `flU8up`, `C5zgiG`, `T1mOXq`, `LFvLbI`, `rORBjT`.

## Prerelease and suite

`npm run test:prerelease` at `b65838f`: 42 tests, 42 pass, 62 s. `npm test` there: 4,313 pass, 0 fail, 23 skipped, 23 s.

## Loose ends

- The write-back change was checked in WebKit by its builder, not in Chrome or Firefox. `wb` was not tried on a published page.
- All worktrees are removed.
