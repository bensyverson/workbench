# REPORT (round 2, C1, Haiku)

*Saved by the main thread from the leg's final message, condensed (every guess, difference, rewrite and section-9 item kept).*

## Task 1 (prims.bench)
1. Difficulty 4: the port needed a different shape wherever the original mutates or chains through objects (builder, `see`, in-place reverse, spread-merge map, regex). No pattern given for closures that accumulate state.
2. Per section: newline rules and trailing commas clear. `roundHalfUp` maps exactly to `Math.round`; `inf`/`nan` gave the sentinel a home. Missing: `%` on f64; no exponent operator (used `pow`); `int(...)` on non-finite values. Calls on a value let `path(...).arc(...).line(...).done()` replace the builder; had to check `[Node]`'s type each time. Missing: how inf and nan print. `??`, `if let`, `guard let` all worked. `.with` replaced spread; keyword field `type` accepted. Unclear: `==` against `.CURVE` (wrote `NodeType.CURVE`). No type alias, so `[[Node]]` everywhere. `pub` syntax guessed.
3. Guesses (7): `max(1, int(ceil(...)))`; `(4.0 / 3.0)`; `tan` param renamed `slope` (shadowing unstated); min/max with NaN; how non-finite coordinates print; `GLYPH_NAMES[ch] ?? ch`; `let adv: f64` assigned per branch.
4. Differs (4): `int(...)` traps past 2^31 quarter turns; an empty or malformed contour traps where JS throws; `toF64` vs `Number` (hex); missing coordinates and L/C with no M trap.
5. Rewrites (6): `forEach` to an index loop; ternary to if-return and `reverse()` to `reversed()`; spread-merge map to per-function `.with` lambdas with one function-typed helper; `see` to a list of sampled tuples reduced at the end (biggest change); regex to a char scanner (about 20 lines); `cur = null` to an empty list. The builder became free functions (not marked; about 40 lines of shape changed).
6. Refusals expected: ternary (use `if` expression); `**` (use `pow`); `reverse()`, `shift()` (use `reversed()`, `removeFirst()`); `Infinity`; `null`; `.length`; `===`; assigning a parameter's field or an outer var from a closure.
7. Changes: show how a record advances through a call in a loop and say a caller's value is never changed; `pub` syntax and a type alias; `%` on f64 and `int(...)` on NaN as stated rules; printing inf and nan; shadowing builtins; `??` on map reads; `_` in for-bindings.
8. Counts: 369 lines; GUESS 7, DIFFERS 4, REWRITE 6.

## Task 2 (synth.bench)
1. Difficulty 3: pitch helpers easy; `stepEnv` and `release` mutate the caller's envelope, which Bench cannot express; `order` relies on dictionary reads and a queue.
2. Per section: `.with` and construction covered op and cable. Unclear whether `n.level += ...` on a var record is valid. Enum `Stage` with `.attack` worked. `guard let` and `none` returns covered `orderedOps` and `order`. Map reads return `int?`, so every read needs `?? 0` (the main friction in `order`). `removeFirst` replaced `shift()`. `0..<points` and `while` worked.
3. Guesses (7): compound assignment on a record field in a var; `points` is int; `?? 0` map reads; `removeFirst` for the queue; `_` in a for pattern; f64 `%` with the dividend's sign; `find()` optional dropped with `if let`. Without guidance: `[:]` and `indegree[to] += 1`.
4. Differs (2): an edge to an unknown name gets an entry and can be emitted (JS keeps NaN and never emits it), so the output could differ; `noteName` traps on non-finite or out-of-range notes.
5. Rewrites (2): `release` returns the new Env; `stepEnv` returns `(Env, f64)` and `shape` carries the envelope forward, copying a record per sample.
6. Refusals expected: `.length`; `shift()`; `indegree[to] += 1` on an optional read (should give `(indegree[to] ?? 0) + 1`); ternary and `null`; `pub`.
7. Changes: show how a stateful value advances in a loop; a map-update idiom `m[k] = (m[k] ?? 0) + 1`; `_` in for patterns; f64 `%` and the non-finite rule.
8. Counts: 204 lines; GUESS 7, DIFFERS 2, REWRITE 2.

## 9. What I reached for first
Task 1: `**` (JS → `pow`); ternary (JS → if-return); `Infinity` (JS → `inf`); `reverse()` (JS → `reversed()`); object spread (JS → `.with`); `forEach` with return (JS → for-in and `continue`); `null` (JS → empty list); `Math.round`/`Math.PI`/`Math.tan` (JS → `roundHalfUp`, `pi`, `tan`); regex and `matchAll` (JS → scanner); `===` (JS → `==`); `.length` (JS → `.count`); JS `for` loops (→ `for … in`, `1..<n`); builder object (JS → chained free functions); object literal (JS → `Node(x:, y:, type: .LINE)`); `body += ch` with a Char (→ `String([ch])`).
Task 2: `shift()` (JS → `removeFirst()`); `{}` and `indegree[to] += 1` (JS → `[String: int]()` and `?? 0`); ternary and `null` (JS → if-return and `none`); `undefined` (JS → `none`, `if let`); `===` (JS → `==`); `Math.*` (JS → bare names); `let (x, y) = t` (Swift/Rust, accepted); `guard let … else { return none }` (Swift, accepted); `[]`/`[Node]()` (Swift, accepted); `let adv: f64` assigned per branch (Swift/Kotlin, accepted but unsure).
