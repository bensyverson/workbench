# dmg-dogfood

The blind dogfood of the draft `dmg` package (leaf `CV8fh6`, [the plan](../../project/2026-12-14-dmg-in-bench-plan.md)): fresh Sonnet and Haiku legs (never Opus) each write one Program against the draft, run it under `wb` and report. Unlike [host-dogfood](../host-dogfood/README.md), the draft runs, so `check.sh` plays each Program. Process: [project/dogfooding.md](../../project/dogfooding.md).

| Task | Non-game | What it asks for |
|---|---|---|
| `mole` | no | whack-a-mole: board, random timers, events, game over, restart, a bot (the founding game) |
| `snake` | no | snake: a map as memory, a queue, a start state, collisions, restart |
| `board` | yes | a workshop status board: text, a clock, a cursor, faults on a schedule |

## Files

| Path | What |
|---|---|
| `DMG.md` | the draft's page for the legs: placeholders, no working game |
| `packages/dmg/` | the draft package: `types.bench` (names, records, rules, functions), `dmg.bench` (builder, hooks, view), `paint.bench`, `font.bench` |
| `LEG-PROMPT.md`, `rules.md` | the brief, the reading list, the rules and the report's sections |
| `tasks/<task>.md`, `tasks/<task>.wbrun` | the tasks, and the acceptance script of each (a leg reads the `.md` only) |
| `setup.sh <task> <model>` | makes the empty `legs/<task>-<model>/` |
| `check.sh <leg folder>` | `wb bench check --deny-warnings`, the acceptance script, then the leg's own `<task>.wbrun` (3 `expect` lines or more); prints `all passed` |
| `reference/` | hand-written games that pass each task, and `parts.bench` for the mechanisms they miss. **Never shown to a leg** |
| `legs/<task>-<model>/` | each leg's files and `REPORT.md`; committed as data |
| [`probes/`](probes/README.md) | the typed-state probe; no leg reads it |

## Dispatch

1. `wb` must be built (`cargo build -p wb-cli --release`; a worktree falls back to the main checkout's, else `$WB`).
2. `scripts/dmg-dogfood/setup.sh mole sonnet`, `mole haiku`, `snake sonnet`, `board haiku`.
3. Start each agent (model as its name says, all at once) with: "You are a blind leg of the dmg dogfood. Open /Users/ben/git/workbench/scripts/dmg-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `<leg>` and `<task>` by `<task>`, and follow it exactly. Read nothing else in the repository that it does not list."
4. Save each final message as `legs/<leg>/REPORT.md`; record tokens in and out, wall time and the leg's `wb` calls errored and ok. Run `check.sh` on each folder yourself.
5. To get a second model on a task, `setup.sh <task> <other model>`.

The reference games were checked with `cd reference && wb run <task>.bench < ../tasks/<task>.wbrun` (all commands ok, tree and `--engine c`); the script for a wrong game fails (a mole that never scores fails the leg's own script; one that never ends fails the acceptance script).

## Reading the legs

The first batch: [the findings](../../project/2026-12-14-dmg-api-dogfood-findings.md).

Count `GUESS:` and `STRAIN:` lines and read section 7 (the design) of each report. A passing check is weak: the acceptance script cannot force a random hit, so read each leg's own `expect` lines, look at its `shot`, and play the page. Record findings in a dated doc under `project/`.

## What could tilt it

- **The package source is on the reading list**: a leg learns the order of a frame from the code, which a user of a shipped package may not.
- **Two tasks are games** and whack-a-mole is the founding one, so read `board` first for words that assume a game.
- **Each character of text covers its tile**, so text over sprites hides them; the board leg may find that.

## Traps

- **A leg's Program says `dmg` is not found** → the leg must sit under `scripts/dmg-dogfood/`: `wb` finds `packages/dmg/` by walking up. (confirmed 2026-12-14)
- **A stale package hash is a K006 warning, which `--deny-warnings` refuses** → `wb package hash scripts/dmg-dogfood/packages/dmg` after any edit. (confirmed 2026-12-14)
