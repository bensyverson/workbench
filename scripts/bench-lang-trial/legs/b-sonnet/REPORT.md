# Bench draft B: port of Grotesk prims (leg b-sonnet)

## 1. Difficulty
**2 of 5.** The draft is short and mostly "it is JavaScript", so almost every line came across unchanged. The hard parts were all things the draft refuses or never mentions, and each had a clear fix: the builder object (`path`), the assigning closure (`bounds.see`), the regex (`fromPathData`), and the shared `map(contours, f)` helper. The biggest unknown was that the draft has no syntax for a function-typed parameter, so I could not keep `map`. Several small syntax questions (`!=`, `+=`, `boolean`, `let x` with no value) went unanswered.

## 2. Per section of the draft
- **Seven tweaks**: a good map. Value copying (1) is what made me rewrite `path` and `fromPathData`'s alias `first`. Missing: an assigned parameter, e.g. whether parameters are mutable.
- **Lines and files**: clear. Missing: whether `+=`, `-=` exist; whether a comma may declare two `const`s.
- **Numbers**: very helpful. "`/` on two int refused" caught `k / 8`. `4 / 3` in a float expression: I wrote `4.0 / 3.0` to be safe. Missing: the `**` exponent's type (int or float), and whether `Math.PI` is spelled that way (the list says `PI` under `Math`).
- **Strings**: `.chars`, `.length` refusal and `parseFloat` were exactly what a regex-free tokenizer needs. `.length` refusal also hit me: I wrote `cur != ""` instead of a length test. Missing: any way to ask "is this whitespace" (I hand-listed four characters). Missing: which characters `trim` strips.
- **Absence**: `??` with parentheses rule was useful (`rec.adv ?? (230 * F.w)`). I did not need narrowing in the end.
- **Records, tags, unions**: good. Spread in a lambda return is not shown but I assumed it works. Missing: the boolean type's name.
- **Lists and maps**: `toReversed` is the right fix for `reverse` on a const. Missing: `push` with several values, `pop` as a statement, assigning through `xs[i].field = v`, whether a parameter list can be pushed to.
- **Variables and functions**: "top-level functions declare every type" was clear. Missing: a function-type syntax (for a parameter that takes a function); typing a local arrow that is not passed anywhere (`at`); top-level non-function `const`; `let x` with no value.
- **Also refused**: no surprises.

## 3. Guesses (what I would write if the draft said nothing)
All `GUESS` lines in `prims.bench`:
1. `boolean` as the type name (x2: Face, Shape). Without a hint I would write `bool` or `boolean`; I picked TypeScript's.
2. `contours: int, nodes: int` for counts. Would otherwise write `float`, as in JS.
3. Top-level `const K90: float = 0.5523`.
4. `1e-6` exponent literal.
5. Parameters are read-only, so copy into `let out = n` before pushing.
6. `out.pop()` as a bare statement.
7. `out[0].type = "CURVE"` field assignment through an index (twice: `done`, `fromPathData`; one `pop` guess also repeated).
8. Avoided `+=`; wrote `a = a + ...`. Would have written `+=`.
9. Tuple pattern in lambda parameter not used; destructure in the body.
10. Context typing flows through two `map`s into a spread literal (`shift`).
11. `v ** 3` with an int literal exponent on a float gives JS's bits.
12. `!=`, `||`, `&&` exist (4 places `!=`).
13. `"\t"`, `"\n"`, `"\r"` string escapes.
14. `parseFloat` accepts `-3.5`, `1e3`, `+5`.

## 4. Behavior that differs
- `arcTo`: `int(...)` of the piece count traps on NaN/infinite angles; the original drew nothing. The draft's `int()` trap forced this, but a `Math.ceil` result is a float and there is no other float-to-int.
- `bounds`: a point with an infinite coordinate is no longer "nothing seen". Forced by removing the `Infinity` sentinel (the assigning closure). Only matters for infinite input.
- `isSpace`: four whitespace characters, not all of JavaScript's `\s`. Forced by no regex and no whitespace test.
- `numbers`: `Number("0x10")` style text becomes NaN. Forced by `parseFloat` returning `none`.
- `fromPathData` with `cur` null before the first `M`: now an empty list; `L`/`C` quietly start a contour, `Z` traps. Forced by no `null`.
- `fromPathData`: too few numbers traps on `v[i]`; the original gave NaN. Forced by index traps.
Also unmarked and harmless: aliasing. The original pushed the same `cur` array into `out` (later mutation would show in both); values are copied here. Only matters for malformed data (commands after `Z`).

## 5. Rewrites
- `path` builder object to four plain functions (`path`, `lineTo`, `arcTo`, `done`) that take and return a list. Large: changes every call site (`ring`, `band`) from chained to nested calls. Needed because there is no assigning closure and no function in a record. The draft says this ("not stored in a record") but names no replacement pattern.
- Top-level arrow consts (`near`, `signedArea`, `rect`, `diag`, `r1`, `at`) to declared functions. Trivial.
- `forEach` to counting `for`. Small.
- `nodes.reverse()` to `toReversed()`. Trivial.
- `map(contours, f)` to three explicit nested maps. Medium: duplication; forced by no function-typed parameter.
- `bounds` closure `see` and Infinity: collect points in two lists. Medium.
- `fromPathData` regex: hand scanner (`segments`, `isSpace`, `numbers`). Largest: about 50 lines for 8.
- `cur.push(a, b, c)` to three pushes; two-names-per-`const` split. Trivial.
- `GLYPH_NAMES` object to `Map<string, string>`. Small.
- `let adv;` to `let adv = 0.0`. Trivial.
- Aliased `first.type = ...` to `cur[0].type = ...`. Small.

## 6. Refusals I expect on a first attempt
- `<int> / <int>` on `k / 8`: should say "use float(k) / 8.0 or div(k, 8)".
- `.length` on a string: should name `.chars.length` and `.codeUnits.length`.
- `x.reverse()` on a const: should say "use toReversed() or declare with let".
- Assignment inside a lambda (`see`): should say "return the value, or use a for loop".
- Regex literal: should list `chars`, `split`, `indexOf`, `parseFloat` as the replacements.
- Arrow `const near = (a, b) => ...` at top level: should say "declare it as a function with types".
- A function type in a parameter: should say what the function-type syntax is (there may be none; then say so).
- `Infinity` as a sentinel is accepted by the draft, but a message steering toward `float?` or `none` would help.
- `+=` if it is not allowed: should say "write `a = a + b`".
- Unassigned `let adv`: should say "give an initial value or a type and `none`".

## 7. What I would change in the draft
1. Say how a parameter that is a function is written, and whether a local arrow needs types (`(p: Node): Node => ...`). Without it, shared helpers like `map(contours, f)` cannot be ported.
2. Give a short "builder replacement" note: since values are copied and closures cannot assign, a chain of calls becomes functions that take and return the value; and say whether a parameter can be changed or must be copied into a `let`.
3. List the small things I had to guess: type name `boolean`, `!= && || !`, `+=`, `pop()` as a statement, `a[i].f = v`, `push` arity, `let x` with no value, top-level `const`, string escapes, exponent literals, `**` exponent type, `Math.PI` spelling.
4. Offer a whitespace test or `splitWhitespace()`, and define `trim`'s set; parsing text by hand otherwise means ad hoc character lists.
5. Name how `Number(...)` maps (`parseFloat(s) ?? NaN`) and whether `parseFloat` takes a leading `+`.
6. Clarify an `int` field/count: whether `c.length` can fill a `float` field or must go through `float()`. (I used `int` for the counts, so no conversion.)

## 8. Counts
- Lines in port: 378 (about 40 of them comments; the original's two files' parts are about 190 lines).
- Marker comment lines (`// GUESS` / `// DIFFERS` / `// REWRITE`): GUESS 20, DIFFERS 7, REWRITE 19 (some REWRITE and DIFFERS notes span two or three comment lines, counted per line).
