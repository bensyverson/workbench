# Patterns over text

The kit's `regex` package matches patterns over text. It runs the same on the page, in `wb run` and in a C export, and a search is one pass over the text, with no backtracking blowup.

    First:  `use regex { compile, find, matches, findAll, replace }`
    Learn:  `bench/packages/regex/README.md` for the limits and the cost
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

Indices are code points, not UTF-16 units. `captures[0]` is the whole match. `replace` takes its replacement literally: there is no `$1`.
