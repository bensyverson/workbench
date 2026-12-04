# REPORT (draft A, Haiku): port of Grotesk prims

*Saved by the main thread from the leg's final message: the harness refused the leg's own write of this file.*

## 1. Difficulty: 4 of 5
The arithmetic and data shapes carried across easily. The hard part was the mutation rules. The original's `path()` builder mutates a list it closes over, `done()` changes a node's type in place, `bounds` updates four variables from a closure, and `fromPathData` pushes and uses a regex. The draft gives no idiom for any of these, and it is unclear whether a spread copy counts as a list "made" in the function.

## 2. Per section
- Lines and files: clear. Missing: type alias to a list, `export type`.
- Numbers: `Math` list and `toI32`/`idiv` clear. Missing: `NaN` as a value is not listed; `Number` vs `parseNumber` for "Infinity"/"NaN" not addressed.
- Strings: template rule and `slice`/`codePointAt` fixes helped. Missing: a whitespace split or token helper, and `+=`.
- Absence: `at`, `??`, narrowing helped. The parenthesize rule for `??` with arithmetic is easy to miss (`rec.adv ?? 230 * F.w`).
- Records/tags/unions: spread helped. The computed-key refusal gives no fix, so Map was a guess.
- Lists/maps: the freeze rule and `toReversed`/`with`/`at`/`reduce` helped. `reverse()` names no fix up front. Unclear whether `[...xs]` then `push` is allowed. No fix for push after a pass.
- Variables/functions: the top-level full-types rule made top-level arrows look like they need a form the draft does not show. Missing: function types (helper inlined), `+=`, `let` without initializer.
- Control flow: counting `for`, `continue`, ternary, `for...of` over a string sufficed.
- Also refused: `new Map` listed as allowed, which is how Map was reached for the name table.

## 3. Guesses (4)
- Type alias to a list (`type Contour = PathNode[]`) allowed.
- `pathArc`: `const out: PathNode[] = [...n]` then `push`: a spread copy counts as made in the function.
- `poly`: tuple list `[number, number][]` and tuple destructuring inside a block lambda allowed.
- `poly`: a string literal tag inside a lambda's returned record takes the NodeType from the annotation on `nodes`.

## 4. Behavior that differs (4)
- `numbers`: `split(/\s+/)` also splits tabs and newlines; the port splits only on spaces and drops empty tokens. Round trip fine for pathData's output.
- `numbers`: `Number()` reads "Infinity" and "NaN"; `parseNumber` does not, so a non-finite coordinate reads back as NaN. Breaks the round trip for infinite coordinates.
- `coord`: a missing coordinate is NaN, not undefined. Malformed input only.
- `fromPathData` Z branch: a stray L/C after Z starts an empty contour. Malformed input only.
Not marked: an empty contour in pathData, and a Z with no M, throw in the original and trap in Bench.

## 5. Rewrites (20)
- `path()` builder became `pathStart`/`pathLine`/`pathArc`/`pathDone`, threaded with `let n`. About 20 lines became about 60.
- `done()`: the in-place type change became a copied first node.
- `near`, `rect`, `diag`, `ellipseAt`: top-level arrows became typed declarations; `at` took `cx`, `cy` as parameters.
- `map` helper inlined into `shift`, `shear`, `rot180`.
- `bounds`: closure updates became a list of points and four reduces.
- `signedArea`: `forEach` became an index loop. `poly`: `reverse()` became `toReversed()`.
- `pathData`: `d +=` became `d = d + ...`.
- `fromPathData`: regex loop became a character scanner `segments` plus a loop; `push` became `cur = [...cur, ...]`.
- `closeContour`: `pop` and in-place change became a slice and a copied node.
- `GLYPH_NAMES`/`nameOf`: record with computed-key lookup became `Map` and `get`.
- `shape`: branch-assigned `let`s became consts with ternaries.

## 6. Refusals expected
- Builder with closures assigning: fix should name the threaded-builder idiom.
- Top-level arrow `near = (a, b) => ...`: "top-level needs full types"; fix: a typed `function`.
- `GLYPH_NAMES[ch]`: "computed key lookup refused"; fix: `Map.get`.
- `pts.map(([x, y]) => ...)`: tuple destructuring in a lambda parameter not listed; fix: destructure in the body.
- `d += ...`: compound assignment not listed; fix: `d = d + ...`.
- `Number(s)`: "use parseNumber", which silently changes Infinity/NaN text.
- `split(/\s+/)`: regex refused; fix: split on " " and filter empties, or a whitespace split.
- `cur.push` after `out.push(cur)`: "passed list cannot change"; fix: `[...cur, x]`.

## 7. Changes to the draft, most important first
1. Name the threaded-builder idiom and the list-copy rule, with a short example (a function takes `n: T[]` and returns `[...n, x]`; the caller writes `n = step(n, ...)`).
2. Give every refusal a fix that exists in the draft (`Number()` → `parseNumber` and its Infinity/NaN difference; computed key → Map; a whitespace split).
3. Close the syntax gaps: `+=`, function types, top-level arrow consts, `export type`, a type alias to a list, `let x: T` without an initializer, whether `NaN` is a value.

## 8. Counts
Lines 330. GUESS 4, DIFFERS 4, REWRITE 20.
