# Text dogfood: four blind legs build a log analyzer and a notes search (2026-12-14)

Leaf `Xg2csr`. Legs, harness and check: [scripts/guide-trial](../scripts/guide-trial/README.md) (tasks `logs` and `notes`, arm A). Comparison and measurement: [scripts/text-dogfood](../scripts/text-dogfood/README.md). Build under test: release `wb` 0.2.0 and guide `0.2.0+543be451` (`scripts/release-wb/build.sh`), pinned for all four legs. Read as design research: a leg's guess is friction in our docs, not a spec ([dogfooding](dogfooding.md)).

## Model

Each leg got a plain request (`tasks/logs.md`, `tasks/notes.md`; no syntax, package or rule named), the assembled docs tree and `wb`, and delivered a bundled `page.html` and `REPORT.md`. Sonnet and Haiku (`claude -p`, the harness's OS sandbox), at most two legs at once. Per leg: `scripts/guide-trial/setup.sh <task> <model>`, `run.sh`, `check.sh <leg>`, `tally.sh ~/wb-trials/2026-12-14-text-a`. A scan of the four transcripts found no `/Users/` path outside the leg's own folder. The blind judge (`judge.sh`) was not run: this leaf asks whether the packages are found and whether the hosts agree.

## Result

| Leg | Checks | Wall (s) | Difficulty | GUESS lines | Tokens in (incl. cache) / out | `wb` errored / ok | Packages used |
|---|---|---|---|---|---|---|---|
| logs Sonnet | 5/5 | 975 | 3 | 14 | 2,604,900 / 35,295 | 3 / 15 | `regex`, `text` (`fold`, `lower`, `upper`) |
| logs Haiku | 5/5 | 370 | 3 | 10 | 3,619,410 / 60,348 | 4 / 16 | `regex`, `text` (`contains`, `upper`) |
| notes Sonnet | 5/5 | 188 | 3 | 12 | 1,738,254 / 22,873 | 2 / 9 | `text` (`fold`, `lower`) |
| notes Haiku | 5/5 | 429 | 3 | 12 | 3,963,767 / 66,368 | 0 / 16 | `text` (`find`, `Span`) |

**All four found the packages** from the guide (`start.md`'s topic list, then `topics/text.md` and `regex.md`); both log legs chose `regex` for a request that only showed two example patterns. No leg wrote its own case mapping or pattern matcher. No leg was asked for a C export and none tried one.

## The same answer on every host

`node compare.js <leg> --leg-dir <leg folder> --wb target/release/wb --work <dir> <file>::<query> ...` runs each case three ways and compares one canonical dump (counts, then every shown line with its matches bracketed): `wb run`; the delivered `page.html` in headless Brave with a real file drop and real typing; and the export of `wb export c`, driven by `legs/<leg>/main.c` and built with `cc -std=c11 -Wall -Wextra -O1 -ffp-contract=off` (no warnings on any of the four).

| Program | Cases equal | Inputs |
|---|---|---|
| logs Sonnet | 17 / 17 | 400 lines (words, patterns with and without `i`, a pattern that does not compile), 6,000 lines, a CRLF file with a bad line, an empty file |
| logs Haiku | 17 / 17 | the same kinds; the 6,000-line file is over its 250 KB cap, so all three say so |
| notes Sonnet | 12 / 12 | 300 notes in English, German and Greek with `İ`, `ß`, final sigma, U+212A and long s; CRLF; empty; no match |
| notes Haiku | 12 / 12 | the same |

No leg's Program needed an edit to export or to agree. Reproduce all 58: `scripts/text-dogfood/compare-all.sh ~/wb-trials/2026-12-14-text-a target/release/wb <work dir>` (the queries are in the script, the inputs come from `gen-inputs.js`). The leg folders are under `~/wb-trials/2026-12-14-text-a/`. logs Haiku delivered only its page, so its source is the one `check.sh` recovers from the page. The `wb run` and page dumps of logs and notes read the view's markup (notes Sonnet's `wb run` prints its `text` hook); the C dump reads the State (notes Sonnet's prints `text`), so for three programs `main.c` repeats the view's formatting.

## Step measurements

`scripts/text-dogfood/measure.sh target/release/wb` (M5 Pro). The haystack holds the needle only at its end; `find` and `contains` fold the whole haystack first, so where the match is does not change the cost. Steps do not depend on the machine or the engine.

| 1 MB text | `find` steps | `contains` steps | Share of 10,000,000 | Default budget |
|---|---|---|---|---|
| 1,000,000 ASCII code points | 14,000,164 | 14,000,165 | 140% | **traps** |
| 500,000 Greek code points (2 bytes each) | 6,150,164 | 6,150,165 | 61% | runs; over half |
| `indexOf`, either text (core, exact) | 2 | | 0% | runs |

Cells are 3,000,040 and 1,500,040, within half the budget. Wall time, 1,000,000 ASCII code points (one run each, on a machine with other work on it; building the text alone is 17, 39 and 39 ms): tree 1.95 s, wasm 509 ms, C 60 ms; `indexOf` 16, 45 and 41 ms. Not measured on the M1.

**Both sizes fail the bar** (more than half a budget on the M5 Pro). Filed as leaf `gYKll1` with the core-function proxy above (14M steps to 2; wasm 509 ms to 45 ms). The legs met this in practice: N015 traps while loading or searching in all four (notes Sonnet on cells, loading 2 MB in one step), and each answered with slicing, a size cap or both (logs Haiku: 250 KB).

## Missing Unicode features (for Ben; scope is ruled, nothing to do)

- **`ß` equal to `SS`** (full case folding). notes Sonnet wrote its own matcher so that `straße` finds `STRASSE`; notes Haiku noted it and left it out. **The same request on the same file gives different answers**: `straße` finds 84 matches in Sonnet's page and 42 in Haiku's.
- **Accents.** notes Sonnet forgives a missing tonos on a Greek capital (`ΚΑΛΗΜΕΡΑ` finds `καλημέρα`), from a hand-written table of nine letters. notes Haiku names accent-insensitive matching and normalization as absent.
- **`İ`.** `istanbul` does not find `İstanbul` in any of the four (documented; no leg raised it).

## What the legs wanted, and ways to give it

1. **Every match in a line, not the first.** Both notes legs hand-wrote the loop (Haiku over `find`, re-folding the rest each time; Sonnet its own). Ways: a documented loop (text below); `find(text, needle, from)`; `findAll(text, needle) -> [Span]` as `regex` has; a prepared needle and folded text the caller reuses. `findAll` matches `regex`'s shape and covers the marking case; it belongs with leaf `gYKll1`.
2. **Read a large text file without trapping.** All four built slicing or a cap by experiment (`host.md` names `window` and no recipe). Ways: a recipe in `host.md` (bytes by `window`, whole lines, one slice a step, as logs Sonnet did); a host or `text` line reader like `csv`'s `Reader`; a per-byte and per-line rate in `limits.md`; core functions (leaf `gYKll1`). Recommended: the recipe now, a line reader if a later leg still writes it by hand.
3. **A pattern that cannot stop the run.** logs Sonnet's `.{0,300}z` over a 32 KB slice exhausted the step budget, and it sized its slices from `prog.code.count`, a rule it inferred. Ways: say in `regex.md` that cost is text times program size and to match line by line; a cost figure; a search that yields.
4. **Mark part of a line** (both notes legs, no highlight recipe). A recipe in `text.md` or `views-and-controls.md`.

## Plain doc errors (exact changes)

1. `guide/topics/text.md` and `regex.md` send the reader to `bench/packages/<name>/README.md`, which `assemble.sh` does not ship (three of four legs hit it). In `text.md`, the `Learn:` line becomes `    Learn:  "What to know before guessing", below`; in `regex.md`, `    Learn:  the limits and cost, below`. (`wb help package text` also prints "README.md lists where it differs", from the doc comments in `bench/packages/text/text.bench`.)
2. `regex.md` says `{` is written `\{`; a lone `}` is E003 too. "and `{` is written `\{`" becomes "and `{` and `}` are written `\{` and `\}`".
3. `regex.md` omits the limits. Add: "`compile` also fails over a repeat count of 1,000, groups nested more than 32 deep, or a program of 2,000 instructions (`.{0,400}` fits, `.{0,600}` does not). A search costs the text's length times the pattern's size: a large pattern over a long text can exhaust a step's budget, so match line by line, a slice of lines a step."
4. `text.md`, add under "What to know before guessing": "`find` and `contains` cost about 14 counted steps a code point of the text searched, wherever the match is: one call of the default budget searches about 700,000 code points. `find` gives the first match only; for every match, search `line.slice(<at>)` again and add `<at>` to the span, a line at a time (each call folds what it is given)." (The loop was run with `wb bench run`.)
5. `text.md`'s last "No regex, ..." bullet reads as if the kit has none: "No regex, no normalization" becomes "No regex (the `regex` package has it), no normalization".
6. `bench/LANGUAGE.md` `[str.not-included]` says "No regular expressions": replace its first two sentences with "No locale comparison. Simple case conversion and caseless search are the kit's `text` package (`use text { lower, upper, fold, equals, contains, startsWith, endsWith, find }`) and regular expressions its `regex` package (`use regex { compile, find, matches, findAll, replace }`); neither is part of the language." and keep the rest of the text rule's pointer to the `text` README.

## Other friction (reported by one leg, not reproduced by us unless said)

- `wb run`'s default tree engine did not finish logs Sonnet's 9 MB file in 10 minutes; `--engine c` did, and `shell.md` does not mention it.
- A function named `slice` hid the built-in, and the error did not say so (logs Sonnet).
- A preview cannot make a `Blob`, so a view over a picked file cannot be previewed (logs Sonnet).
- `wb help package view` points at `bench/HOST.md`; the tree has `reference/HOST.md` (logs Haiku).
- `expect state=` prints records as JSON while `wb help run-verbs` says Bench text (logs Haiku).
- `BOOK.md` says the `.book` page cell is not built; `WORKBENCH.md` says it is (notes Haiku).
- Both Sonnet legs and logs Haiku said a Quick Start is the wrong "done when" for a one-purpose tool; two wrote none or cut it.
- logs Haiku's page shows the Run pane's `shape` entry: its zero-argument helper, offered as something to run, prints the compiled regex program as JSON (seen by us in the screenshot).
- Both Sonnet legs could not start a browser in the sandbox and said so; we ran their pages in Brave and all four work.

## Criteria

`vue` (equal outputs): met, 58 cases over four programs. `xce` (metrics, difficulty, step measurements with commands): met by this doc.
