# Handoff: session 91 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Stage 2's dogfood ran** (`TLEmW5`): 16 blind legs, [findings](2026-12-10-stage-2-dogfood-findings.md). The leaf is not closed.

## What landed (7efb33e3..this commit)

| Commit | What |
|---|---|
| e5875165 | `guide/topics/host.md` (the shipped tree said nothing about `host`), `wb help host`, the `csv`, `habit`, `photo`, `chip8` trial tasks |
| 6db986d9 | a trap that stops a run is in Diagnostics (page and `wb run`) and fails the command (`IYD9KJ`) |
| 2ff7b748 | the findings; `examples/csv-explorer`, `habit-tracker`, `chip8` and their gallery rows; `HOST.md` says all built |

## Waiting on Ben

1. **Two dependency questions** in [the pictures plan](2026-12-10-host-pictures-plan.md) ("To rule"). Ben approved pulling `Decode`/`Encode` forward, given that plan (`qT2QV1`).
2. **Share** the CSV explorer (`VYLddTvcgEEfc2kMJvQnSw`) and CHIP-8 (`6XK4TqxYp6Dn4Qh9L4XE3c`) if they are to join the public gallery, then rebuild and republish its index (`examples/gallery/README.md`, "Serving it"). The habit tracker is already public.

The reload check passed.

## Next

0. **Memory (Ben's gut check, urgent):** checkpoints are never thinned, so a 16 MB state grows about 31 MB a second (the newest issue under `TLEmW5` has the measurements). Do this before the pictures work.
   Ben, 2026-12-10: "if history is holding us back, I'm open to scrapping it entirely". Recommended instead (not yet ruled): keep the input log (replay, parity), hold checkpoints within a byte budget, and let a large state rewind by replaying from the start. First step: rerun the measurement with checkpoints off, to learn how much of the memory they are.
1. **Two bugs Ben hit:** the habit tracker keeps nothing for an outside viewer (the newest issue under `TLEmW5`); `xCyZ7k`, a view trap's debug banner on the page, which also stays after later draws. The CSV explorer's own trap (a fraction into `int()`, files over 128 KB) is fixed and republished.
2. The pictures plan's steps, once ruled; then `en9tR2`, `1D2ZxG`, `6DNYEg`, `iRnv6c`, `WAImmx`, `rB0VT2`, `7vNjIV`.
3. **Qwen run 4:** `cVHMi6`, on a quiet machine (carried over).
4. Older issues from session 90, then `ezkTAJ` and stage 1's dogfood `fwu9UV`.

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
