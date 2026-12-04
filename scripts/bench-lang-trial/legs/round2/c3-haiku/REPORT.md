# REPORT (round 2, C3, Haiku)

*Saved by the main thread from the leg's final message, condensed (every guess, difference, rewrite and section-9 item kept).*

## Task 1 (prims.bench)
1. Difficulty 4: the mutable builder and the closure assigning bounds' extrema were restructured; the regex became `splitBefore`.
2. Per section: lines and files clear. Numbers: unclear whether `(4 / 3)` takes f64 from its neighbor (wrote `4.0 / 3.0`); `roundHalfUp` the right fit; `inf` for Infinity; `pow` for `**`. Calls on a value: `path(x, y).arc(...).l(...).done()` read naturally. Strings: `{x}` fit; `splitBefore`'s types not stated; `toF64` returns none where `Number` gives NaN. Absence: `?? nan` covered undefined-to-NaN; opening by testing not needed in this file. Records: `.with` replaced the spread exactly; field `type` worked. Enums: identifier case unsettled. Lists: `.count`, `reversed()`, `indexed()`, `List(n, f)`, `pop`, `push`, `get`. Block lambdas: unclear whether they need `return`.
3. Guesses (8): `4.0 / 3.0`; `tan` param renamed `slope`; block lambda needs `return`; `pow(v, 3)` for `v ** 3`; `pt` prints rounded values like the source's template; `splitBefore` returns `[String]` and takes a Char test; `words()` uses `\s`'s whitespace set; `pub` types needed for pub functions.
4. Differs (3): a missing number reads NaN (`v.get(i)`); a command before any M pushes onto an empty list; `toF64` none vs `Number` NaN.
5. Rewrites (4): builder to functions over a `Path` record; `bounds` gather-then-fold; `map` helper to `.with`; regex to `splitBefore` plus char dispatch. Roughly a third of the module.
6. Refusals expected: `**`, `Infinity`, `null`, `!==`, `.length`, `const`, `forEach`/`reverse()`, `{...p}`, `${...}`, regex, a value-returning function without `return`, a tuple pattern in a lambda parameter.
7. Changes: block lambda return; literal typing inside parentheses; signatures of `splitBefore`, `words`, `removeFirst`; shadowing builtins; `v.get` and optional tuples in for patterns; `pub` on types used by pub functions; doc comment followed by a comment.
8. Counts: 277 lines; GUESS 8, DIFFERS 3, REWRITE 4.

## Task 2 (synth.bench)
1. Difficulty 3: envelope mutation and `order`'s queue with a null return were the hard parts.
2. Per section: records and enums clean; `with` did envelope updates. `[String: f64]()` and `m[k] ?? nan` reproduced undefined-as-NaN. No way to pop a queue head without `?? ""` (wrote `removeFirst() ?? ""` with a loop guard). Absence: `[Operator?]?` and `if names == none { return none }` covered `orderedOps`. Numbers covered. A lambda reading a var (in `order`'s filter) unsettled. `pub let` unstated.
3. Guesses (4): enum member case; a lambda may read an unassigned var; `pub let`; names as a top-level list literal.
4. Differs (1): `noteName` traps on NaN or out-of-range notes.
5. Rewrites (3): `release` returns the new envelope; `stepEnv` returns the new envelope, caller reads `.level`; queue loop with `removeFirst() ?? ""`.
6. Refusals expected: `e.level += ...` (wrote the full expression); `shift()`; `null`; `!==`; tuple destructuring in `for`; `m[k] += 1`.
7. Changes: pop a queue head without a dummy `??`; compound assignment on a record field in a var and on a map entry; tuple destructuring in `for`; whether a Map parameter is cheap under the copy rule; `pub let`.
8. Counts: 152 lines; GUESS 4, DIFFERS 1, REWRITE 3.

## 9. What I reached for first
`**` (JS/Python → `pow`); `Infinity` (JS → `inf`); `null` (JS/Kotlin → `none`); `!==` (JS → `!=`); `.length` (JS → `.count`, refused by name); `const` (JS/TS → `let`); `forEach`, `reverse()` (JS → loops, `reversed()`); object spread (JS/TS → `.with`); `${...}` (JS → `"{...}"`); regex, `matchAll` (JS → `splitBefore`); `Number` (JS → `toF64`); `Math.*` (JS/Python → bare names, `roundHalfUp`); `shift()` (JS → `removeFirst()` with `?? ""`); `for (const x of xs)` (JS → `for x in xs`); `let [a, b]` (JS → `let (a, b)`); typed lambda `(a: T) -> R =>` (Swift-like, accepted). No Swift `if let` or `guard let` reported.

Note from the leg: it did not read `project/agents/subagent.md` (which CLAUDE.md asks subagents to read) because the brief limited reads.
