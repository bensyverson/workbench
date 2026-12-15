# Patterns over text

The kit's `regex` package matches patterns over text. It runs the same on the page, in `wb run` and in a C export, and a search is one pass over the text, with no backtracking blowup.

    First:  `use regex { compile, find, matches, findAll, replace }`
    Learn:  the limits and cost, below
    Help:   `wb help package regex`

## The shape

```bench
bench 1
use regex { compile, find }

fn firstNumber(line: String) -> String fails {
  let prog = try compile("[0-9]+", "")
  let m = find(line, prog)
  if m == none { return "" }
  return m.text
}
```

`compile(pattern, flags)`, then `find`, `matches`, `findAll` or `replace` (`wb help package regex` has the signatures). A backslash is doubled in a Bench string (`"\\d+"`), and `{` is written `\{`. `compile` can fail, so no top-level `let` may call it.

The pattern means what JavaScript's `RegExp` means with the `u` flag, over this subset: literals, `.`, classes and ranges, `\d \D \w \W \s \S \b \B`, `\n \r \t`, `^ $`, groups and `(?:…)`, alternation, `* + ? {n} {n,} {n,m}` greedy and lazy, and the flags `i`, `m`, `s`.

`compile` fails, naming the reason, on backreferences, lookaround, named groups, `\p{…}`, `\x` and `\u` escapes, other flags, and syntax errors.

`compile` also fails over a repeat count of 1,000, groups nested more than 32 deep, or a program of 2,000 instructions (`.{0,400}` fits, `.{0,600}` does not). A search costs the text's length times the pattern's size: a large pattern over a long text can exhaust a step's budget, so match line by line, a slice of lines a step.

Indices are code points, not UTF-16 units. `captures[0]` is the whole match. `replace` takes its replacement literally: there is no `$1`.
