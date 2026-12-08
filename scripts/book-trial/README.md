# book-trial

The blind dogfood of the book format ([the design](../../project/2026-12-08-book-design.md), "Dogfood plan"): a model gets a finished workbench, a draft topic page for the book format and a program that checks its links, and writes a Quick Start (or a Quick Start, contents and chapters) for it. The trial tests the draft, not the model: a leg's difficulty is feedback on the format ([dogfooding](../../project/dogfooding.md)). It reuses [guide-trial](../guide-trial/README.md)'s legs, sandbox and runner.

## Files

| Path | What |
|---|---|
| `tasks/<task>.md` | the request, with no syntax: `synth-qs` (FM synth, Quick Start), `lens-book` (Lens Bench, Quick Start, contents, two chapters), `model-qs` (the epidemic explorer a model built from `guide/`, Quick Start), `peg-qs` (the PEG playground, Quick Start and one chapter) |
| `workbenches/model-qs/` | `model-qs`'s workbench: the sources of `~/wb-trials/2026-12-08/epidemic-sonnet/work/` (`program.bench`, `packages/sir/`), copied so the trial does not depend on that folder; the other tasks copy from `examples/` |
| `BOOK-DRAFT.md` | the draft topic page every leg reads (at most 2,500 tokens; placeholders, not examples). Written by the main thread; this folder's tools never edit it |
| `rules.md` | the rules the checker holds, in plain words, for the leg |
| `LEG-NOTE-book.md` | the paragraph after the request: the folder holds the workbench, write `book/` beside the entry, run `./check-book.sh .`, write `REPORT.md` with guide-trial's five sections, reported per component (link verbs, Quick Start shape, chapter shape, finding names, the checker), a difficulty per component, and the verbs unused or wished for |
| `setup.sh <task> <model>` | makes `$HOME/wb-trials/<date>-book/<task>-<model>/` (`WB_TRIAL_DIR` or `LEG_DIR` change it): guide-trial's `setup.sh` (assembled `wb/`, `bin/`, the sandbox settings or `opencode.json`) plus the workbench's entry `.bench` files and `packages/`, `BOOK-DRAFT.md`, `rules.md`, `check-book.sh` and the checker's modules; `lens-book` also gets an empty `.book-full` |
| `run.sh <task> <model>` | guide-trial's `run.sh` with this task and note as its prompt (`LEG_PROMPT_FILE`); the run files land in `<leg>.run/` |
| `check-book.sh <leg>` | the mechanical rules 1 to 6; per-rule `PASS`/`FAIL`/`NOTE` lines and `RESULT: n/m rules passed`; writes `check.txt` in the run folder when it can. Legs run it themselves, from inside their folder, with `wb` on PATH (or `bin/wb`) and no repo |
| `book-check.mjs`, `links.mjs`, `resolve.mjs`, `sources.mjs` | the logic: the rules and the CLI; the link parser (the draft's verb table); name resolution (rule 3); the source reader. No repo imports: a leg gets a copy |
| `test/` | `node:test`: the checker over fixtures (`fixtures/tiny/`, books that pass and fail each rule, built in the test) with a fake `wb`, and `setup.sh` and `run.sh` over a fake checkout and a fake `claude` |

## Dispatch

1. The main checkout has `target/release/wb` and the wasm core (as guide-trial needs).
2. `scripts/book-trial/setup.sh <task> <model>`, then `scripts/book-trial/run.sh <task> <model>` (sandbox off for the run; legs take minutes; run a few in the background). Models, tiers and the pi caveat are guide-trial's: Sonnet and at least one Haiku on every task, DeepSeek (OpenCode) and Qwen4 (pi, ask Ben first) on `model-qs`, never Opus.
3. `scripts/book-trial/check-book.sh <leg folder>` for each, then read every `book/` and `REPORT.md` by hand (the design's "Read by hand" list). guide-trial's `judge.sh` and `tally.sh` do not read these legs.

## What the check holds

Rules 1 to 6 of the design's dogfood plan; `rules.md` is the leg's wording. Names are read from the text by regex, as the plan approximates: top-level `let`s and `pub let`s of the entry files, `param(` ranges, and `control`, `action` and `fn <name>(st` inside `ui` blocks of every `.bench` under the folder, plus the packages' manifest `examples`. A name in a workbench file may be bare or `<let>.<name>`. `edit` links apply to a temporary copy made inside the leg (`.book-tmp-*`, removed after) and run `wb check` for a file that composes `Workbench()`, `wb bench check` otherwise, on every entry file; a `bench` fence is checked the same way as a file in that copy.

**What it cannot say.**
- Whether a link does what its sentence says, or reaches a changed result within two minutes, or whether the book teaches the domain: read by hand.
- `set?path=` (the key path and its type), `play` logs (only that the file is JSON), `seek` beyond "the entry has no `.clock(.none)`", a `control` value's range, and a control kind it does not know (`.toggle`, `.record` take any form).
- Whether the Quick Start's steps do what the draft names (open a starting point, change a value, show the text is the program, say where next): rule 1 counts steps and links only.
- A name that a regex finds but the real checker would not (a `fn x(st` that is not a view, a declaration in a comment), or one it misses (anything the regexes do not read).
- Contents live in `book/contents.md`: the draft does not say where a contents list goes, so this is the trial's choice.
- Markdown beyond links and fences (headings in the wrong order, raw HTML, images, tables).

## Traps

- **A `wb:` link with `(` or `)` in a value is no link** → Markdown ends the target at the first unbalanced `)`; the draft names only space and `&` to encode, so percent-encode parentheses (`%28`, `%29`) and tell the leg; rule 2 reports it. (confirmed 2026-12-08)
- **`setup.sh` passes guide-trial's `setup.sh` the task name `drums`** → guide-trial reads tasks only from its own folder, and it is not editable from here; a hook for the task and note folders there would remove the stand-in. (confirmed 2026-12-08)
- **`check-book.sh` finds no `wb`** → a leg has `bin/wb`; from the repo, put a built `wb` on PATH. (confirmed 2026-12-08)
