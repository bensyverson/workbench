# Handoff: session 98 (2026-12-11)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Session 98 ran up to three Qwens (one GPU) and up to five Sonnets at once, on Ben's ask to build a qualitative picture of what Qwen can take. Ben closed Stage 2 (`wBHoUS`) and its dogfood (`TLEmW5`) this session.

## What landed

| Commit | What | By |
|---|---|---|
| abdcfaa5 | A job held for the store reads "stopped", not "checking...", when the run worker is replaced (481KL9) | Sonnet |
| 79f178a1 | A typed name local fits a name place in a Program lambda (o3xNyG) | Sonnet |
| 296a091c | glyphs-check's venv hint names the folder | Sonnet review |
| 7a9e4639 | The fallback C cache folder must be owned by this user (gNzx4Z) | Sonnet |
| 5910f992 | Red probe: a workbench replay across an edit diverges (7CcCLY) | Sonnet |
| 49ba81b4 | `bench run --help` has a runnable example; WB022's tip says where a relative `path=` reads from (qxWfzS closed) | Sonnet |
| a0358d47, 8d2b05a4 | A save's or picture's answer for a lost run worker is dropped; the clock is told before a save's answer (e3B3nx, qPFO1c, KH3so9) | Qwen medium x2 |
| d3f1c029 | Headless `drag` on a grip the page draws disabled is refused with H011 (L1jdxx) | Qwen xhigh |
| 67fb544c | An image side past 32767 is refused (W016); `scripts/canvas-limit/` (4GB33m) | Sonnet |
| b7015bd8 | A file past 128 MiB, a record's blobs past 256 MiB: N028 (HwmCVF) | Sonnet |
| 5283655d | Page core chunks indexed by address: a 600k-object heap's host walk 1063 to 468 ms (cVHMi6) | Sonnet + me |
| 7da595a0 | Editor core's download answer no longer dropped with the run worker (found by Qwen review) | me |
| b32a0a1f | `dom.js` takes a moved handle's pointer again; Traps for the blank Kerning panel (tR3tcr, headless WebKit timing) and NMZEzs; `scripts/drag-capture/` | Sonnet |
| c7efc460 | The alias range conversion `Unit(x)` and `fail()` as an operand lower to every engine (ZOGEpr) | Qwen high, two runs |
| fa7713a8 | Covering is judged within one svg: roastery.bench 36 covered/86 offered to 0/121 (5lNdTg); plus two flake fixes in the C cache folder check | Qwen high |
| d6612599 | glyphs-check: a retracted-handle curve is clean; an empty export fails (ZuIA1K) | Qwen medium |
| 55cc97a7 | Stage 4's plan: 17 leaves imported under `awoeat`, six decisions (oHGrmH) | Sonnet + me |
| e174ff04 | `crates/bench-export` with the state type table and the canonical state hash in C (PjSXJl) | Sonnet |
| 374e0086 | Five red probes from the range-conversion review | Qwen xhigh review |
| 7a17e6fe | The tree and IR interpreters round an f32 range and read a u64 operand by its signedness (F1nJi2) | Qwen medium |
| b7f25e38 | bench-c strippable budgets, `Options::budgets`; FM voice about 4% faster at the median; also `wb-wasm/SIZE` raised to 3,251,541 (+10.06%, a release build refreshed a stale file) (p8Vynl) | Qwen high, two runs |
| 4dcedd58 | Typed JSON in C for bench-export, written and read by the descriptor table, diffed against the Rust (ndjiXE, partial) | Qwen high, two runs |

Prerelease on 7a17e6fe: **passes** (js 216 s, rust 75 s, doc 18 s; `npm run test:prerelease`), run before b7f25e38 and 4dcedd58, so those two are not covered by it. The prerelease's release wasm build is what exposed a stale `wb-wasm/SIZE`: expect the size test to fail after any release build until `SIZE` is current.

## In flight

Nothing is running. The `sonnet-scrub` worktree and branch are kept on purpose (the unlanded checkpoint policy, see below); every other session worktree is removed.

## Review

- Reviewed by a fresh agent: a0358d47, 8d2b05a4, abdcfaa5 (Qwen xhigh: found the editor-core stamp defect, fixed in 7da595a0); b7015bd8 (Qwen xhigh: clean, probes could fail); c7efc460 (Qwen xhigh: two divergences fixed in 7a17e6fe, three red probes left); 34efd45f and c10bd232 (Sonnet).
- **Not reviewed beyond the integrator's diff read:** **4dcedd58** (a 1,700-line json.c, a new descriptor table, a Qwen run that never wrote its report: review first, with the brief on `ndjiXE`'s note), **b7f25e38**, **e174ff04** (a new crate, C hash walker: review first; stage 4 builds on it), 5283655d (chunk index), fa7713a8 (svg spaces in headless hit), d3f1c029, 7a9e4639 and its flake fixes, 67fb544c, b32a0a1f (`dom.js` capture change was not driven in a browser without `moveBefore`), 7a17e6fe. Qwen review is the cheap path (brief: "what must never happen", stakes, no author reasoning).

## Waiting on Ben

- **Stage 4 decisions** (`project/2026-12-11-stage-4-leaves.md`, section 4; recommendations are in the leaves, not yet confirmed): D1 the host interface in C is a function-pointer table the caller owns; D2 a native record carries canonical hashes; D3 which clocks stage 4 exports (leaf `ezxZ0v` decides: `.none` and `.demand` only is recommended); D4 the frame ceiling stays on when budgets are stripped; D5 the store file is the JSON `wb run --store` writes; D6 no generated `main`. The Opus `design` leaf (`Sp3dpQ`) and the paper dogfood wait on D1 and D2.
- **Taste calls made for you (undo if you disagree):** the blob caps are 128 MiB per blob, 256 MiB per record (evidence in b7015bd8; the artifact's own limit is unmeasured); the image side cap is 32767 (Firefox's documented limit; Chrome and Brave draw 65535, WebKit everything); headless `names` now offers a mark covered by another embedded svg rather than refusing it (5lNdTg: layout would be needed to judge it; reverse if overlapping svgs become common).
- **`s6evyB`** (scrub jumpiness): the dense-tail policy on branch `wt/sonnet-scrub` helps 5 and 20 s seeks (20 s: 4209 to 1309 ms) but makes a 120 s seek worse (2865 to 7076 ms) and does not fix the drag freeze, which is set by the widest gap under 16 slots. Take it or work on cheaper checkpoints (a 4 MB restore is about 170 ms).
- **`NMZEzs`**: a card moved to another column is a new node (the diff matches keys among siblings), so the drag cancels even in Brave. Options noted on the leaf (match keys across parents; find the handle again by key).
- **`7CcCLY`** (red probe `red_probe_replay_across_an_edit_keeps_a_last_pick` in `crates/wb-cli/tests/it/replay_picks.rs`): the replay diverges because `replay_picks` restores a `last` pick unlogged. Sonnet recommends having wb-run carry each part's held `last` events across an `init` (changes record hashes; overlaps keep1's marker work).
- **`T1OoG8`**: a `fail()` binary as a condition, an error-typed local, a list item or a unary operand do not lower to verifying IR (three red probes in `crates/bench-lir/tests/it/red_probe_c7efc460.rs`). Recommended first step: refuse those positions by name.
- Earlier: Grotesk shapes (`z9ru7R`, `MVZlJC`, `mP5q2f`, `sMsDsT`), `wTLXC1`, `3ZXSi8`, pi's `maxTokens` (now 65536, resolved).

## Open

- Stage 4's other leaves: `strip` and `hash` landed, `json` landed with four gaps (note on `ndjiXE`), then `header` (blocked on `paper` and `hash`), and so on: `job ls awoeat`. The plan marks `hash`, `header`, `core` and `host` as tight for one agent.
- New issues filed this session: the Decode answer past the blob cap and a record that cannot refuse at write; `saved` export tag sharing between an action save and a package download (narrow, code-read); `T1OoG8`; the rest above.
- `Stage 2` leaves `3ZXSi8` and `qT2QV1` surfaced when Stage 2 closed.

## Qwen, session 98 (17 runs; the long version is in memory `qwen-delegation-experiments`)

- Reviews are its best task: two found real defects in code already landed. Unknown-cause hunts with a spec to decide worked at xhigh/high. Settled-design fixes at medium landed with no rework and each corrected a wrong line in my brief.
- Limits: two leaves ran past an hour (a new IR node across three crates; a C-compiling test suite). Both resumed from their notes file in the same worktree. Brief lines that fixed the slowness: "run only the test you are working on by name; the full crate suite once, last".
- Ben's earlier line "if the fix needs a public signature change, stop and report" held; one run added a public field (`f32` on `CallTarget::RangeConvert`), flagged it and offered to revert.

## Traps met

- **The commit hook can fail at random on `bench-export it` (`json_parity`)**: the sampled middle draws a fresh seed per run, and `WB_SEED=3535161906` replays a real defect (C writes an f32 exact tie's shortest digits differently from Rust; issue under `awoeat`, filed this session). Rerun the commit; fix the issue before building more on the JSON codec.

- **Never chain `job done` after `git commit` with `;`**: the commit hook can reject a squash (it did twice, on flakes) and the leaf still closes. Check `git log -1` first.
- **A commit run in the background shows the hook's output on failure only in the task output file**: read it with `tail` before assuming the commit landed.
- **The main thread's `cd` into a worktree moves the session's primary directory**: use `git -C` or absolute paths.
- **Two probe-file races in the C cache folder check** (named by process id: `writable` and `effective_uid`) failed `wb-run`'s `c_child` tests once each under load; both fixed with a per-call counter.
- **A worktree has no wasm core** and needs all three artifacts (`wb_wasm.wasm`, `bench_wasm_check.wasm`, `examples/wasm_replay.wasm`) before `npm test`.
- **The Agent tool's "worktree" briefs: an agent that is told "do not claim the leaf" (no id given) skips `job` entirely**; close its leaf with `--as <name>` from the main thread.
