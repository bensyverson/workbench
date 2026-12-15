# Case and caseless search

The kit's `text` package lowercases, uppercases and compares text caselessly, and finds a caseless span in it. The mappings are the simple ones, one code point to one, so `İ` and `ß` stay as they are and the final sigma is not context-sensitive.

    First:  `use text { lower, upper, fold, equals, contains, startsWith, endsWith, find }`
    Learn:  "What to know before guessing", below
    Help:   `wb help package text`

## The shape

```bench
bench 1
use text { lower, find, Span }

fn headline(text: String, needle: String) -> String {
  let hit = find(text, needle)
  if hit == none {
    return "not found"
  }
  return "{hit.start} to {hit.end}"
}
```

`find` gives the leftmost occurrence as a `Span`, `[start, end)` in the text's own code points, or `none`; an empty needle matches at 0, as JavaScript's `indexOf` gives 0. `equals`, `contains`, `startsWith` and `endsWith` answer bool; all of them compare through `fold`.

## What to know before guessing

- `lower` and `upper` are not JavaScript's `toLowerCase`/`toUpperCase`. A mapping to more than one code point leaves the code point alone: `lower("İ")` is `"İ"` (JavaScript gives `i` + U+0307), `upper("ß")` is `"ß"` (JavaScript gives `"SS"`). `Σ` always lowercases to `σ`; JavaScript picks the final `ς` at a word's end.
- `fold` maps every code point to the smallest in its case-equivalence class, V8's caseless matcher's classes. Its output is for comparison, not display. `fold("İ")` is `"İ"`: V8 does not equate `İ` with `i`.
- A span indexes the text you searched, not a folded copy.
- No regex (the `regex` package has it), no normalization (NFC and friends), no grapheme clustering, no sorting, no locale collation. When the task needs one, say so; the package is not it (`wb help limits`).
- A mapping costs about 13 counted steps a code point; the default budget maps about 750,000 characters in one call. A long text goes through a Program's `step`, a slice at a time.
- `find` and `contains` cost about 14 counted steps a code point of the text searched, wherever the match is: one call of the default budget searches about 700,000 code points. `find` gives the first match only; for every match, search `line.slice(<at>)` again and add `<at>` to the span, a line at a time (each call folds what it is given).
