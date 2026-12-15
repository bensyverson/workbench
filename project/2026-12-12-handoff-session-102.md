# Handoff: session 102 (2026-12-12)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Session 102 ran up to three Qwens (one GPU) plus up to four Sonnets at once, on Ben's ask to find Qwen's edges. **Stage 4 (`awoeat`, the C export) is closed, with the rerun recorded.** **One decision waits for Ben: stage 5's text calls (`9fwYhY`, below).**

## What landed (`d2979a72..071c002c`)

| Commit | What | By |
|---|---|---|
| e9baa60e | Guide routes a tool that reads a file path to `wb export c`, not batch; `.tool` guide-trial marker | Sonnet |
| 63bd93b4 | Audio host-conformance: web/audio.js fed known blocks, sample for sample, WebKit and Brave; core agreement within 0.5 dB / 5 cents | Sonnet |
| 70984b92 | Boot host-conformance: bundled page starts, DOM equals `wb run print pane=`; found the blank-boot bug | Sonnet |
| dbe772d1 | Header/wb.h/README prose for what the stage 4 legs guessed; habits "at most 40" corrected (it was page-only) | Sonnet + Qwen probe |
| 90b0b76b | Corpus sweep names fixed and the skip guard made loud; data-desk's refusal asserted | Qwen medium |
| d00f4354 | `.frame` part in a composed run with audio now steps (nominal 1/60 grid); also `open` comment on unreadable stores | Qwen high |
| 7134b9a6 | Hit-test conformance, REBUILT (9ee7ec5a's files never reached git) | Sonnet |
| 5a401698 | gpu-parity on Chrome: all 9 cases within 1e-3 on Brave/ANGLE Metal hardware | Qwen medium |
| fb4c6e6e | Headless text bound widened by class (emoji 1.5 em, fallback glyphs 2 em, loose marks); `known.js` empty | Qwen high |
| ef9e34f7 | Stage 4 rerun recorded: 4 native legs pass with no massage; leg E took native unprompted (`rRg` met) | Sonnet |
| b8015748 | Hit test presses a circle or ellipse by its disc | Qwen medium |
| f7e0b894 | Guide/header prose for a file tool's obstacles; the stage 5 text-calls plan | Sonnet |
| b8dc94af | A core that inflates to bad wasm shows the error, no worker restart loop (`startCore`, `runner.js`) | Qwen medium |
| 94b17fdf | Scheduled-buffer fallback no longer counts its first buffers as an underrun | Qwen high |
| 071c002c | `wb-gesture` mark so a `hits: .marked` layer passes the pointer to `send`/`set`/`hold`/`grip`/`drag` | Qwen high |

Prerelease: see the last line of this doc.

## For Ben

- **`9fwYhY` (decision), stage 5's text calls.** [The plan](2026-12-12-stage-5-text-calls-plan.md) (probe, nine leaves, dry-run import passes under `2LFMpF`, not imported). Probe: Bench has no case conversion, normalization, graphemes, collation or regex; native C cannot match the browser's bits (libc locale, POSIX leftmost-longest); the operations are pure; a kit-owned Bench package is cheap (a lowercase table: 11.5 KB, 12.9 steps/char). **D1: reopen ruling 4** (host calls) for a kit-owned package. Recommendation B, promote to Rust core functions only by measurement. **D2:** the regex subset (ECMAScript `u`, Pike VM, no backreferences/lookaround), differential-tested against V8. **D3:** word segmentation, UCA collation, locale mapping not offered. Note the tracker: `3suVrF` is "Stage 5: target profiles/ESP32"; text calls live in `2LFMpF`'s stage list (the converge doc's numbering is stale).
- **Decisions I made (undo if you disagree):** `oJzNlj` decided (b): `open` stays `WB_OK` for an unreadable store, the file is never overwritten (probed in 8 states; `wb run` refuses the run, the C run keeps nothing and says so through `options.note`), a wb-run-parity status would be a public change. Hit conformance's known records for round shapes and `.marked` are fixed, not kept.

## Open

- `ZWGj0K`: V8 cannot match the memory hash without a contiguous chunk arena (options in the leaf). `I6h` of `kQ9tOY` left pending on purpose: a composition takes no native record.

> Corrected 2026-12-14 (`ZWGj0K`): a contiguous arena would not match the hash either. The run's memory holds absolute addresses, and a module under V8 uses the core's linear memory, so it can never start at address 16. V8 now agrees on the trap's site and counts.

- Unfinished guide items: `ywEhxN` items 6-7 (the `pub` form is in start.md already; the "`wb` on PATH is the local copy offline" sentence costs first-read tokens at the 8,100 limit).
- `9fwYhY` above; `P869tz` waits on it. `GFDgRC` (ESP32 detail) is the next unblocked leaf of stage 5's sibling.
- Gallery: `page-layout` and `sequencer-studio` entries still have no `artifact` URL. `GwDf1a` (page-layout and sequencer findings; first is a language question: text measurement in Bench), `7Gbxx7`, `s6evyB`, the `json` parser spike: unchanged from session 101.
- The sequencer studio's roll still uses `.tick(1/60)` (works; the trap line is gone). Change it to `.frame` only with its tests.
- Locked old worktrees: `agent-abe44c949b4db838b` (`git worktree remove -f -f`), `guideline`, `sonnet-scrub`.
- Not dispatched: `op9acj` and friends are done; the host-conformance suite now covers text, hit, audio, boot and gpu (parent `tPzlDR` closed).

## Qwen, session 102 (10 runs, up to three at once)

- **Two runs died with "macOS is short of memory"** (the model host loses to seven concurrent Rust builds, four Sonnets plus three Qwens): both restarted from scratch with no loss. Cap Sonnet builds at about three beside three Qwens, or relaunch.
- **Best results:** a hunt with a falsifiable-prediction brief (qwen-utnkhy: cause named in a probe that counted `Driver::frame` calls, 0 of 120; fix in one place, no public change). An "overturn the brief" probe (qwen-store: the leaf's "overwrite" half does not happen; brief's option (c) already existed). A hypothesis-test run (qwen-sched: showed the leaf's suspected cause, a lagging clock, was backwards: the count needs the clock to move; fixed in 7 lines). Class-table work with a browser oracle (qwen-text: 4,033 strings green in two browsers). qwen-bootfix traced the chain with a fake Worker that really instantiates the bad bytes.
- **Edges seen:** qwen-marked decided with evidence (core was right, the lowering emitted no attribute) and made a cross-crate additive DOM change within "small and settled"; it left a `cargo fmt` diff the hook caught (add "run `cargo fmt` last" to the brief). A probe-only leaf (qwen-store) is a good shape. qwen-hit's first run was lost to the memory error and to the missing test files (the brief named files a prior commit never contained: verify a brief's named files exist).
- Brief lines to keep: skeleton first (every report was complete), "stop on public signature change", "name every thing you left out" (all listed omissions honestly), "falsifiable prediction before each probe".

## Traps met

- **A Sonnet's background Bash processes die when its turn ends** → the agent must stay open (Monitor) until each leg's `exit.txt` exists; sonnet-rerun's first report claimed legs launched that were not. Tell such an agent so in the brief.
- **A prior integration can silently lose files:** 9ee7ec5a held only job logs. After any squash, check `git ls-files <dir> | wc -l` before closing the leaf.
- **`scripts/host-conformance/README.md` conflicts on every squash** (each capability appends a section and a Trap): resolve by keeping every section, then one Traps list.
- **`wb bundle` embeds `web/*.js` and the core at wb's compile time** (`include_str!`/`build.rs`): a web fix needs a rebuilt wb before a browser test sees it.
- **`job done` of leaves claimed by a finished agent** → pass `--as <agent>`.

## Prerelease result

`npm run test:prerelease` on `942c378c`: **ok**. js 191.4 s, rust 217.0 s, doc 29.3 s. The first run (on `071c002c`) failed twice for causes now fixed: the wb-panel panel golden (the widened text bound moved 138 of 717 cases: re-blessed in `942c378c` by `scripts/parity/rebless-panel-golden.mjs`) and four browser files read a stale `target/release/wb` (rebuilt: a web or crates change needs `cargo build --release -p wb-cli` before the prerelease runs; an audio chromium worklet check also flaked once and passed on rerun).
