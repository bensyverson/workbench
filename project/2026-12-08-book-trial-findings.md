# The book trial: findings (2026-12-08)

The blind dogfood of the book format ([the design](2026-12-08-book-design.md), "Dogfood plan"), run before the build leaf `AdtNby`. Eight legs: Haiku and Sonnet on four tasks, each given the assembled `wb` tree, one finished workbench, `BOOK-DRAFT.md` (the draft topic page), `rules.md` and `check-book.sh`. Tooling: [scripts/book-trial](../scripts/book-trial/README.md). Legs in `~/wb-trials/2026-12-08-book/`.

## Numbers

`scripts/book-trial/check-book.sh <leg>`; wall from `<leg>.run/wall.txt`; tokens and `wb` calls from `node scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl` (input summed over turns, final context, output incl. thinking, `wb` calls failed, ok).

| Leg | Check | Wall s | Input | Context | Output | wb err / ok |
|---|---|---|---|---|---|---|
| synth-qs haiku | 5/5 | 251 | 1.76M | 150k | 53k | 1 / 2 |
| synth-qs sonnet | 5/5 | 122 | 1.03M | 77k | 14k | 0 / 3 |
| model-qs haiku | 5/5 | 280 | 1.69M | 135k | 59k | 0 / 5 |
| model-qs sonnet | 5/5 | 64 | 0.35M | 43k | 8k | 0 / 3 |
| peg-qs haiku | 6/6 | 373 | 2.68M | 157k | 80k | 0 / 8 |
| peg-qs sonnet | 6/6 | 301 | 2.66M | 107k | 36k | 2 / 5 |
| lens-book haiku | 6/6 | 460 | 3.71M | 194k | 97k | 0 / 8 |
| lens-book sonnet | 6/6 | 329 | 3.51M | 132k | 40k | 0 / 9 |

Every leg passed the mechanical rules: a floor, since names are read from the text and nothing was clicked. Every leg wrote a Quick Start of 225 to 336 words; both lens legs wrote a contents list and two chapters of 1,059 to 1,961 words; both peg legs added a chapter. The books teach the domain (optics, FM, grammars, epidemics), not the page: the shape held.

## What the legs had to guess (design research, not specs)

1. **No author can see what a link does.** Every leg wrote outcomes ("the spots shrink", "the clang softens", "peak day 38") from source comments, FM theory or, in model-qs sonnet, a Python copy of `simulate`. None could click a link or read the page after one. The book's claims are unverifiable at writing time. This is the strongest finding: the author needs `wb run` (`QhbqGq`) to play a link and print what changed, and `wb check --book-run` (the design's "later") moves up to the build.
2. **`press=` has no defined name.** A `.buttons` Control declares no button names; legs guessed the record's field (`press=play`, `press=best`), and one avoided `press=` entirely. The checker accepted `press=nosuch`.
3. **Which name is a link's root is unclear.** When is a name `<part>.<name>` and when bare? A Program that is not a workbench composition has no parts, yet legs wrote `design.format` and `lp.grammar`. `set?path=<program>.…` named "the Program", but in the playground the builder literal is a non-`pub` `let lp`, so one leg avoided `set`.
4. **Multi-line values are unreadable.** An `edit` adding an operator ran to about 400 characters of percent-encoding; a `.text` Control's value is a whole grammar. Authors cannot review what they wrote. Two legs asked for a way to name the inserted text.
5. **Value spellings were guessed:** a `.choice` value as `.apsC`; a `.text` value as raw text (not a quoted string); a list index from 0; a map key bare (`op[m]`); which characters to encode (`?`, `"`, `[`, newline).
6. **A `.record` Control has no link form**, so "select this tree node" or "pick this example" cannot be a link.
7. **Steps that depend on each other.** A `set` on an operator only a previous `edit` adds is dead if the reader skips a step; nothing says what the reader then sees.
8. **Does a link click start sound?** The audio guide says sound starts "after the first click or key"; the draft did not say a link click counts.

Verbs wished for (friction in our context, not specs): `reset` (the Program's own literals back), a pane's tab (`show?pane=patch&tab=op m`), `reveal` by key path, several `set`s as one undo step, `open` of a `preview`. Maths went into block quotes with Unicode letters (maths is a parked fast-follow).

## Decisions (main thread, recorded in the design as a marked correction)

- **`press=` takes the name of the button's field** in the Control's record (the `Transport` record's `play`), and the resolver checks it.
- **A link's names are the page's names:** bare in a single Program; `<part>.<name>` only in a workbench file, as the page already scopes them. A `set?path` root is any top-level `let` whose value is a builder chain, `pub` or not.
- **A value is percent-encoded as `encodeURIComponent` encodes it**, one rule instead of a list. Bench spellings for typed values: `.case` for an enum, a number, `true`/`false`; a `.text` value is the raw text.
- **A multi-line value can name a fenced block of the same page:** `with=#<id>` or `value=#<id>` refers to the fence ```` ```text id=<id> ```` (or `bench id=<id>`), which the reader sees as part of the page. The resolver checks the id exists.
- **A link click is a user gesture**: it starts sound like any click. The guide's audio page says so.
- **A dead link at click time** (a skipped step) draws as struck text with its reason, the design's existing rule; the guide tells authors to make steps independent where they can.
- **`wb check --book-run` is part of the build**, once `wb run` lands: it plays each page's links in order on a fresh headless session and prints what each changed, so an author can check its claims. Until then, `wb play` on an edited copy is the stand-in.
- **Parked**: `reset`, pane tabs, `reveal` by key path, multi-`set`, `.record` links. Un-park when a second workbench's book needs the same verb.
