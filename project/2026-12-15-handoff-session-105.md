# Handoff: session 105 (2026-12-15)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Stopped at the main thread's context line (33%) with nothing in flight.

## What landed (`31ec6834..HEAD`)

| Commit | What | By |
|---|---|---|
| 1c5711c4 | `text`: ASCII folds without the table (1 MB ASCII `find`: 14,000,164 to 2,000,025 steps), `findAll`; leaf `gYKll1` | main |
| 960bfaf9 | `examples/dmg/`: the `dmg` package (builder shape, Ben's ruling) and whack-a-mole; leaf `evybaR` | Sonnet |
| 02087d0d | `wb bench check` warns W018 when a Program will not lower; every example lowers (one allow-listed); leaf `xcOG9g` | Qwen, main fix |
| c1998bfc | Interpreter calls run in place on one big session stack; 2.3 s to 0.2 s on thread-bound runs; leaf `hkJuRT` | Sonnet |
| f574e7ff | Audio fidelity test's tap is an AudioWorklet recorder (the flake was the test, not the page); leaf `TLAd5y` | Qwen |
| f286388c | `///` on an enum member or union case reaches the AST and the C header; leaf `SG8p5y` | Qwen |
| 17f0736c | Spec: a record item may not hold a function (A032); leaf `u69LYY` | main (Qwen probed) |
| 733989e1 | Late tuple binders follow the name rule per component; leaves `IbJsym`, `UcfHXp` | Qwen |
| 5405267c | ESP32 export refuses an input port named with a platform line word; leaf `xkhN6M` | Qwen |
| 01788d5b, dc2075c3 | Red probes from two Qwen reviews (late tuple; ESP32 check command), both now fixed or filed | Qwen |
| (this commit) | bench-c corpus lists `stack_reuse::L87` as a budget-trapped program | main |

## For Ben

- **Brave check of the `dmg` frame rate is owed.** The 60 a second at 1400x900 was measured in headless WebKit (60/s at 1x and 2x slowdown, 59.4 at 4x), not Brave or an M1; the canvas paint itself was not timed.
- **Late tuple behavior changes** (Qwen's reading, flagged): a valueless tuple never assigned or read is now A052 at block end, and a valueless `var` tuple component assigned twice is A053. Both match what a valueless name `var` does; overturn in `crates/bench-check/README.md` ▸ Flow's reading.
- **`dmg` mole is compute-bound in a debug build** (about 1.4 s a step); only a release or compiled run plays at speed.

## Decisions made without Ben

- `gYKll1`: Bench, not a core function; `findAll`, not an offset `find` (an offset call refolds the rest each time). Greek 1 MB is still 6,050,025 steps (over half); the criterion was ASCII.
- W018 skips the kit's `Workbench` composition value (its internal "type handle" refusal would have failed nine examples under `--deny-warnings`; its parts are checked).
- `u69LYY`: fix the spec, not the checker. The backlog item on lambdas in record items stays parked.
- `hkJuRT`: a session thread made by `run_on_stack` runs calls in place; `wb`'s `main` runs the whole command on one thread (reserved `NATIVE_STACK_CAP + 64 MiB`). No new `unsafe`.
- ESP32 refusal is a plain `ExportError`, no new code.
- Ledger lives in `../localmodels/ledger/` (not committed there); a narrow allow rule in `.claude/settings.local.json` (gitignored) lets an agent write `runs.jsonl` and run `pi-ledger.py`.
- Ben approved the permission rule for the backfill; the Sonnet backfill's first attempt was denied by the classifier and it stopped, correctly.

## Ready next

- `nCiOLT` (image paints over caption; needs screenshots), `8iaEa9` (page silent on a delayed feedback loop), `GUk2g2` (the ESP32 docs name a `wb check --target` that fails on the Program file: add `--target` to `wb bench check` or reword; red probe kept, ignored), `g69ajT` (gate over budget: `hkJuRT` helped one test only; measure the gate before spending more), `2pebpB` (snake, bot, budget panel), `DYr5XU` (Qwen extraction stress test: blind backfill with planted traps; reference rows exist).
- **Reviews still owed:** blob caps (`11fbdc92`) and the compile cache (`bb56811b`) were queued, not run.
- `lowering_all.rs` does not walk the dogfood legs (they need `setup.sh`'s packages): a ruling if they should.
- Spot-check the ledger backfill further: 5 of 157 rows were checked against sources and matched; the eight least-sure rows are named in the agent's report (sessions 89, 90, 94, 96, 97, 98, 100).

## Qwen, session 105

Eight runs, three at once: reviews of the lowering forms and the ESP32 export (xhigh; one real defect each, both reproduced), a build (`xcOG9g`, mixed), a hunt (`TLAd5y`, a test bug), a settled fix and a pair, a probe-and-stop (`u69LYY`) and a settled refusal (`xkhN6M`). The numbers are in `python3 /Users/ben/git/localmodels/scripts/pi-ledger.py report`; the ledger now holds 157 historic rows and the eight measured ones, and the handoffs need no longer list runs.

- **Strong:** reviews; the unknown-cause hunt found the cause by measurement and corrected my brief's arithmetic; the probe-first leaf stopped for a ruling with a recommendation; one rule for two leaves with a table.
- **Weak:** `xcOG9g` treated nine "type handle" refusals as findings to allow-list instead of asking whether they should warn.
- **Brief lines that worked:** "name what you left out"; "run the red probe the leaf names"; the ledger pattern of judging by the integrated diff, not the self-report.

## Traps met

- **A commit hook rejected on `cargo fmt` after I chained `job done`** → run `cargo fmt` before every commit, and never close a leaf in the same command as `git commit` (it closed `u69LYY` before its commit passed; reopened by landing).
- **A subagent's Bash that writes a generator script and runs it is classified destructive** → give it the Edit/Write tool on the one file and a narrow allow rule.
- **A `git add -A` snapshot leaves the agent's worktree staged** → harmless, but check `status` for untracked probe files before removing it (the lowering review's differential was archived to the scratchpad first).
- **A hook-run test (bench-lir) failed once under load and passed alone** → not reproduced; if it recurs, name the test.
- Three locked-era worktrees remain: `agent-abe44c949b4db838b`, `guideline`, `sonnet-scrub`.

## Prerelease result

At `5405267c`: js ok in 321 s, doc ok in 23 s, **rust failed on one test**: `bench-c` corpus `every_corpus_program_runs_stripped_and_agrees_with_the_kept_run`, because the new `stack_reuse` depth-trap program (`stack_reuse::L87`) was not in `BUDGET_TRAPPED`. Read, added, and `stripped_runaway_recursion_traps_depth_on_a_big_stack` now counts five; the whole bench-c corpus module passes (13 of 13). The prerelease suite was not rerun in full after that fix.
