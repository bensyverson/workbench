# REPORT: the language playground, built out

Built by a Sonnet agent against `COMPLETE.md` (23 checkable items, derived from the domain) on 2026-12-02, from the trial sketch `playground-sonnet`. Difficulty 3 of 5.

## What it is

Six starter languages (calculator with stack code, Lisp, JSON, logic truth tables, Brainfuck, a blank "your own"), each with its PEG grammar as a data file and 5 to 8 examples (37 in all) that teach, including broken ones. The grammar or the source is edited in text boxes and reparses at once. Views: a syntax tree (depth slider, fold chains, click a node to mark its span), a source map colored by innermost rule (click a piece to mark it), errors with line, column, what was found and what could come next, grammar errors by line and an unused-rule warning, each language's evaluator result (run errors apart from parse errors), per-rule statistics, a Help tab, and an `export` action. Silent rules (`_` prefix) leave no tree node.

## COMPLETE.md

Met: 1 to 9, 12 to 14, 16 to 18, 20, 22. Met in the source map only: 10 (coloring). Calculator only: 15 (compiled form). Partly: 11 (the error mark is in the source map, not inside the editable box), 19 (budgets exist; nesting past about 600 says so), 21 (export declared and listed, never clicked), 23 (`wb check` clean; no input-driven tests, see G1 and G2).

## Kit gaps, with the smallest change

- **G1** manifest `tests` do not give the runtime `ctx.files` (`kit/page/tests.js` `runOne` passes no data) → pass the package's `data`. The 26 tests were run by a scratch driver instead.
- **G2** `wb run` and `wb check` cannot send an input → `wb run --input '<T>:<input>=<json>'`.
- **G3** an unframed render view does not fill its cell by the documented rule (`wb-view` is `display:block` with no height) → set `height:100%` on it, or document `100cqh`.
- **G4** no marks inside a text Control, so coloring and error marks live in a read-only copy → draw `{ from, to, tone }` ranges over a text box.
- **G5** a `choice` Control's options are static → options read from a state list.
- **G6** a text Control gives no caret or selection → a read-only `caret` field.
- **G7** a layout cannot place a declared action's button (unconfirmed).

## Where the brief was wrong

`defineRuntime` is trusted JavaScript over the Dialect's state; the CPU tier is a slot-lambda tier for Programs. The runtime here is not on the CPU tier. A language as a CPU-tier Program is a separate design question. `wb` plays only the initial state, so interaction was checked with `sleepy` against the built gallery. The manifest lists `lib` and `modules` files by hand: adding a file needs a manifest edit.

## Traps met

A `sleepy` selector matched right after a click can hit the stale DOM; wait for the re-render.
