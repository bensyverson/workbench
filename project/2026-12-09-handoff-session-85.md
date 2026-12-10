# Handoff: session 85 (2026-12-09)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**wb 0.2.0 shipped, and Chapter 2's stage 0 is done but its planning leaf; stage 1 has two of its leaves in.** Released wb 0.2.0 (GitHub release, docs repo, Homebrew tap) on Ben's M1 pass. Then a wave of five agents plus two blind-trial batches: the host package draft and its paper dogfood, the artifact host probe, the C spike, packed `Bytes`, checkpoint hashing, `i64`/`u64`, and two Qwen fixes. Everything is committed and pushed; one commit (i64) is not yet independently reviewed.

## What landed (84bb5ddf..HEAD)

| Commit | What |
|---|---|
| tag `wb-v0.2.0` | the release: bensyverson/wb `v0.2.0`, the GitHub release, tap formula 27b6708 |
| 6dca6b4c | `bm5FMJ` host package draft (`scripts/host-draft/`, host85, Opus) and `GEXjGl` the artifact host probe (main thread, Ben in Safari and Brave) |
| f0138915 | `fiULHu` the paper dogfood's folder (`scripts/host-dogfood/`, paper85) |
| 6963d010 | `9AvMZj` packed Bytes, accessors, `file <c>: Bytes` (bytes85) |
| eb429f01 | `RoO1sH` checkpoint hashing (hash85); the paper dogfood's findings and leg files |
| 74f737ae | `ZmQzYQ` the C spike (`scripts/c-spike/`, spike85) |
| 2830f979 | `Hh095I`, `2tqOnn` (qwen85; data_bytes and its test by the main thread); Ben's 100% C ruling; Chapter 3 parked |
| 09cd4f83 | rev85's fixes to eb429f01: a per-step record missing a hash is refused; a failed seal stops the run |
| 0a1ace23 | `T5Uxy3` i64 and u64 (i64x85) |

**Reviewed:** 6963d010 and eb429f01 by rev85 (Sonnet, probes): Bytes sound across tree, IR, LIR and wasmi; two hashing findings, fixed in 09cd4f83. The squash reads on the main thread covered the rest. **Unreviewed:** the i64 commit (55 files; the checked multiply was read and is right). Its builder skipped red-first for 13 of its tests and ran no mutation check.

## Findings docs this session

- [Artifact host probe](2026-12-09-artifact-host-probe-findings.md): file in, drop and downloads work; db per person about 300 ms a round trip, a document refused between 137 KB and 956 KB of JSON; MIDI and the microphone refused in the frame. Ben: the installed desktop app is not a place to design for.
- [Paper dogfood](2026-12-09-host-paper-dogfood-findings.md): by use held (all four legs prefer it to the host block, massage zero); eight draft changes for stage 2.
- [C spike](2026-12-09-c-spike-findings.md): C matches the LIR interpreter exactly (NaN sign bits aside); compile 0.2 to 0.35 s; pipe 5 us; a bridged primitive about 20 us.

## For Ben

1. **Rulings you made this session** (recorded where noted):
   - Desktop install is not a target place (the probe findings).
   - A C build is 100% emitted C, no Rust bridge: every bridged primitive is ported before `--engine c` ships (the converge doc's rulings; a note on stage 3, `BGtA3J`).
   - Chapter 3, native-feeling apps, parked in `project/backlog.md` until stage 4's export ships.
   - Settle small design on the main thread so the leaf goes to Qwen (memory).
2. **Main thread's calls** (each in its leaf or doc):
   - The tap's stub AGENTS.md was replaced with an `agents init` from bensyverson/agents-md (its defaults); Qwen filled the head.
   - `homebrew.sh --publish` refused the tap's untracked files, so the formula was written with `--write` and committed alone.
   - The host draft's 18 open choices accepted for the paper run, notably a headless `Save` succeeding into `--out` by default (the converge said requests are refused by default).
   - Stage 1 agents dispatched all at once on the M5 Pro, not staggered; timings carry the load.

## Next, in order

1. **A fresh reviewer on the i64 commit** (T5Uxy3): parity of overflow traps across engines, the u64-as-bits reads (compare, show, hash, JSON), the 64-bit literal path, `proof.rs` claiming nothing for 64-bit types, R002.
2. **Detail stage 2** (`gcKeom`): from the converge doc, the paper dogfood's eight changes and the probe. Its note says item 9 (the page gaps) is a settled doc pass for Qwen; the hex format and the step-budget figure need a small design call on the main thread first.
3. **Detail stage 3** (`BGtA3J`) from the spike, under the 100% C ruling: porting the bridged primitives in the spike's rank order comes first.
4. Stage 1's last two leaves: the image node (now unblocked: Bytes and hashing are in) and then the stage 1 dogfood. Issue `Bh1ydX` (binary Bytes files through the page's run job) serves the dogfood's image-filter leg.

## In flight

Nothing: no agent running; every worktree removed.

## Lessons

- **`commit-tree -p` takes the worktree's own HEAD, not main's.** I passed main's HEAD once; the squash would have reverted main's newer commits (git refused it only because a file was dirty). Use `-p $(git -C <worktree> rev-parse HEAD)`.
- **Brief from the current HEAD.** An agent whose base predates a landed change misses it (qwen85 and `data_bytes`).
- **Two of three Sonnet builders skipped red-first** and proved by mutation instead; the i64 brief said "red first, do not" and got red for its main parity file only. Worth a line in subagent.md if it repeats.

## Prerelease at wrap-up

`npm run test:prerelease` at 0a1ace23, **exit 0**: prerelease JS 18 pass, 0 fail; Rust ignored tests and doctests 72 pass, 0 fail.
