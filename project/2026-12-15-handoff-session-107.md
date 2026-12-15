# Handoff: session 107 (2026-12-15)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Stopped with nothing in flight: no agent running, no `pending` Qwen run (`pi-ledger.py pending` prints nothing), the worktrees of the session removed except `q-rev-mac` and `s-rev-mac` (reviewers' probes; remove them, nothing in them is unintegrated that matters: the Sonnet one's fixes landed in `1fde7db4`, Qwen's probes are `crates/wb-cli/tests/it/qrev_probes.rs` in `q-rev-mac`, not integrated: its two probed findings are fixed and tested by `macos_robustness.rs`). Three locked-era worktrees remain (`agent-abe44c949b4db838b`, `guideline`, `sonnet-scrub`).

The session's aim (Ben): up to three Qwens plus as many Sonnets as there was parallel work, probing Qwen's edges; then, by Ben's choice, **Stage 6: native macOS** as the first proof of concept.

## What landed

| Commit | What | By |
|---|---|---|
| 975d8cfc | A uniform frame's box fills its pane (the DMG screen was 281x253 in a 510x374 pane); `W019` warns on lifted texts that cross in a 240 px pane (`[land.overlap]`); the Vanilla trial design doc | 3 Sonnets |
| 9ddec2b6 | wb-cli export tests use the C compile cache; record-caps pin test | Qwen medium |
| 520b48ec | The page's timeout window starts at navigation (the prerelease flake, `engines.prerelease.js`); `examples/loan-explorer` (a Qwen-built non-game workbench, friction log in `project/2026-12-15-qwen-loan-explorer-friction.md`) | Qwen high; Qwen medium |
| 14dce535 | The workbench-page stand-ins moved to `crates/fixtures/workbench-page`; the Stage 6 design; stages 7 and 8 parked in the backlog | Qwen medium; Opus |
| 4cc019b7 | `wb_options.buffer_zeroed` (a 1 GiB calloc'd buffer stays 2 MiB resident) and Decode and Encode outcomes in the C record | Sonnet |
| b6b61895 | `examples/data-desk`'s package split into nine modules | Qwen medium |
| e32eb1b9, b6beacd3 | **`wb export c --platform macos`**: window, run thread, nominal pacing, record, shot, `--headless`; then the generated Controls panel and key table, `--do`/`--shown` | Sonnet |
| 1fde7db4 | The platform hardened after two reviews (see below) | Sonnet |
| this commit | Three macOS blind legs for `scripts/guide-trial`; this handoff | Sonnet |

Not committed by Ben's own ask: nothing. The job log and ruling went in with the code.

## Stage 6 state (read `project/2026-12-15-stage-6-native-macos-design.md`)

Ruled (Ben): a native app is a picture plus a generated Controls panel; **no web-view shell, ever**; be bold. Working today: a photo filter, CHIP-8 (60.3 steps/s, 0 overruns) and reaction-diffusion run as Mac apps with the generated panel; records replay on tree, wasm and c; a real window was opened and captured. Stages 7 and 8 are in `project/backlog.md` with un-park conditions.

Open leaves under `p6EXn9`:
- **`MkO9OY` dogfood** (first half done: the harness). **Next action:** run the blind legs. `export WB_BIN=/Users/ben/git/workbench/target/debug/wb` (the release `wb` is stale and has no `--platform macos`: rebuild it or keep the override), then per task `photo-mac`, `chip8-mac`, `reaction-mac` and per model (haiku, sonnet; qwen through `pi-run.sh` for the ledger rule): `bash scripts/guide-trial/setup.sh <task> <model>`, `bash scripts/guide-trial/run.sh <task> <model>`, `bash scripts/guide-trial/check.sh <leg folder>` (legs land in `$HOME/wb-trials/<date>-a/`). Read the legs as design research (a leg's guess is friction, not a spec). Findings in a dated doc with each leg's metrics and every guess about the seams; criteria on the leaf.
- **`tO66Ui`** `--do` cannot inject a pointer event (found by the harness; a leg cannot prove paint code headless). Small; own surface `c/macos/`.
- `UJIVsO` native audio, `GfzvOP` how a Program declares its display (decision leaves, after the dogfood).
- Not yet done from the design: Metal (parked until above about 2 megapixels a frame), `.app` bundling (`--bundle`), an M1 measurement of reaction-diffusion (9 to 16 ms a step on the M5 Pro).

## Dual review (new standing trial, `AGENTS.md` local ruling)

The macOS platform got two independent reviews on one brief (Sonnet and Qwen high). Each caught HIGH defects the other missed. Sonnet only: a Program slower than its clock never draws; a demand-clock `--frames` run waits forever; an 18-field Buttons control overruns the stack (ASAN). Qwen only: a headless trap with no `--frames` never exits; a pointer-up on focus loss at the origin; a `ready` flag read before the lock. Both: SIGTERM leaves a broken record, over-16 fields, a dropped key-up, the save sheet. All fixed in `1fde7db4`. Qwen's review took 9 minutes. Track each pair's unique finds in the ledger notes; read off a hit rate after about five.

## Qwen, session 107 (the edges)

Six runs, five passes and one mixed (`pi-ledger.py report`). Details in the ledger notes.
- **Thin brief, a hunt, high** (the flaky test): a believable cause and a fix with a failing-first test; the test uses fakes, so the cause is not proven under real load.
- **Open build with "the design to the notes file first"** (the loan explorer): the rule worked, no 22k-token thinking turn; 10 friction items logged verbatim; gates passed with its own `350,00` money bug in place (found only by `--markup`), which says our gates do not catch a wrong helper's output.
- **Mechanical thick briefs** (the cache wiring, the data-desk split, the fixture move): work, but heavy (up to 359 tool calls, 21M input tokens) and they go outside the brief when the code needs it; the fixture move missed half the leaf (lens-bench's own scene copy) without saying so.
- A pin test (`record_caps.rs`) is green by construction (the CLI never holds a blob); a brief should ask for a test that can fail.
- Review at high: see above.

## For Ben

- **Vanilla trial design** (`project/2026-12-15-wb-vs-vanilla-trial-design.md`, leaf `x2Wifz`): the task set (`csv` or `photo`), whether both arms get the same "examples and Quick Start" paragraph, Qwen pre-authorization for trial batches, and where the "light Vanilla version" baseline lives (the leaf says one exists by hand; nothing was found).
- **Audio ring ruling** (`8CiCeQ`) and the Brave frame-rate check of `dmg` are still owed.
- **`localmodels` repo**: `ledger/`, `scripts/pi-ledger.py` and `scripts/pi-run.sh` have never been committed there (173+ rows).
- **Closed-too-early job**: `2LFMpF` ("Stages 5 to 8") had been marked done with only stage 5's leaves; it is reopened with the Stage 6 leaf.

## Decisions made without Ben

- The dual-review trigger is "consequential", not "major" (his suggestion, adopted as a trial).
- Stage 6 builds the generated Controls panel in the first slice, not after a bare picture (Ben: bold).
- `--platform macos` (not `cocoa`): it names the place.
- Pacing is the run thread's own timer, not the display link, so `--headless` and a covered window work.
- A headless `--frames` run of a demand-clock Program ends with a note rather than refusing the flags.
- `crates/fixtures/` is not a crate (the workspace members list is explicit).

## Traps met

- **Squashing a second agent's branch while a commit hook runs** stales the wasm and the hook's `boot.test.mjs` hangs for 30 minutes at 0% CPU → wait for each commit to finish before the next squash. (confirmed 2026-12-15)
- **`git checkout .jobs/log/<file>` throws away uncommitted job events** (the tracker's own log): the issues filed that session vanish → never revert it; commit it. (confirmed 2026-12-15)
- **`git add -A` after running a generator in a worktree commits its outputs** (`scripts/view-timing` measure files) → run generators outside the worktree or check `git status` first.
- **A dispatched leaf can already be done** (the pictures plan's step 4 landed in `1bae9fe5`): read the README's "Built so far" and `git log` for the files before briefing.
- **`pi-ledger.py judge <short id>`**: runs started the same second share a prefix → pass the full run id.
- **BSD `sed -i` rejects GNU one-line `a\` inserts** → use the Edit tool.
- **A squash of a worktree whose base moved** conflicts on files both sides changed → `git checkout <snapshot> -- <the worktree's changed paths>`.

## Prerelease

`npm run test:prerelease` at the harness commit's tree (`1fde7db4` plus the macOS legs): js ok in 350 s, rust ok in 480 s, doc ok in 31 s, all green. Last session's flaky `engines.prerelease.js` timeout test passed in the full run (the fix is in `520b48ec`; one green run is not proof, watch it).
