# Handoff: session 92 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Qwen got more leash, and the findings are now a brief template** ([findings](2026-12-08-qwen-delegation-findings.md), "Session 92" and "The Qwen brief"). In short: it holds where a rule or surface bounds the work; it goes wrong where "done" turns on a question nobody asked; a bar measured as what a person waits for mostly fixes that. At most three runs at once (one GPU; Ben calls three the sweet spot).

## What landed (2dbf1e52..this commit)

| Commit | What |
|---|---|
| bcd90962 | a view's trap reads in words, and its banner goes on the next good draw (`xCyZ7k`) |
| 8a2843da | bare `control name=<c>` plays a record Control; `wait` fails with no run; an action's file is written (`en9tR2`, `rB0VT2`, `1D2ZxG`) |
| e400bdca | `wb help package <name>` (`iRnv6c`) |
| 6cfaf15f | `--out` holds `shot` and `record` files; the guide states the csv ceilings (`WAImmx`, `6DNYEg`) |
| cdc8bd89 | checkpoints capped at 64 MiB, backward seek in slices (`kYkKWX`) |

## Decisions made without Ben

- **The cap's cost is accepted.** Scrubbing back on a large, slow Program now moves in jumps (up to 0.9 s between updates at 4 MB; filed `s6evyB`). Passed over: a larger budget (pick it if scrubbing feel matters more than memory on the M1), and a denser tail of checkpoints near the head (the likely next step for `s6evyB`).
- **64 MiB**, one budget for a workbench and its parts, split evenly. Qwen's number; no measurement chose it.
- **`wb help package`** serves all nine built-in packages and was built without a ruling.

## Waiting on Ben

- Carried: share the CSV explorer and CHIP-8 artifacts only if they are to join the public gallery (session 91's handoff).
- The CSV explorer's published page predates bcd90962; republish when next touched.

## Next

0. **The bug left from stage 2:** `3ZXSi8` (an outside viewer of a public artifact keeps nothing).
1. The pictures plan's steps (`qT2QV1`, [plan](2026-12-10-host-pictures-plan.md)).
2. `rSJfiP` (a composed run diverges after a rewind when a wire overflows; found in review, not re-run).
3. `s6evyB`, `7vNjIV`, `cVHMi6` (quiet machine), then `TLEmW5`'s close, `ezkTAJ` and stage 1's dogfood `fwu9UV`.

## Not measured

Nothing here ran on an M1. What `wb run` holds beyond the timeline (about 1 GB at 1 s) is still unexplained, and the input log grows without bound.

## Prerelease

`npm run test:prerelease` on cdc8bd89: exit 0 (js 158 s, rust 57 s, doc 10.4 s). The commit hook's Rust tests ran 33 to 44 s all session, over the 30 s budget, mostly with agents building alongside; time them on a quiet machine.
