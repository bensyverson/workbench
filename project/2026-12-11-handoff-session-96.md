# Handoff: session 96 (2026-12-11)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## What landed

| Commit | What | By |
|---|---|---|
| def3faf0, 0fc265b4, feb17fee | Grotesk in Bench: the workbench; zoom and curvature comb; letterforms redrawn with ink trap, join contrast, k and R legs | Sonnet, Sonnet, Opus |
| a4f6c78d | `bench run --out`, C cache fallback, a record Control with no view | Qwen |
| c7ca8aa0 | `page-cadence` paired answers across two workers: the "slow frames" (`uFSS9p`) never existed | Qwen |
| a3533210 | measured view compilation: recommendation is not to build it yet | Qwen |
| 906f3302 | K023 no longer warns on a package's examples and refusals | Qwen |
| aa605cc6 | a played range input takes its Control's range | Qwen |
| 886990df | a kept list, set or map drops only the dead entries | Qwen (three runs) |

Grotesk page, private: https://claude.ai/artifact/1gwPN4v3i8V3EnTLqngpYy.

## Review

**No fresh-agent review of def3faf0..886990df.** Each got the integrator's diff read; the Grotesk packages (several thousand lines of Bench) got less than that. Review first: `kept.rs` (886990df), `bench-child/src/build.rs` (a4f6c78d, runs binaries from a temporary folder).

## Waiting on Ben

- Grotesk's shapes. Seen by the integrator: small nicks on `f`, `t`, `j`; slabs collide at the heaviest weight; the Controls pane scrolls sideways. Bundle those with Ben's findings.
- `wTLXC1`: close or park view compilation.
- `3ZXSi8` (outside-org visit), as before.

## Open

- Photo legs reran on `Decode` (`~/wb-trials/2026-12-11-a/`; Sonnet and Haiku, 5/5 each). Not yet done: findings doc, the image filter's gallery entry (`fwu9UV`), closing `qT2QV1` step 3. Both legs wanted a "full-size picture in slices" example and a line on `--engine c`; Haiku wrote `and`/`or` for `&&`/`||`.
- `qxWfzS`: the batch-work guide page and a blind rerun remain.
- Filed this session: Grotesk drag cost over the M1 budget (and the redraw added about 14%), `bench format` folds builder chains, a blank panel after a tab click.
- Bench has no wheel, pinch or double-click gesture, so zoom lacks them.

## Delegating to Qwen (trial)

Eight runs. Good: fixes with a reproduction, an unknown-cause hunt (it found our tool was wrong), and it corrected the brief in four reports. Weak: a measurement that timed setup along with the thing measured; and one run **looped for about 50 minutes** after its second context compaction.

**For every run:** wrap pi in `scripts/guide-trial/with-timeout.pl 3600`, and add the anti-loop lines (never rerun unchanged; stop after 3 attempts; keep a notes file and read it after compaction). The runs that had them did not loop, though none after the first compacted, so the notes-file line is untested. Check a long run's tool counts: identical counts across compaction windows mean a loop. Brief lines for measurements and shared directories are in memory (`qwen-delegation-experiments`).

## Traps met

- The main thread's `cd` into a worktree moves the session there; use `git -C`.
- `e7d84577` was committed with `--no-verify` (job log only). Don't.

## Prerelease

`npm run test:prerelease` on 886990df: **passes** (js 166 s, rust 62 s, doc 14 s).
