# Handoff: session 97 (2026-12-11)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## What landed

Almost all of it was delegated: Qwen4 via pi at three thinking levels (the point of the session), plus Sonnet agents.

| Commit | What | By |
|---|---|---|
| 1d78b558 | A kept list/set/map of a data kind's names survives an edit (regression in 886990df) | Qwen review, medium |
| 75a199a2 | The C-cache link-refusal test now fails when the check is removed | Qwen review, medium |
| e0914ce9 | `wb bench run --out` on a `ui:` entry is a usage error | Qwen, medium |
| d41c1899 | The batch-work guide page (`guide/topics/batch.md`, `wb help batch`) | Sonnet |
| 74e949a8 | The photo-filter gallery entry (artifact R27CZXb2hgWiCt5gA1Nopq, private), the photo-rerun findings, a `metrics.js` fix (summed every `result` event: Haiku was undercounted) | Sonnet |
| c02b1c5f | Guide: the full-size-in-slices shape, `&&`/`\|\|` line; csv/json/png/date API moved to data-files.md | Sonnet |
| f9889691 | The formatter breaks a call chain one step per line | Qwen, xhigh |
| 6cbaa075 | `wb run control` takes an optional or computed field's default | Qwen, xhigh |
| 38fa1ff9 | E001 on `and`/`or` names `&&`/`\|\|`; A037 tips a multi-field case; one golden changed by hand, reason in `golden.rs` | Qwen, xhigh |
| 5b32faac | A builder value read from JSON gets its hidden parts (panic at eval.rs:748 gone, five engines agree) | Qwen, xhigh |
| a0e6c225 | Seven probes pin how a Program lambda narrows a name-keyed read | Qwen, xhigh |
| c10bd232 | `scripts/glyphs-check/` (glyphsLib, to_ufos, ufo2ft) plus the digit eight's closing point and a `duplicateGlyphName` refusal | Qwen, high |
| 652ece0a | Formatter chain scan was quadratic; now linear, with a `timed_` test | Sonnet review |
| 34efd45f | A `!= none` test narrows a map read keyed by a Program name (Ben ruled "extend if not too cumbersome": 25 lines of source) | Qwen, high |

Closed leaves: fwu9UV (and with it Stage 1, XFpw0l), FjlPL9, mel98q, kGZixO, gXnL1Q, MOnZjl, 4FSVmQ, aBwZak. Prerelease on 34efd45f: **passes** (js 177 s, rust 63 s, doc 14 s).

## Review

- Reviewed by a fresh agent: 886990df, a4f6c78d (Qwen), Grotesk def3faf0..feb17fee (Sonnet), f9889691, 5b32faac, 6cbaa075 (Sonnet).
- **Not reviewed beyond the integrator's diff read:** 38fa1ff9 (tips; touches a frozen golden by hand), c10bd232 (checker script and Grotesk fixes), 34efd45f (narrowing, `is_program_name`, a corpus pin changed), d41c1899, c02b1c5f, 74e949a8 (guide and gallery). Review first: **34efd45f** (checker change; check the flow-pass key `name:<spelling>` against shadowing and data names) and **c10bd232**.

## Waiting on Ben

- **Grotesk shapes** (review findings filed): self-crossing contours in 5 of 10 presets (`z9ru7R`), the digit 4's wedge (`MVZlJC`), collapsing counters and unflagged extremes (`mP5q2f`), low findings (`sMsDsT`). These need design decisions in `parts.bench` and `diagonals.bench`.
- `wTLXC1`: close or park view compilation. `3ZXSi8`: outside-org visit.
- **pi's `maxTokens` (16384, `~/.pi/agent/models.json`)**: two xhigh runs were cut off with no report when a single turn of thinking passed it. Raise it, or keep handling it by brief.

## Open

- **`qxWfzS`**: the page landed; the blind rerun without the engine flags remains. Ganged with the slices shape, the new tips and the narrowing: one combined run (a job note holds the setup: Sonnet plus at least one Haiku, never Opus; headless `lens-sweep` and `fm-render`, `--engine`/`WB_C_CACHE` sentence removed from `LEG-NOTE-headless.md`; per-component reports and trial metrics).
- **`ry7xe3`** (bare `none` in a `(Row) -> T?` lambda; the rest of aBwZak's example) and `o3xNyG` (typed-local workaround fails in Program lambdas). Not small: see the note on ry7xe3.
- Issues filed: `gNzx4Z` (cache folder check blind to POSIX ACLs), `4FSVmQ`'s follow-ups (black's five, within `z9ru7R`), a formatter-comment issue (a trailing comment on a chain step moves; a multi-line head never breaks).
- The image filter's `qT2QV1` step 3 is done; step 4 (C export Wuffs + stb_image_write) remains. Haiku's `--engine c` run spent 122 s system time: unexplained.
- `HOST.md`'s 2-megapixel figure is too cautious per the photo findings; no new measurement yet.
- Guide could shrink once the checker tips are in use: `start.md`'s "and/or are E001" line.

## Qwen, session 97 (14 runs; details in memory `qwen-delegation-experiments`)

- pi's default thinking is **medium**; `--thinking <level>` sets it. medium: clean on reviews and a small fix. xhigh: best rigor on short unknown-cause leaves (formatter, control defaults, tips, the JSON panic); two long checker leaves hit the 16,384-token turn cap and ended with no report. high: finished the two long leaves cleanly. Lean: high by default for long leaves, xhigh for short hunts and reviews.
- Brief lines that worked: "think in short steps: decide, then run a command", a notes file updated after every probe, stop and report a design question when the spec is silent (aBwZak), "if giving X an identity needs a public-type change or more than about 100 lines, stop". Add to every brief: a worktree has no wasm core (build line).
- Review is a good Qwen task: independent, found a real regression.
- **Launch only with the Bash tool's `run_in_background`.** Five runs started with `nohup ... &` sent no completion notice. To stop a run, kill the child's process group; a killed wrapper left a second pi working the same worktree.

## Traps met

- The main thread's `cd` into a worktree moves the session there; use `git -C` or absolute paths.
- The pre-commit hook can reject a squash: it did for a formatter test (a new `.bench` fixture not formatted) and for a stale package digest after reformatting. Check `git log` before closing leaves or removing worktrees.
- A worktree has no wasm core; `npm test` and wb-cli bundle tests need `cargo build --profile wasm-dev --target wasm32-unknown-unknown -p wb-wasm` (and `wasm_replay`).
- The photo agent's `target/release/wb` was older than the formatter commit; rebuild (`scripts/release-wb/build.sh`) before using it to format.
