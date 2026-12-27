# guide/: for writers of the guide

`guide/` is what a model reads to build a workbench in Bench, told only "Make a <thing> using bensyverson/wb". Its readers start at `SETUP.md`; this file is for whoever edits the pages. The structure is the one [the bootstrap design](../project/2026-12-08-wb-bootstrap-design.md) sets: `SETUP.md` routes by place, `start.md` is read by everyone, `places/` says how to work where the model runs, `topics/` is read only when a task needs it, and `skeleton/` is a whole package to copy. A release script will copy `guide/`, the references (`bench/*.md`, to `guide/reference/`) and `SETUP.md` (to the root) into `bensyverson/wb`.

## Writer rules

- **Write only what a model would get wrong by guessing** (Ben, 2026-12-08): the shape of a package, the loop, the rules that differ from JavaScript or Rust habits, and the traps past dogfood legs hit. Do not copy what the model can get more cheaply: point at `wb <verb> --help` for flags, at a reference rule id for the full rule, at `VIEW-CODES.md` for codes.
- **Placeholders, not examples.** Teach syntax with `<placeholder>` shapes fenced ```` ```bench-shape ````. Checked code (```` ```bench ````) uses domain-free names (`Item`, `amount`, `Setup`), never a founding workbench's vocabulary, and never a set the reader would take as a floor.
- **Every ```` ```bench ```` block checks.** `cargo test -p wb-cli --test it guide` writes each beside a copy of `skeleton/packages/` (so a block may `use starter`) and runs `wb bench check`; a block holding `export` is checked as a package module, and one that uses `"workbench"` is also composed with `wb check`. A block is a whole file starting `bench 1`. There is no exceptions list. The same test checks, plays, previews and bundles `skeleton/`. After editing `skeleton/packages/starter/`, run `wb package hash` on it.
- **Reads well as plain text.** `wb help <topic>` may serve these pages from the binary, so nothing essential sits in a rendered table: use an indented, aligned block instead. Pages open with what it is in two sentences, then `First`, `Learn` and `Help` lines (LoadHigh's help is the model).
- **Traps** (`topics/traps.md`) are code that checks and still goes wrong, each in one shape: a title, then `Symptom`, `See it` (a `wb` command that shows it), `Fix`, `Docs` (a rule id). Draw them from dogfood findings. **Recipes** (`topics/recipes.md`) are a key, a goal, the shortest checked code (or a pointer to checked code already in the guide) and the command that shows it working.
- Cite references as `reference/<FILE>.md` and a bold rule id that exists. Short sentences, American English.

## Budgets

Token budgets are targets, not a reason to cut quality (Ben, 2026-12-08): a page may go over when it must to stay usable, and is listed here with its count. The test warns on a page over its target and fails only when the first read (`SETUP.md` + `places/shell.md` + `start.md` + the largest topic page) passes `FIRST_READ_BUDGET`. The constants, and why each was raised, are at the top of the budget test in `crates/wb-cli/tests/it/guide.rs`; raising one is one edit with a why.

The test estimates tokens as bytes / 2.0, a run of spaces counted as one byte (alignment costs few tokens). Measured ratios on these pages, so counted, run from 2.11 bytes per token (`topics/gpu.md`, code-heavy) to 3.14 (`places/artifact.md`, prose), so 2.0 never under-counts them; the estimate runs 5 to 50% over the real count.

    page                             target   tokens (claude-sonnet-5-5, 2026-12-08)
    SETUP.md                         600      430
    start.md                         3,000    2,374
    places/shell.md                  1,500    1,061
    places/artifact.md, chat.md      1,500    548, 418
    topics/views-and-controls.md     2,500    2,485
    topics/drawing.md                2,500    1,669
    topics/audio.md                  2,500    1,663
    topics/gpu.md                    2,500    1,681
    topics/composing.md              2,500    1,639
    topics/testing.md                2,500    1,448
    topics/traps.md                  2,500    1,334
    first read                       8,000    6,350 measured before the 2026-12-08 trial fixes

After the A/B trial's fixes (leaf Fe0yqy, 2026-12-08), not measured (the API counter could not run there); the test's estimates: `SETUP.md` 632, `start.md` 2,978, `places/shell.md` 1,508, `topics/views-and-controls.md` 2,872 (the largest), `topics/recipes.md` 2,768, `topics/simulation.md` 2,414, `topics/plots.md` 2,257, `topics/data-files.md` 1,853, `topics/traps.md` 1,853; the first read 7,990, under 8,000 again. Re-measure the table when a key is at hand.

After `places/shell.md` gained its `wb run` section (leaf o6ByIY, 2026-12-08) the estimates are `places/shell.md` 1,619 (over its 1,500 target: a warning) and the first read 8,099, one token under the 8,100 gate (`views-and-controls.md` still the largest topic page at 2,870); it kept the first read there by cutting the `wb bench play` output block and a few clauses. Computed by the test's own proxy (bytes / 2.0, a run of spaces as one), by a script because the Rust test could not be run in that worktree. `places/shell.md` then gained one pointer line to `wb help run-verbs` (leaf Vapghi, 2026-12-08) and its `wb run` sketch shows `hold` and `release`; trimmed three clauses elsewhere in it, the first read is 8,088 by the same proxy.

After the book leaf (`ypfWEI`, 2026-12-08) `topics/book.md` is new (a help page too) and the first read is 8,091 by the same proxy: `places/shell.md` gained `within=`, `shot`, the book clause in "Done when" and the `artifact declaration:` line, and gave back clauses in itself and in `start.md` (the "A finding's code" section folded into the loop; the rule-id grep line, which SETUP.md says too). `testing.md`, `drawing.md` and `artifact.md` took the rest of the leaf `gvdXS9` and `8vGG9N` text, since only the largest topic page counts in the first read.

With `topics/host.md` (leaf `jvniew`, 2026-12-10), by the test's estimate: `topics/host.md` about 2,900 (over its 2,500 target: the shipped tree has no package READMEs, so it carries the `csv`, `json`, `png` and `date` API), `start.md` 2,918, `topics/views-and-controls.md` 2,905 (still the largest), and the first read 8,097. Not measured by the API counter.

With `topics/limits.md` (leaf `fwu9UV`, 2026-12-11), by the test's estimate: `topics/limits.md` about 710, `start.md` 2,859 (it gained the one-page-per-person sentence and gave up the `ui` bullet and the two topic rows its header already names), and the first read 8,036 (`places/shell.md` had grown to 1,834).

With `topics/batch.md` (leaf `qxWfzS`, 2026-12-11), by the test's estimate: `topics/batch.md` about 1,190 (under target, not the largest topic page), and the first read stayed under 8,100: the new `start.md` row cost about 26 tokens, paid for by tightening the stale-hash sentence (`shell.md` says it too). The test warns today for `shell.md`, `audio.md`, `host.md`, `recipes.md`, `testing.md` and `views-and-controls.md` over their targets. Not measured by the API counter.

With the photo rerun's changes (2026-12-11), by the test's estimate: `topics/host.md` gained the full-size-in-slices shape and the `--engine c` clause, and gave its `csv`/`json`/`png`/`date` API section to `topics/data-files.md` (so host.md is 2,781 and data-files.md 2,435, neither the largest); `start.md` 2,919 (the `&&`/`||`/`!` line, with its two table rows updated, paid for by three tightened clauses); the first read 8,098. Not measured by the API counter.

With `topics/native.md` (leaf `rOeKKe`, 2026-12-12; the topic is `native` because `wb help export` is the verb's help), by the test's estimate: `topics/native.md` about 1,500 (not the largest); `start.md` gained the topic row and paid for it with six tightened clauses, so the first read is just under 8,100. Not measured by the API counter.

With the file-path routing (leaf `7cJYVt`, 2026-12-12), by the test's estimate: `topics/batch.md` about 1,330, `start.md` about the same as before (its two routing rows say which route takes a file path; four clauses tightened to stay in the first read's 8,100). Not measured by the API counter.

With the file-tool section in `topics/native.md` (leaf `ywEhxN`, 2026-12-12), by the test's estimate: `topics/native.md` about 2,920, now the largest topic page (just over `views-and-controls.md`'s 2,905), so the first read is 8,100 or just under; it was kept there by tightening the section's own text. `topics/data-files.md` about 2,860. Not measured by the API counter.

With the accumulation recipe (leaf `ApoLVo`, 2026-12-21), by the test's estimate: `topics/gpu.md` about 3,420 (over its 2,500 target: a warning; the recipe is a whole checked block, and a shorter shape left a model to guess the `int` argument, the show function and the restart rule). `topics/native.md` (about 3,560) is still the largest, so the first read did not move. Not measured by the API counter.

The estimate puts `views-and-controls.md` over its target (the test prints a warning with `--nocapture`); its real count is under.

With the csv ceiling and the book's stdin rule (leaves `6DNYEg`, `WAImmx`, 2026-12-10), by the test's estimate: `topics/host.md` 2,895 — under `views-and-controls.md`, so the first read did not move: the csv ceiling (about 2 MB, cells) and the sliced reader went into the `csv` row, paid for by merging the headless script's general verb lines into one pointer and tightening four clauses. `start.md` 2,910 (`int(<f>)` wants `floor()` first; the duplicate "fix the first finding" clause and the trap-title pointer gave it back), `topics/book.md` 2,138 (the empty-page Quick Start rule, `--book`'s stdin), and the first read 8,089. Not measured by the API counter.

With `topics/regex.md` (leaf `cKJyYz`, 2026-12-14), by the test's estimate: `topics/regex.md` is under target, `start.md` shares the `text` row with it, and the first read stays within 8,100. Not measured by the API counter.

With `topics/text.md` (leaf `fG3XUi`, 2026-12-14), by the test's estimate: `topics/text.md` about 995 (under target, not the largest — `views-and-controls.md` still is, at 2,905); `start.md` 2,916 gained the topic row and paid for it with tightened clauses (the limits sentence, the skeleton sentence, the play line, the values and int lines, the closing line), so the first read is 8,095. Not measured by the API counter.

With the ESP32-C3 section in `topics/native.md` (leaf `xCjBMA`, 2026-12-14), by the test's estimate: `topics/native.md` about 3,080 (the largest topic page), and the first read 8,271, so the budget is 8,300: the page had two tokens to spare, and what an agent needs of the export is three sentences here, the rest in `wb help export` and the folder's README. Not measured by the API counter.

With "Call an origin" in `topics/host.md` (leaf `wKkFqm`, 2026-12-21), by the test's estimate: `topics/host.md` about 3,247 (over its 2,500 target: a warning; now the largest topic page), and the first read stayed within its budget. Not measured by the API counter.

With what the 90-minute rung 4c leg missed in `topics/gpu.md` (leaf `ApoLVo`, 2026-12-22), by the test's estimate: `topics/gpu.md` about 3,580 (with `topics/host.md`, the largest), and the first read 8,800, exactly its budget: what an agent can look up with `wb help` was cut to fit. Not measured by the API counter.

With `topics/outside.md` (leaf `CuJ2Jn`, 2026-12-26), by the test's estimate: `topics/outside.md` about 3,960 (over its 2,500 target: a warning; the largest topic page: its checked Program is half of it), `topics/host.md` 2,830 (it gave up "Call an origin" and "Ask a model"), and the first read about 9,205 under a budget of 9,250. Not measured by the API counter.

Measure with `node scripts/count-tokens/count-tokens.js --model claude-sonnet-5-5 guide/<page>.md` (needs `ANTHROPIC_API_KEY`: `set -a; . ./.env; set +a` from the repo root). Update this table when a page changes by more than a few lines.
