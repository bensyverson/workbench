# Handoff: session 103 (2026-12-14)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Stopped at the main thread's context line.

## What landed (`0ba82218..ae24ddfb`)

| Commit | What | By |
|---|---|---|
| 662fde90 | Ruling: text is a small kit-owned package, not host calls; no other Unicode | main |
| 6efe33f3 | ESP32 platform plan, seven tasks | Sonnet |
| 3f18e0ab | The C record logs `Save` outcomes; three replay/record bugs fixed | Sonnet |
| b9dfa4cb | Survey, virtual camera and designed camera in the gallery | Sonnet |
| 15dfd74c | A Grip snaps to its Control's step; the false "no sliders" line gone | Qwen (2 runs) |
| 6a4ceb9a | `text` package: simple case tables, caseless search returning spans | Qwen |
| 1a402e14 | A delayed wire crosses without waiting for the next input | Qwen |
| ae24ddfb | **`regex` package** and the DMG plan and rulings. The message names only the rulings: a commit running in the background swept the staged regex files. Not amended. | Qwen, rewritten by Sonnet |

## Ben's rulings (2026-12-14)

- Text: B (kit-owned), kept small ([stage 5 plan](2026-12-12-stage-5-text-calls-plan.md)).
- The render, views and drag examples are dropped.
- ESP32 export writes no `main.c`; a trap prints where, seals the record, halts ([plan](2026-12-14-esp32-platform-plan.md)). The screen is still open (`XyTVuN`).
- DMG: the Program holds art and rules; whack-a-mole, then snake; ships silent, "but it's a notable oversight" (`byKkNJ`) ([plan](2026-12-14-dmg-in-bench-plan.md)).
- The CoreS3 Lite has not arrived.

## Ready next

- `xCjBMA`: ESP-IDF export on the ESP32-C3 under QEMU (Sonnet).
- `CV8fh6`: DMG API draft and blind legs (Sonnet drafts; the main thread launches the legs).
- `Xg2csr`: text dogfood.
- Filed today: `GsWyv4` (a `surface` in a workbench view is blank and unreported), `dKihew` (move the workbench-page stand-ins to fixtures; drop the camera `.frame` workaround), `aZf5NO` (sample the camera stages in prerelease parity), `u69LYY` (spec allows a function in a record item, checker refuses).

## Open

- **Not independently reviewed:** the C record changes in 3f18e0ab (`record.c`, `session.c`) and the delayed-wire drain in 1a402e14 had only the integrator's squash read. Review them before building the ESP32 export on the record.
- **The Rust tests are over budget:** about 70 s against 30 s in the commit hook, `bench-export` alone 65 s. Alone it took 37 s under load; its longest test is `memory_min_is_enough_and_not_wasteful_for_every_program_of_the_corpus` (22 s). Re-time on a quiet machine (Spotlight had the load near 40) and move sweeps to prerelease.
- `bench/tests/regex/tests.bench` holds raw control characters, so git shows it as binary.
- `regex`: `findAll`/`replace` are quadratic for patterns like `a*b|a`; repeat counts over 1,000 and programs over 2,000 instructions are refused.
- The delayed-wire drain stops at 1,000 instants per input (a number Qwen picked).
- Locked old worktrees remain: `agent-abe44c949b4db838b`, `guideline`, `sonnet-scrub`.

## Qwen, session 103

- Small and settled leaves landed well: `text` (a README fence and nothing else to fix), the Grip snap (one gap on a two-axis handle, fixed on a second run), the delayed wire (cause found, fixed small).
- **A parser plus VM did not.** Three runs: one thinking turn hit the output limit with nothing written (`--thinking high`); the next wrote 700 lines that had never been checked; the third reported 0 divergences from a generator that never quantified a group. Sonnet found wrong answers and rewrote it. For an engine, brief the differential generator's coverage as a criterion, or give it to Sonnet.

## Traps met

- **Staging on main while a commit's hook runs puts the new files in that commit** → wait for a backgrounded commit's exit before the next `merge --squash`.
- **`job` run from inside a worktree without `--db` writes to the worktree's own log**, lost when it is removed.

## Prerelease result

Passed at `ae24ddfb`: `npm run test:prerelease` ok in 271.7 s (js 227.8 s, rust 271.7 s, doc 27.3 s).
