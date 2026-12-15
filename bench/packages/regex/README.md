# The `regex` package: patterns over text

A small Pike VM over a checked subset of ECMAScript RegExp, written in Bench, so a pattern runs on
the page, in `wb run` and in a C export. `use regex { compile, find, matches, findAll, replace }`.

## API

- `compile(pattern, flags) -> Program fails`: the compiled program, or a failure naming what is
  unsupported or wrong. It may not be called in a top-level `let` (`A031`: a constant calls no
  failing function), so compile where the text is matched, or once into state.
- `find(text, prog) -> Match?`: the leftmost-first match, or none. `Match` is `start`, `end`,
  `text` and `captures`; `captures[0]` is the whole match, `captures[<n>]` group `<n>`, none when
  the group took no part. A `Capture` is `start`, `end`, `text`.
- `matches(text, prog) -> bool`: whether there is a match anywhere.
- `findAll(text, prog) -> [Match]`: every non-overlapping match, left to right.
- `replace(text, prog, replacement) -> String`: every match replaced by `replacement`, taken
  literally: `$1` and `$&` are not expanded.

Indices are code points.

## The subset

It means what ECMAScript `RegExp` with the `u` flag means: literals, `.`, classes and ranges,
`\d \D \w \W \s \S \b \B`, `\n \r \t \f \v \0`, the escaped syntax characters, `^ $`, groups and
`(?:…)`, alternation, `* + ? {n} {n,} {n,m}` greedy and lazy, and the flags `i m s`.

Refused by name: backreferences, lookaround, named groups, `\p{…}` and `\P{…}`, the `\x`, `\u`
and `\c` escapes (write the character itself), every other flag, and whatever `RegExp` rejects
as a syntax error.

Limits, also refused: a repeat count over 1,000; groups nested more than 32 deep; a program over
2,000 instructions. A counted repeat copies its body, and each skippable copy adds about three
instructions, so `.{0,400}` fits and `.{0,600}` does not.

`i` compares with `text`'s fold (`foldRanges` closes a class over it), one code point to one.
A program that calls `compile` carries the fold table (about 26 KB, `text`'s README).

## Cost

One search is one pass over the text, keeping at most one thread per instruction (times the
nesting of skippable repeats), so `(a*)*b` cannot blow up: on 10,000 characters, and again with a
final `b`, the two searches take 1,281,564 steps and 960,399 cells of the default 10,000,000 each
(`wb bench run bench/tests/regex/tests.bench adversarial --stats`, 2026-12-14). `findAll` and
`replace` search again after each match, and a pattern whose preferred branch reads far past the
match it settles on (`a*b|a`) makes them quadratic in the text.

## Tests

`bench/tests/regex/tests.bench` is the hand corpus with V8's answers, and `scripts/regex-diff/`
the seeded differential against V8 (its README has the commands).

## Traps

- **`{` in a Bench string opens an interpolation** -> write `"a\{2\}"`. (confirmed 2026-12-14)
