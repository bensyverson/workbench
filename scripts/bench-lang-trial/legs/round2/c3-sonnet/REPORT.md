# REPORT (round 2, C3, Sonnet)

*Saved by the main thread from the leg's final message, condensed (every guess, difference, rewrite and section-9 item kept).*

## 1. Difficulty
Task 1: 3/5. Mostly mechanical; four forced shape changes (builder, assigning closure `see`, regex, `Infinity` sentinel), each with a clear fix in the draft. One real gap: `splitBefore`'s exact output. Task 2: 2/5. `release` and `stepEnv` mutate; the draft's only answer is "return a new copy", easy to write but a worry for the hot path.

## 2. Per section
- Lines and files: no semicolons and leading-`.` chains worked. Missing: whether `} else if` must share a line; where `pub` goes.
- Types: clear.
- Numbers: literal adaptation and named rounding (`roundHalfUp` is exactly `Math.round`) helped. Still wrote `1.0`, `3.0` where unsure the rule reaches a function argument (`max(1, ceil(..))`, `pow(2, ..)`). Missing: `%` on `f64` (avoided); `min`/`max` with NaN.
- Calls on a value: made the builder rewrite trivial. Missing: name clashes with built-ins or locals (`tan`, `map`).
- Strings: `{expr}` and shortest-decimal printing (`-0` prints `0`) made pathData exact; `splitBefore`, `words`, `slice`, `toF64`, `chars` gave a regex-free parser. Missing: `splitBefore`'s exact output; whether `{x}` ever uses exponent form.
- Absence: good. Narrowing after `if x == none { break }` worked for `removeFirst` and `find`; "put a call in a let first" clear. Missing: whether `int? == int` compares directly (avoided with `?? 0`).
- Records, enums, unions: `.with` and `xs[i].field = v`; values removed the aliasing worry. Missing: whether `==` against a bare `.CASE` works outside a field position.
- Lists and maps: `indexed`, `reduce`, `get`, `removeFirst`, `reversed`. Missing: `m[k] += 1` (used `(m[k] ?? 0) + 1`).
- Variables and functions: `let x: T` with no value suited `adv`; lambda typing clear. Missing: passing a top-level function by name.

## 3. Guesses
Task 1 (4): `pub` before `fn` and `let`; `pow(base, exp)` with floats, no `**`; `min`/`max` follow IEEE with `inf`, NaN gives NaN; `splitBefore` gives no empty first piece and keeps the cut character.
Task 2 (3): `pub` placement; `points` is `int`; `KEYS_*` are `int`.
Unmarked: `} else if` on one line; `let (ox, oy) = f()` from a lambda result; lambdas in `map`/`filter` reading outer variables.

## 4. Behavior that differs
Task 1 (4): `int(NaN)` traps in `arc` (original loops zero times); `toF64` vs `Number` on `0x10`, `Infinity`, `""`; reading past `v` gives `nan` (original `undefined`); L or C before M pushes onto an empty list.
Task 2 (2): an edge to an unknown name counts from 0 (original NaN); `noteName` traps on NaN or out-of-range.

## 5. Rewrites
Task 1 (8): builder to a `Path` record plus `path`, `l`, `arc`, `done` (call sites identical); `poly` lambda reads `.0`/`.1`; `mapNodes` returns a whole Node via `.with`; `tan` param to `slope`; `see` takes and returns a Box; `Infinity` to `inf`, four vars to one Box; regex to `splitBefore` + `words` + `toF64` (about 15 lines); GLYPH_NAMES string keys.
Task 2 (6): `release`/`stepEnv` return a new Env (`e = release(e)`); `indegree[to] += 1` to `(m[k] ?? 0) + 1`; `removeFirst` opened by testing via a `let`; `noteName` `%` on int and octave via `floor`; `orderedOps` loops since `find` is optional; the copy note on `stepEnv`.

## 6. Refusals expected
`**` (use `pow`); bare `round`; literal `1` in `max(1, <f64>)` ("write 1.0" if literals don't reach arguments); `int(max(..))` on a non-whole value; `return if … { out } else { none }` widening to `[String]?`; an expression-bodied `fn` without `return`.

## 7. Changes to the draft
1. Say how an in-place hot path is compiled: `e = step(e)` should lower to an in-place write; otherwise "same on a GPU" can mean per-sample copies. The biggest design worry.
2. Pin down `splitBefore` with a placeholder example.
3. A map-update idiom (`m[k] ?? <default>`, or `m.update`).
4. Whether literals reach function arguments.
5. Which built-in names a local may reuse.
6. `%` on `f64`.
7. Where `pub` goes.
8. Passing a top-level function by name.
9. `==` on an enum against `.CASE`.
10. `min`/`max` with NaN; shortest-decimal form for huge floats.

## 8. Counts
prims.bench 310 lines: GUESS 4, DIFFERS 4, REWRITE 8. synth.bench 149 lines: GUESS 3, DIFFERS 2, REWRITE 6.

## 9. What I reached for first
JavaScript: `export fn`/`export const` (→ `pub`, guessed); `**` (→ `pow`); `Math.max`, `Math.abs` (→ bare `max`, `abs`); `.length` (→ `.count`); `Infinity` (→ `inf`); `x += 1` on a map entry (→ `?? 0`); `.push(a, b, c)` (accepted); `.shift()` (→ `removeFirst()`); `Math.round` (→ named rules); regex (→ `splitBefore`); `const` (→ `let`/`var`); `forEach` (→ `for … in`); ternary (→ `if` expression); backtick templates (→ `"{x}"`); assigning closure (refused); `return null` (→ `none`); `([x, y]) =>` (rewritten); `reverse()` (→ `reversed()`).
Swift: `0..<n`, `.with`, `indexed`, leading-dot members, `fn … ->` (the draft's own, accepted); `guard let` (nearly wrote it; the draft narrows instead); trailing-closure `x.map { … }` (not accepted).
Rust: `let mut` (→ `var`); `Option`/`Some`/`None` (→ `T?`, `none`); `match` (nearly used, chose `if` chains to avoid guessing arm syntax); `struct` (→ `record`); `for (_, to) in edges` (not in draft → `edge.1`).
Python: `len` (→ `.count`); `round` (refused); `enumerate` (→ `indexed()`); `None` (→ `none`).
Kotlin: `?:` (→ `??`); `listOf` (→ literals).
