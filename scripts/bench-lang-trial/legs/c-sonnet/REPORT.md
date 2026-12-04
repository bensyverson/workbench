# REPORT (draft C, Sonnet): port of Grotesk prims

*Saved by the main thread from the leg's final message: the harness refused the leg's own write of this file ("Subagents should return findings as text, not write report files").*

## 1. Difficulty
**2 of 5.** The draft is small and covers the common cases. The builder `path` became a chain of pure functions (`start(..).lineTo(..).arcTo(..).finish()`), and the dot-call rule made that natural. The hard parts are small gaps: the boolean type's name, call syntax, function types, and top-level `let`. The regex in `fromPathData` needed a hand-written scanner, and JavaScript's `Math.round` needed a rewrite. The float and int separation was clear but needed care in about eight places.

## 2. Per section of the draft
- **Lines and files**: The rule that a line starting with `.` continues a chain made the `band` chains read well. Missing: whether multi-line list, map and call literals continue (assumed yes, since lines end in a comma or open bracket).
- **Numbers**: The no-mixing rule and `int(<x>)` are clear. Documenting that `round` goes away from zero is how the `r1` problem was found. Missing: the types of `pi`, `inf` and `nan`, exponent literals, and the boolean type's name.
- **Calls on a value**: Helped most. It made the builder rewrite obvious. Unclear: whether a field and a function with the same name collide (`F.tan` against `tan`).
- **Strings**: Interpolation, `chars`, `isSpace`, `toF64() -> f64?` and `String(<chars>)` were enough for the scanner. Missing: whether `{ }` takes any expression (used `{r1(p.x)}`).
- **Absence**: `guard let`, `if let .., cond` and `??` fit `finish`, `fromPathData`, `nameOf` and `adv` exactly.
- **Records, enums, unions**: `.with(..)` replaced both the object spread and the in-place `type =` mutation. Missing: whether a field may be named `type`, and whether an optional field without a default may be omitted.
- **Lists and maps**: `slice`, `reversed`, `indexed`, `reduce(init, f)` and `+` matched what was needed. `slice(0, n-1)` replaced `pop()` and avoided an unused result.
- **Variables and functions**: Missing: function-type syntax, call labels, a lambda in a plain `let` with no passing context (avoided), and top-level `let`.
- **Not in the language**: "globals" is ambiguous (see guess 3).

## 3. Guesses (7 lines)
1. `Bool` is the boolean type's name. With nothing said: `bool`, `boolean` or `Boolean`.
2. An optional record field with no default (`Recipe.adv`) may be omitted or must be given. Would have given `none` explicitly.
3. A top-level `let K90: f64 = 0.5523` and `GLYPH_NAMES` are allowed. Would have used a function `fn k90() -> f64`.
4. `inf` is an `f64`, so `Box(x0: inf, .., x1: -inf)` works.
5. `{<expr>}` in a string may hold a call, an index and a field (`{r1(p.x)}`).
6. `cmd = ch` with `cmd: Char?` wraps with no conversion. Would have written an explicit `some(..)`.
7. A call passes arguments by position with no labels. Would have guessed labels like record construction.

Unmarked assumptions: `pi` is `f64`; `min`, `max` and `abs` work on both `f64` and `int`; `d = d + "x"` appends, since `+=` is not listed; `for seg in segments(d)` with `seg.0` works.

## 4. Behavior that differs (2 lines)
1. `numbers`: JS `Number(w)` accepts forms (hex, `Infinity`) that `toF64` may refuse. For `pathData`'s own output (`-12.3`, `45`) they agree.
2. `fromPathData` on malformed input: the original gets `undefined` for a missing number, or throws on `Z` or `L` with no open contour. The port traps on `v[i]`, and `Z` with no open contour pushes an empty contour. Valid path data behaves identically. Forced by no `undefined` and no exceptions.

## 5. Rewrites (8 lines)
1. The `path` builder became `start`/`lineTo`/`arcTo`/`finish` on a node list. Small: call sites keep their shape.
2. The `at` lambda in `band` became the top-level function `onEllipse`. Small.
3. `map(contours, f)` with an object spread became three explicit nested maps with `.with`. Small.
4. The `see` closure in `bounds` became `grow(box, x, y) -> Box`. Medium: the loop threads `b` through.
5. `r1`: `Math.round` became `floor(v * 10 + 0.5) / 10`. Tiny but important: with the draft's `round`, negative halves would change the path-data string.
6. The regex in `fromPathData` became the scanner pair `segments` and `words`. Large: about 50 lines for two regex lines.
7. `GLYPH_NAMES` numeric keys became string keys. Tiny.
8. `v ** 3` became `pow(v, 3.0)` inside a `cubic` helper. A tidy-up, not forced; `pow` kept for bit-exactness.

## 6. Refusals expected
- `boolean` as a type: "unknown type; the boolean type is `Bool`".
- A lambda in a plain `let` with no passing context: "annotate its types or make it a top-level function".
- `cur.pop()` as a statement, if refused: "use the result or `slice`".
- A positional call, if labels are required: "this call needs labels `F:`, ..." with them shown.
- `1e-6`, if exponent literals are not supported: "write 0.000001".
- `x.length` on a string: "use `.chars.count` or `.units.count`" (covered by the draft; not hit).
- `int(ceil(..))`: no compile error, but traps if not whole. The draft should say the checker does not prove wholeness.

## 7. What to change in the draft, most important first
1. Name the boolean type and give the function-type syntax.
2. Say how calls pass arguments: labeled or positional, defaults, skipped arguments.
3. Say whether top-level `let` is allowed, the types of `pi`, `inf` and `nan`, and whether exponent literals exist.
4. Add one placeholder snippet showing a mutating builder rewritten as dot-call functions.
5. Name the `Math.round` pitfall and offer `floor(x + 0.5)`.
6. Add a character-class scan or a predicate `split`, so regex rewrites are shorter.
7. Say whether `{ }` in strings takes a full expression, and whether `pop()` may be used as a statement.

## 8. Counts
Lines: 350. GUESS 7, DIFFERS 2, REWRITE 8.
