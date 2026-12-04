# REPORT (draft C, Haiku): port of Grotesk prims

*Saved by the main thread from the leg's final message: the harness refused the leg's own write of this file.*

## 1. Difficulty: 4 of 5
The arithmetic ports directly. The hard parts are shape changes the draft forces: the path builder object, the `see` closure that assigns, the `map` helper that takes a function, the regex in fromPathData, and the module global K90. Each needed a rewrite and a reason. Several operators wanted are not in the draft (`!=`, `+=`, `else if`, function types), so each was guessed.

## 2. Per section of the draft
- Lines and files: the continuation rule helped with multi-line lists. Missing: whether `} else if` is legal and whether trailing commas in list literals are allowed. Both avoided.
- Numbers: `f64()` and `int()` clear; the no-mixing rule clear. The `round` halves rule made the r1 difference visible.
- Calls on a value: most useful. `startPath(x, y).arc(...).lineTo(...).done()` reads as the original's chain. Unstated: whether the first-argument rule applies when the receiver is a list literal or a call result.
- Strings: interpolation and `String([c])` were enough. `split` takes only a literal separator, which forced a DIFFERS.
- Absence: `.get(i) ?? nan` and `if let` covered every case.
- Records, enums, unions: `Node(x:, kind: .line)` and `.with(...)` clear. Unstated: whether `type` is reserved, whether `.with` takes several fields.
- Lists and maps: push, pop, reversed, reduce, get, and `xs[i] = v` clear. No `+=`, so accumulation is `a = a + ...`. Discarding pop's optional result is unstated.
- Variables and functions: fn signatures with types and defaults clear. Biggest gap: no function type, so shift, shear and rot180 each need their own lambdas. A local lambda's types come from where it is passed, so the local `at` closure had no type source.
- Not in the language: clear; it forced the globals rewrite.

## 3. Guesses (12)
1. Field named `kind`, not `type`.
2. Enum members lower case.
3. Record Face declares only s, t, h, the fields prims.js reads.
4. lineTo, arc, done are pub.
5. done discards `n.pop()`'s optional result.
6. shift's `.with(x:, y:)` takes two fields.
7. ring's parameter is `face`, not `F`.
8. shear's parameter is `slope`, not `tan`, to avoid the tan function name.
9. bounds uses `!=`.
10. bounds uses `pow(v, 3.0)` for `v ** 3`.
11. numbers uses `t != ""`.
12. numbers uses toF64() as Number; unstated whether hex and exponent forms match.

## 4. Behavior that differs (7)
- arc: `int(max(1.0, ceil(...)))` traps on a NaN angle; the original's loop runs zero times.
- bounds: with fewer than three nodes the modulo index goes negative and traps; the original throws.
- r1: `round` sends halves away from zero; Math.round sends them up. -2.5 gives -3 here, -2 in JS. "Forced by the draft's round rule." (Main thread: not forced; the C Sonnet leg kept JS behavior with floor(v * 10 + 0.5).)
- pathData (two lines): a curve without two off-curve nodes before it traps; the original writes undefined.
- numbers: splits on single spaces only; the original splits on any whitespace run.
- arg: a missing value is nan; the original's undefined prints as "undefined".

## 5. Rewrites (6)
- Path builder object became startPath, lineTo, arc, done as functions taking and returning [Node]. About 40 lines.
- K90 global became a local `let k90` in arc. Forced by "no globals".
- Local closure `at` became a top-level fn. Forced by no lambda typing source.
- The `map` helper became inline nested maps in shift, shear, rot180. Forced by no function types.
- The `see` closure in bounds became point lists xs and ys, reduced with min and max. About 20 lines.
- The regex in fromPathData became a `commands` scanner over d.chars, numbers, and a `match` on the command string. About 45 lines.

## 6. Refusals expected
- `type` as a field name: "`type` is reserved; name the field something else."
- `!=`: "use !(a == b)", or list `!=` in the draft.
- `+=`: "no compound assignment; write a = a + b."
- `} else if`: "use a nested if in the else block, or match."
- A function-typed parameter `(Node) -> Node`: "a function parameter cannot be typed; say what to write instead."
- Top-level `let`: consistent with "no globals".
- `match` on a Char: "match works on enums, ints and strings; compare String([c])."
- Trailing comma in a list literal, and an unused pop() result: unknown.

## 7. What to change in the draft, most important first
1. Add function types; it blocked three functions outright.
2. List the operators: `!=`, `+=` (or say it is absent) and `else if`, with each refusal's fix.
3. Say what types a lambda in a local `let`.
4. Settle names: whether `type` is reserved, enum member case, whether a parameter may shadow a built-in such as tan.
5. Say what `.with` takes (several fields, a var record in a list element).
6. Say what a discarded optional result does, and whether `if` can be a statement that returns early.

## 8. Counts
Port 274 lines (no `shape`, `nameOf` or `GLYPH_NAMES`: the leg read the brief's build.js parts as out of scope). GUESS 12, DIFFERS 7, REWRITE 6.
