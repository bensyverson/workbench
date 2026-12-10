# bench-pkg-dogfood

The stage 2 dogfood (leaf `UMKJAZ`): blind legs write a Bench package, a workbench's language as a module plus Programs in it, against the real checker and build time. Two tasks, neither a game: the language playground (`langplay`, a PEG tool) and the data workbench (`data`, a numeric tool whose Programs decide their columns' types). Process: [project/dogfooding.md](../../project/dogfooding.md). The tasks descend from the paper module rounds in [bench-lang-trial](../bench-lang-trial/README.md) (`task-langplay-module.md`, `task-data-module2.md`), with session 51's two task fixes: `Query` is declared by the library file the module imports, not by the module (the old wording made a cycle `[decide.file-imports]` refuses), and the libraries are real.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one per leg |
| `rules.md` | the rules, the work loop and the report's twelve sections |
| `tasks/langplay.md`, `tasks/data.md` | the tasks |
| `kits/langplay/` | copied into a playground leg: `analyze.bench` (the real types and signature, a stand-in body) and `data/` (the gallery playground's `languages.json` and `.peg` files) |
| `kits/data/` | copied into a data leg: `packages/csv/` and `packages/stats/` (real manifest packages: a CSV reader with quoted cells, and the summaries) and `data/sales.csv` (72 rows, made by a seeded generator; some `units` empty and some `price` `n/a`, so empty cells occur) |
| `setup.sh <task> <model>` | makes `legs/<task>-<model>/` from the kit, with `.kit.sha256` |
| `check.sh <leg folder>` | `wb bench check` on each top-level `.bench`, then `wb bench build` on the Program (no error) and on each `broken-*.bench`: refused by the checker only with a code the task allows (`A066` for the playground; none for data), else a problem at build; fails if a kit file changed |
| `legs/<task>-<model>/` | each leg's files and `REPORT.md` (the final message, saved by the main thread) |

## Dispatch

1. `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`).
2. `scripts/bench-pkg-dogfood/setup.sh <task> <model>` for each leg: Sonnet and Haiku on each task, never Opus.
3. Start each agent with this pointer: "You are a blind leg of the stage 2 dogfood. Open /Users/ben/git/workbench/scripts/bench-pkg-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `langplay-sonnet` and `<task>` by `langplay`, and follow it exactly. Read nothing else in the repository that it does not list."
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec. Read each misleading diagnostic against the checker's message and fix the message (TDD) before changing the language. Count `GUESS:` and `STRAIN:` lines (`grep -c`). Findings go in a dated doc under `project/`.

## What could tilt it

- **Nothing runs a Program's hooks.** `init`, `step` and `text` are checked, not run (the scheduler is `wb-run`, leaf `DlGHRP`), so a leg cannot find out its step is wrong; the build runs only the lets and the `check` and `describe` hooks. *(2026-12-05: `crates/wb-run/tests/it/dogfood_legs.rs` now runs round 1's four legs with scripted inputs; a leg still has no command to run its own Program until a `wb` play verb lands.)*
- **`analyze` is a stand-in**: its `Analysis` is all defaults, so a playground's `init` would see nothing parsed. Only the types matter here.
- **The broken Programs are the leg's own**: a leg that writes a weak `broken-*.bench` passes check.sh with a weak check. Read them.

## Runs

- **2026-12-05 (session 52), round 1:** four legs, all passing with no correction; [findings](../../project/2026-12-05-stage2-dogfood-findings.md).
- **2026-12-08, one correction to round 1:** both data legs' `sales.bench` compared an `f64` cell with a `Param<int>`'s value; Ben's ruling that a comparison takes one number type (`[num.compare-types]`) refuses it, and `wb bench fix` converted the param side (`f64(minUnits.value)`), one line in each.

> **Changed 2026-12-10:** the data legs' own `csv` package (and `csv.bench` module in modules6 and modules7) is renamed `csvrows`, because `csv` is now a built-in kit package and a package of that name is refused (A078). The legs are otherwise as written.
