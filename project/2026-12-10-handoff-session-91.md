# Handoff: session 91 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Stage 2's dogfood ran** (`TLEmW5`): 16 blind legs, [findings](2026-12-10-stage-2-dogfood-findings.md). The leaf is not closed: two steps are Ben's.

## What landed (7efb33e3..this commit)

| Commit | What |
|---|---|
| e5875165 | `guide/topics/host.md` (the shipped tree said nothing about `host`), `wb help host`, the `csv`, `habit`, `photo`, `chip8` trial tasks |
| 6db986d9 | a trap that stops a run is in Diagnostics (page and `wb run`) and fails the command (`IYD9KJ`) |
| 2ff7b748 | the findings; `examples/csv-explorer`, `habit-tracker`, `chip8` and their gallery rows; `HOST.md` says all built |

## Waiting on Ben

1. **Reload check:** add a habit at https://claude.ai/artifact/TvbxDyvvCr6r2Rc691Adrg, reload, and see it kept.
2. **Share the three new artifacts** (CSV explorer `VYLddTvcgEEfc2kMJvQnSw`, Habit tracker, CHIP-8 `6XK4TqxYp6Dn4Qh9L4XE3c`), then rebuild and republish the gallery index (`examples/gallery/README.md`, "Serving it").
3. **Decide `qT2QV1`:** how a person's photo gets in and out at its own size. Recommendation: pull the host's `Decode` and `Encode` forward from stage 6, and state the size limit in `host.md` now.

## Next

1. `qT2QV1` once ruled; then the other dogfood follow-ups, found in `TLEmW5`: `en9tR2` (no-field record Control in `wb run`), `1D2ZxG`, `6DNYEg` (sliced `csv`), `iRnv6c` (`wb help package`), `WAImmx`; and `rB0VT2`, `xCyZ7k`, `7vNjIV` from the trap fix.
2. **Qwen run 4:** `cVHMi6`, on a quiet machine (carried over). Qwen ran only as dogfood legs this session.
3. Older issues from session 90, then `ezkTAJ` and stage 1's dogfood `fwu9UV`.

## Lessons

- **Drive a leg's page, not only its checks.** All pages that finished passed `check.sh`; dropping a file on them found a stuck decoder, a paused machine and a machine waiting for a click.
- A file reaches a bundled page headlessly by dispatching `drop` with a `DataTransfer` on `[data-wb-drop]` in a `sleepy open` session. Worth a script under `scripts/guide-trial/` before the next dogfood that takes files.
- `bench-lir it` is about 28 to 33 s, at the 30 s test budget, on a machine with legs running.

## Machine

Two orphaned Python processes from `../maria`'s emotion study (stuck since 12/07, a core each) were stopped with Ben's OK. `maria`'s `run_command` timeout may not reach a grandchild: not verified.

## Trial files

`~/wb-trials/2026-12-10-host/` holds the 16 legs; keep until `TLEmW5` closes. The three private check artifacts from session 90 ("WB check: …") are still there.

## Prerelease

`npm run test:prerelease` on 2ff7b748: exit 0 (js 101.6 s, rust 49.8 s, doc 9.5 s).
