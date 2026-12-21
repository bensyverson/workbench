# Handoff, session 111 (2026-12-21)

Commits `e7820ad6`..`1da9a9d0` and this one, all pushed. Prerelease: `npm run test:prerelease` on `1da9a9d0` **exited 1 on a timeout, with no failing test**: js ok (654 s), doc ok (31 s), rust ok except that `wb-cli`'s group was killed at its 600 s limit with 19 of 20 tests done. Rerun alone, all 20 passed in 280 s. The suite floods the machine (load average 185 on 18 cores): `pQVZNO`.

Qwen was unavailable, so Sonnet agents did the work and both seats of each dual review.

## Start here

Nothing is in flight. In the order I would take them:

1. **`uU1Bpx`, package origin, license and notices.** The plan is [a port of the retired JS code](2026-12-21-package-origin-and-notices-port.md). It warns about a restrictive license and never refuses (Ben, 2026-12-01). It was waiting for the help files, which are now free. Sonnet, two reviews.
2. **`4Mqldn`, `Qe2Ziw`, `4bI1E2`: build `space`, `march`, `chance`.** Independent of each other. Use the signatures in [the findings](2026-12-21-numeric-toolkit-paper-findings.md), not the design's. The drafts in `scripts/numeric-trial/packages` hold known faults.
3. **`wKkFqm`, stage 8a slice 1, a simulated fetch.** The leaf carries the ten changes from [the paper trial](2026-12-21-stage-8a-paper-dogfood-findings.md).
4. **`ApoLVo`, rung 4c's blind legs.** One Sonnet, one Haiku. The commands are in the leaf's note. Needs a release `wb`, and someone to count scene 4's marbles from the picture.
5. **`pQVZNO`, the prerelease suite**, before the next wrap-up needs it: as it stands it can time out on a machine doing nothing else.
6. `5avxOo` (nine small guide and checker fixes), `yCjs5e` (`roots` at very different scales), `9H3fyr` (ladder rung 4b's speed, rungs 5 and 6).

## Landed

- **f32 lens probe** (`bf3ef421`, [findings](2026-12-21-f32-lens-precision-findings.md)): `f32` is within 0.07 µm of `f64` in the lens's own frame; 5 m from the origin nothing helps. A trace from the sensor outward is not measured, and rung 5 will probably need it.
- **Accumulation recipe and rung 4c harness** (`9d0b5b01`). No legs run yet.
- **GPU follow-ups** (`2c92ef3b`, frame `VERSION` 18): long lists pass to helpers; a texture's height belongs to a draw, not a program; `wb gpu` prints an operations-per-pixel estimate. Both reviewers found the same regression and flagged the same memory growth; both are fixed, and one reviewer rechecked the fix. **Not checked:** a real lost context, Chrome or Brave.
- **Two paper trials**, eight blind legs: stage 8a (`scripts/outside-draft`) and the numeric packages (`scripts/numeric-trial`).
- **Kit package help from one table, and a `roots` README** (`1da9a9d0`).

## Held back

**The `roots` fix for very small roots.** One reviewer found that it can return a damaged copy of a root and lose a large one; the other, that it still misses roots at three scales. It was the author's third merge rule. The attempt and the reviewers' four red probes are on the local branch `wip/roots-tiny-roots` (not pushed); the counterexamples are in `yCjs5e`.

## Ben's rulings today

- **Numeric toolkit:** packages, no matrix or array type. `solve` and `curves` wait in the backlog.
- **Stage 8:** build calls out; a little server in Bench is wanted later (`U11m15`, after slice 1); shared state between people stays parked. No type for outside text and no sequential syntax for now; slice 5 asks both again, showing legs both styles before they build.
- **`AGENTS.md`:** Ben pruned it and wants to see how few instructions we can start with. Don't restore what went. If an agent goes wrong for lack of a pruned rule, bring Ben the case.
- **Page-core size work** stays on hold: the first workbench is not done.

## Waiting on Ben

- `JCiqAm`: how `wb` reaches the network for live runs (recommended: the system's `curl`). Needed at slice 6, not before.

## Worth knowing

- **Context window:** Claude Code uses 400k for a model with no `autoCompactWindow` entry in `~/.claude/settings.json`, while `contextfill` divides by the model's 1M. Opus 5.6 and Sonnet 5.6 now have entries; the next new model will need one too. Ben also turned auto-compact off.
- **Shared rules:** `agents-md` moved to `803dee6` (one stale pointer removed). Ben's other repos have not been updated.
- **The hook's Rust tests ran 126 to 157 s** against the 30 s warning, with other agents building. Not measured on a quiet machine.
- `lWXwh2` stays open for the driver's own log from a real browser.
- The `guideline` worktree and about ten old local branches predate this session and were left alone.
