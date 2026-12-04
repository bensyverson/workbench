# The fourth task: port the playground's PEG runner to Bench

Translate this JavaScript into the draft of Bench you were given, as one file. The rules are the same as in `task.md`: keep the behavior, use only what your draft gives you, change the shape only where you must, mark every `GUESS`, `DIFFERS` and `REWRITE` line, and give every top-level declaration full types.

## The source

Read both in full:

- `examples/gallery/playground/langplay/peg-run.js`: port the whole module (`STEP_BUDGET`, `escapeShow`, `clsMatch`, `isSilent`, `runParse`, `lineCol`).
- `examples/gallery/playground/langplay/analyze.js`: port only what `analyze` does from `out.grammarOk = true` up to the `return out` after a parse error, as a function `parseInto(g: <Grammar>, text: String, out: inout <Analysis>)`. Leave out `segmentsOf` (write the line that calls it as a comment), and everything after a successful parse except `out.parsed = true`.

The playground is a tool for designing small languages. `parseGrammar` (in `peg-grammar.js`, which you need not port or read) turns a grammar's text into rules, and `runParse` runs them on a program's text, giving a syntax tree, a parse error with a place, or a report that it gave up.

## The types you need

- **A grammar** `g` has `start` (a rule name), and `rules`: a map from a rule name to `{ line, e }`, where `e` is an expression. Read the kinds of expression (`e.k`) and their fields from `runParse`'s `switch`, and declare them as a union.
- **A tree node** has `r` (a rule name), `s` and `e` (UTF-16 indexes into the text) and `k` (its child nodes).
- **A rule's stats** are `{ rule, line, calls, hits, matches }`, all numbers but `rule`.
- **The analysis** (`out`) has the fields `emptyAnalysis` lists; you need only those this part of `analyze` writes. Declare them as a record.

## Failure

`runParse` gives three kinds of result: parsed (with a tree), a syntax error (with a place, a message, the expected list and what was found), and gave up (the step budget ran out, or the source nested too deeply). Every kind carries the step count and the stats. **Make the two failing kinds a failure of your own type, `fails <E>`**, and write `parseInto` so it branches on which kind it got, as `analyze` does. Where the original catches a stack overflow (`RangeError`), keep the closest behavior your draft allows, and mark it.

## What to keep exactly

- Every message string, character for character, including the step count printed with thousands separators (`3,000,000`).
- The expected list: sorted, without repeats, cut after 8 with `", …"`, and `"end of input"` added where the original adds it.
- The caret line: the text before the error on its line, with every character except a tab turned into a space, then `^`.
- `lineCol`: only `\n` ends a line, and a character beyond U+FFFF is one column.
- Indexes count UTF-16 code units, as JavaScript's do.

## What to hand back

Write `peg.bench` in the output folder your brief names. Give your report as your final message, with the eight sections `task.md` describes, plus "Failure and inout": how `fails <E>`, `fail`, `try` and `inout` felt here, and what you would want instead.
