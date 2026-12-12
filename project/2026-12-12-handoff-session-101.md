# Handoff: session 101 (2026-12-12)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Session 101 ran up to three Qwens (one GPU) plus up to four Sonnets at once, on Ben's ask to find Qwen's edges and to run parallel work. **Stage 4 (`awoeat`, the C export) is blind-dogfooded and passes**; what is left is doc fixes the legs asked for, one rerun and two decisions.

## What landed (`781502ad..3349dd8d`)

| Commit | What | By |
|---|---|---|
| 79e52042 | Page-layout setter as a Bench workbench (`examples/page-layout/`, 13 wb-core tests, gallery entry with no artifact yet) | Sonnet |
| cc3d6c8a | A trapped run's native record replays (hash at the trap, in `bs_rec_stopped`; the brief's "fix in close" was wrong) | Qwen medium |
| d1068385 | Guide trial gets native legs: `.native` marker, csvx and habit-cli tasks, `check.sh` compare and record replay | Sonnet |
| 502d3251 | Sequencer studio as a Bench workbench with sound (`examples/sequencer-studio/`, 14 tests); roll on `.tick` because of `UTnkhy` | Sonnet |
| 8f06c7d7 | Host-conformance driver `scripts/host-conformance/` (sleepy + Brave over DevTools, `forEachEngine`); headless Brave has hardware WebGL2 unless `--disable-gpu` | Sonnet |
| d294e320 | Text-measurement conformance (4,033 strings, two browsers) plus the stage 4 dogfood findings doc | Sonnet |
| 9ee7ec5a | Hit-test conformance (8 fixtures; 3,454 points per browser, both browsers identical) | Sonnet |
| 04f10c8f | Name-kind arguments checked in the C run against the declared names (baked static table; `O3WMGo` item 5) | Qwen high |
| 58e52e57 | **Recovery replay opened its run with empty package sources** (one line): `play log=` never replayed any Program that `use`s a file package, the page's own logs included | Qwen xhigh then high |
| 3349dd8d | wasmi meters run memory as the interpreter does (`MemMeter`, `Compiler::set_memory_limit`); wasmi arena base 4096 to 16 and the MIN_CHUNK floor, both required for the hash | Qwen high then medium |

Also: `target/` cleaned from 53 GB to about 30 GB (`tmp`, `incremental`, the two cross-arch caches); `h0Lwd8` (page loads a native record) cancelled and backlogged on Ben's lens (does it help the agent debug or check correctness: no).

**Prerelease (`npm run test:prerelease`), run at the end:** see the line at the bottom of this doc.

## Stage 4 dogfood (details: [the findings doc](2026-12-12-stage-4-dogfood-findings.md))

Four blind legs (csvx and habit-cli, Sonnet and Haiku) all passed every check on the first run (22/22, 18/18; difficulty 2 to 3; 122 to 241 s). Their friction is thirteen findings, filed as `fF11xh` (header and README doc pass), `wdn5ac` (a header range the export does not enforce: "at most 40 characters"), `oJzNlj` (decision: `open` answers `WB_OK` when the store cannot be read and a later step can overwrite it) and `7cJYVt` (guide routing). **Leg E (Haiku, guide only) did NOT find `wb export c`: criterion `rRg` is not met;** it took the batch route (the headless leg note's "result file" confounds it). Criteria: `jEj` met, `Djs` met on replay (page-load half dropped), `0qP` met, `I6h` met for strip and record, **not** for a composition record (a composition takes no record).

## Open

- **`oJzNlj` (decision, Ben, with my recommendation to come):** what `open` does when the store cannot be read. Options (a) `WB_NOT_KEPT` at open, (b) keep `WB_OK` and lead the header with `note`, (c) refuse writes until the caller says so. Check what `wb run --store` does first; the page and wb-run are the oracle.
- `fF11xh`, `wdn5ac`, `7cJYVt`: then rerun the four legs and leg E on one build (kQ9tOY's "rerun once with the combined fixes"); close `rOeKKe`/`awoeat` on those.
- **`UTnkhy` (bug, serious, silent):** a `.frame`-clock part never steps in a composed run that has an audio part, in `wb run` and the page. Repro in `/private/tmp/claude-501/s/438577607302/scratchpad/syl5m7/copy1/` (may be cleared). Remove the sequencer's `.tick(1/60)` workaround after.
- `sl2aDk`: widen the headless text bound (WebKit draws color emoji 1.45 em against 1.37; ten emoji overflow unreported), then empty `scripts/host-conformance/text/known.js`. `SpWhMw` stays open on it.
- `ZQsRhN`: the core presses a circle by its box and cannot aim at an ellipse (hit.rs reads cx/cy, VIEWS.md gives rx/ry). `FAApd5` stays open on it.
- `ZWGj0K`: V8 (wb-wasm) cannot match the memory hash without a contiguous chunk arena; options (a) share wasmi's arena, (b) site and counts only, (c) materialize per trap. Noted on the leaf.
- `AmuPdP`: the bench-export session and memory tests skip `data-desk` and `reaction-diffusion` silently (wrong file names behind an `exists()` guard).
- `GwDf1a`: page-layout and sequencer findings (no text measurement in Bench, `Attrs` lacks `textLength`, a Grip ignores a Control's `step`, "no sliders" line, shared Controls cannot be driven headless, guide syntax traps). The first is a language question for Ben (text measurement as a host call; relates to stage 5's `P869tz`).
- Conformance leaves not yet dispatched (the driver landed): `zyMqTJ` (gpu-parity cases on Chrome; Qwen tier), `sZFfwX` (audio), `op9acj` (boot and wasm). Build only if the lens holds: the first two conformance runs each found a real defect.
- Gallery: `page-layout` and `sequencer-studio` entries have no `artifact` URL yet (`scripts/gallery-index/build.js` refuses entries without one): publish both as artifacts, then add the URLs.
- Locked leftovers: `.claude/worktrees/agent-abe44c949b4db838b` (page-layout agent's, integrated; locked by a dead pid: `git worktree remove -f -f`), `guideline`, `sonnet-scrub` (older sessions).
- Unchanged from session 100: `7Gbxx7` (pointer-cycle hang; needs a caller node budget), the `json` parser spike, `s6evyB`, the guideline's `AGENTS.md` ruling.

## Decisions made without Ben (undo if you disagree)

- **Backlogged the page-side record loader** on Ben's lens (see above); `Djs`'s page half is dropped.
- **Host conformance** is built one capability at a time under `scripts/host-conformance/`, "Chrome" means the installed Brave, text is checked one-sided; each result that disagrees is recorded as `known` and a leaf is filed, so the suite stays green and a fix shows as a stale record. Option passed over: leave each suite red. Ben would pick red if a standing red prerelease is wanted as pressure.
- **A `.tick(1/60)` roll in the sequencer** instead of `.frame` (the bug above). Option passed over: wait for the core fix.
- **Two wasmi behavior changes** accepted with the meter (MIN_CHUNK floor, arena base 16): the parity test and the hash require both.
- **A baked name table** for name-kind checks (names stale if the data file changes; re-export). Passed over: a header shape change (`<P>_NAMES_*`), which the brief barred.

## Qwen, session 101 (11 runs, up to three at once)

- **Unknown-cause hunt beat the guess.** qwen-playlog's first xhigh run ended with no report (known failure); the resume at high, with "think in short steps" and "never leave the final message empty", found a real bug in a place no one suspected and corrected two docs' wrong cause (pacing). The headline "it is not a native-record problem" came from one brief line: does a log the page wrote itself also fail?
- **Open design with a stop rule worked** (qwen-names: three ways with costs and a corpus probe first, picked the one that touched no public shape). **Cross-crate leaf with a measured bar** (qwen-meter): honest partial; it disproved the brief's four-engine criterion with a counterfactual (BASE 4096 fails only the hash). Both needed one resume after the 1-hour wrapper, from the notes file, at medium.
- **Small settled fix at medium** (qwen-trapped): landed first try, corrected my brief (fix belongs in `bs_rec_stopped`).
- Still true: long runs end at the wrapper with the report unfilled; the skeleton-first line is why they resume cleanly. The brief lines mentioned in reports: skeleton first, measured/unmeasured numbers, stop on signature change, "say what you left out" (names and meter both listed variants not handled).

## Traps met

- **`sed -i` with a pattern and `a\` fails on macOS BSD sed** → use the Edit tool or python.
- **A Monitor that waits on `pgrep -f "git commit"` never ends** (it matches itself) → wait on the log line or the commit subject.
- **The pre-commit hook rejects a new example until its gallery shot, README row and export-parity entries exist:** `scripts/gallery-index` needs `shots/<name>.png`; `bench-export/tests/it/parity.rs` needs each new example's refused ports in `REFUSED` or `NOT_DRIVEN` (and its enum outputs were not understood by the oracle's `num`, fixed).
- **A sandboxed worktree agent cannot run a chained `wb a; wb b`, `$VAR` commands or `cargo > file`** (the harness refuses with a git/worktree message): one plain command per call.
- **`git worktree remove` of a finished Sonnet worktree can fail "locked"** (its pid) → `-f -f`, after checking `status --porcelain`.
- **`job done` of a leaf with open children refuses** → close the children first, or the leaf stays open on purpose (as `SpWhMw` and `FAApd5` do).

## Prerelease result

`npm run test:prerelease` on `3349dd8d`: **ok**. js 234.4 s (includes the host-conformance text and hit files, which ran against real WebKit and Brave), rust 191.4 s, doc 29.2 s.
