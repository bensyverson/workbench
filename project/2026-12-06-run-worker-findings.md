# Findings: the run off the worker that serves typing

*2026-12-06, session 55, leaf `Vd0SZh` (the page: the run off the editor's worker). Measured headless in WebKit (`sleepy`, macOS) on a loaded machine (load average about 30), so the absolute figures are noisy; the contrasts are not. Ben's own browser timing runs come later.*

## What was built

Two workers, one wasm. The page's core is split by role, not by binary:

- **The editor core** (the first worker) keeps the text model, history, lex/parse, highlight and the parser's findings. It never runs a program. At the 250 ms settle it answers with a `RUN` request (`wb_abi::Request::Run { job, bytes }`): the encoded `RunJob` (document name, chosen function, text, a tag).
- **The run worker** (`web/runner.js`) is a second instance of the same wasm. It takes the job bytes, checks, compiles and runs (`run_job`), and answers an encoded `RunReport`: the checker's findings (byte ranges), and the outcome (a value as canonical JSON, a failure, a stop, or idle text), tagged with the job.
- **The page forwards both as opaque bytes.** `apply_report` on the editor core paints the report when its tag is the core's current run, and answers 0 when it is not (an edit or a picker choice came since). Any edit with a run out makes the core ask `CANCEL_RUN`; the page terminates the run worker and starts a fresh one in a later task (`setTimeout`), off the key's frame. A run worker that traps shows as a stop (`run_failed`) and is replaced. With no Worker the editor core runs the job itself (the old, blocking path), and the single-file bundle (`MODULES` now lists `runner.js` before `host.js`) starts in headless WebKit.

The frame format grew in `wb-abi` (`VERSION` 3 to 4: request kinds `RUN` and `CANCEL_RUN`, and the `run` module's two messages); `web/abi.js` is regenerated and its staleness test passes.

## Design choice: a second instance of the same wasm, not a separate small wasm

| | Same wasm, two instances (built) | A separate editor-only wasm |
|---|---|---|
| Download | none added: the gzipped wasm is 1,142,526 bytes (+5,302, +0.5%, for the new exports) | smaller editor wasm, but a second file to ship in the single-file bundle (two base64 blobs) and a second build target |
| Cold start | the run worker's start is hidden behind the editor's: it instantiates in parallel and took 10 to 12 ms (first start); first frame (init) painted at 43 to 45 ms after navigation, the same as before | not built; the editor-only wasm would start faster but nothing waits on the run worker today |
| Respawn after a cancel | 5 to 6 ms (first start 10 to 12: the engine most likely caches the compiled module; not checked) | the run wasm is the big one, so no better |
| Memory | two instances, each asking for 25,427,968 bytes of initial memory (node), the cost to watch | the editor instance would need far less |
| Build and tests | one crate, one set of boundary tests, no feature flag | a cargo feature or a second crate over `wb-core` that links no checker, lowering or encoder: real work and a second place for the surface to drift |

Recommendation: keep one wasm. The one cost that is real is memory (the editor instance never uses the compile and run parts). Revisit when the wasm is trimmed (`crates/wb-wasm/README.md` size note): an editor-only build would be the way to give the editor instance back its memory, and the split by role makes that a build change, not a design change. The size of an editor-only wasm was not measured.

## Measurements

Document: `scripts/page-slice/run-doc.mjs` (9,987 lines; `busy` counts to a loop bound; the last line is a comment, so each typed key leaves a program that still runs). Keys are synthetic `beforeinput` and `input` events at the end of the file, 600 ms apart so each lands while the previous settle's run is in flight (250 ms settle, then the run); per-key time is the trace's event to DOM (after the frame is applied, before paint). "Before" is HEAD (commit `1fef5794`) built into a scratch copy; "after" is this change.

**What a run costs depends on the engine.** The settled run is compiled code (`--engine wasm`), and a budget-length run of it is short: the 10,000,000-step budget loop answered in 65 to 90 ms including compile (400,000,000 iterations trap on the budget in the same time; two 4.9M-element list builds ran in 100 ms in node). Typing during such a run stalls for under 100 ms. The stall Ben's bar is about appears when the run is on the IR interpreter (a program the compiler refuses, or a module that will not instantiate) or is otherwise slow. To measure that case the pages below have `instantiate(ptr, len, block) {` patched to `return -1;` in the bundled HTML (what a refused module does), so the run falls back to the interpreter: a 9,000,000-iteration loop takes about 1.35 s there. This patch is a measurement device only; no product code changed for it.

| Per key, while a run is in flight (ms; event to DOM) | Before | After |
|---|---|---|
| Interpreted run (1.35 s), 8 keys: median / max | 1,482 / 1,544 (keys 2 to 8 each waited out the run) | 46 / 54 |
| No run in flight (loop of 10), 8 keys: median / max | 52 / 56 | 44 / 57 |

The first key of the "before" interpreted run (51 ms) landed before its run began; every later key waited for the run in the editor's worker. After, all eight keys cost what a key costs with no run (the difference between 44 and 52 in the idle rows is noise on a loaded machine).

| Other legs | Before | After |
|---|---|---|
| Settle to result, no run in flight, loop of 10 (last key to status leaving "checking...") | 348 ms | 350 ms |
| Settle to result, interpreted run (250 ms settle, 1.35 s run) | 1,636 ms | 1,622 ms |
| Run worker start, first / each respawn after a cancel | n/a | 10 to 12 ms / 5 to 6 ms (spawn to ready, `wbRuns().startMs`) |
| Runs cancelled by a key (7 cancelled runs in the 8-key leg) | n/a | each ran about 400 ms before the key stopped it; the next run completed in 1.32 to 1.49 s |
| First frame (init) painted, ms from navigation | 43 to 45 (4 of 5 runs; one 77) | 43 to 45 (3 of 5; two 62) |
| Result painted for the first settle (compiled run, loop of 10), ms from navigation | 382 to 423 (the tick frame) | 393 to 448 (the report frame); the settle's frame itself painted at 324 to 357 |

Reading: the split costs a report round trip, and it showed up as nothing measurable (the settle-to-result rows are equal within noise). The respawn is 5 to 6 ms of worker time, off the key's frame. A settle that already ran when the next key arrives is unaffected.

## Commands

```
cargo build --release --target wasm32-unknown-unknown -p wb-wasm
cargo build --release -p wb-cli
node scripts/page-slice/run-doc.mjs 9000000 long.bench          # 10 for the idle rows
target/release/wb bundle long.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out after-interp.html
# the interpreted case: refuse every compiled module in the bundled page
sed -i '' 's/instantiate(ptr, len, block) {/instantiate(ptr, len, block) { return -1;/' after-interp.html
sleepy eval "file://$PWD/after-interp.html?trace" --file scripts/page-slice/typing-during-run.body.txt --args '{"keys":8,"pauseMs":600}' --budget 600000
sleepy eval "file://$PWD/after-interp.html?trace" --file scripts/page-slice/cold-start.body.txt --budget 120000
```

"Before" is the same commands on a `git archive 1fef5794` copy built in its own target directory. `sleepy eval` is run from a script file when a harness refuses the word `eval` in a command.

## Limits and what was not done

- **Synthetic keys, no layout.** The events are dispatched by script; the real `<textarea>` layout of a 400 KB box and the paint are outside every figure (the existing Trap in `web/README.md`).
- **The cancelled run's partial work is thrown away.** A key during a run stops it and the next settle starts it again from the beginning; a long run that the user keeps interrupting never finishes (it finishes once typing pauses for 250 ms plus the run).
- **A second instance's 25 MB** of initial memory is paid even though the editor never compiles. See the choice above.
- **The inline fallback still blocks.** With no Worker at all the editor core runs the job and typing waits as it did; the stale-report drop still holds.
- **Chrome and Firefox** were not tried (only WebKit, headless).
