# REPORT (round 2, C1, Sonnet)

*Saved by the main thread from the leg's final message, lightly condensed (lists kept, prose shortened).*

## 1. Difficulty
- Task 1: 3/5. Work was three forced rewrites: scanner for the regex, a Box threaded through `bounds`, chained functions for `path`. Dot-call made the builder almost free.
- Task 2: 2/5. Only forced change: `release` and `stepEnv` return new values; a mutating step with a tuple return is the awkward part.

## 2. Per section
- Lines and files: clear; top-level typed `let` map worked for GLYPH_NAMES.
- Numbers: literal adaptation and named `roundHalfUp` helped. Missing: `%` on `f64` (noteName); whether `roundHalfUp` is a function or method; whether `pow(v, 3)` takes a bare `3` (wrote `3.0`). A whole `f64` printing without `.0` is exactly what pathData and noteName needed.
- Calls on a value: best section. Unstated whether a user name may shadow a builtin (`tan`, `map`); renamed `tan` to `slope`.
- Strings: `splitBefore`, `words()`, `toF64()`, any expression in braces helped. Missing: `slice(a, b)` exact meaning.
- Absence: the `??` parenthesis rule caught `rec.adv ?? 230 * F.w`. Unclear whether `indegree[n] == 0` compares an optional with an int; wrote `(indegree[n] ?? -1) == 0`.
- Records, enums, unions: `.with(...)` replaced spread; `out[0].type = .CURVE` through a list; exhaustive `match`. Missing: `pub` placement on record/enum, a type alias for `[Node]`.
- Lists and maps: `indexed()`, `reduce(init, f)`, `removeFirst()`, ignorable `pop()` helped. Unclear: `for (_, x) in …`, whether `if let` needs `else`, `flatMap` over optionals, empty-map spelling.
- Variables and functions: used `var` with a dummy value instead of `let x: T`; lambda tuple-return grammar `-> (f64, f64) =>` unclear.

## 3. Guesses
Task 1 (9): `int(max(1.0, ceil(...)))`; `if let last = out.last, last.type == .CURVE && near(...)`; a lambda with a tuple return type reading cx, cy; `inf`/`-inf` as starts; `pow(v, 3.0)` for `**`; `roundHalfUp(x)` call form; text before the first command skipped; `slice(1, count)` half-open; `_` arm for the `Z` else.
Task 2 (8): `points` is `int`; empty map `[String: int]()`; an edge into an unknown name is ignored (same effect as the original's NaN); optional cannot be `==` to an int, so `?? -1`; `if let` without `else`; `%` on `f64`; `roundHalfUp` call form and whole floats print without `.0`; keyboard constants are `int`.
With no draft: a mutable builder object, closures assigning in loops, `Math.round`-style names, `x ?? null`, `**`.

## 4. Behavior that differs
Task 1: `toF64() ?? nan` vs `Number` (hex); missing numbers trap; L/C/Z before M acts on an empty contour. Task 2: `noteName` traps in `int(...)` for a NaN or infinite note (original printed "undefined"). Main paths (pathData, bounds, shape, order) should match exactly.

## 5. Rewrites
Task 1 (8): path builder to dot-chained functions (call sites nearly unchanged); points as tuples; `map` helper to three `.with` maps; `tan` param to `slope`; `see` to `see(Box, x, y) -> Box`; `Infinity` to `inf`; `cur = null` to empty list; regex to `splitBefore` + `words()` + `toF64()` (about 30 lines).
Task 2 (4): `release` returns a new Env; `stepEnv` returns `(Env, f64)` and `shape` threads `step.0`/`step.1`, copying the record per sample ("a real speed concern for audio"); `order` uses `[String: int]`, tuples, returns `none`; `orderedOps` loops with `if let` since `find` is optional.

## 6. Refusals expected
Bare `round` (use the named rules); int+f64 mix; `int(max(...))` traps at run time; `??` with arithmetic unparenthesized; `indegree[n] == 0` on an optional; an assigning closure (name the variable, say return a new value); a parameter named `tan`; lambda tuple return type parse; non-exhaustive `match`; `_` in a `for` tuple pattern.

## 7. Changes to the draft
1. How to change a caller's record (performance): `inout`, or state that tuple-return is the idiom and its cost.
2. Show rounding functions and `pow` with call syntax.
3. `%` on `f64`.
4. `slice(a, b)` exact meaning; what `splitBefore` returns for a leading empty piece.
5. `_` in tuple patterns.
6. `==` between an optional and a plain value; whether `if let` needs `else`.
7. User functions sharing a builtin's name.
8. `flatMap` with optional-returning functions.
9. Empty-map literal; a type alias.
10. Lambda grammar for a tuple return type.
11. Whether `3` in `pow(v, 3)` is an `f64`.

## 8. Counts
prims.bench 294 lines: GUESS 9, DIFFERS 2, REWRITE 8. synth.bench 149 lines: GUESS 8, DIFFERS 1, REWRITE 4.

## 9. What I reached for first
`Math.round` (JS, refused → named rules); `**` (JS, not in draft → `pow`); object spread (JS → `.with`); assigning closures (JS, refused); builder object with methods (JS → dot-call); `?? null`, `=== undefined`, `null` (JS/TS → `none`); regex, `matchAll`, `split(/\s+/)` (JS → `splitBefore`, `words`); `.length` (JS → `.count`); C-style `for` (wrote `0..<n` at once); `forEach` with return (→ `continue`); `let adv;` (→ `var adv = 0.0`); `x.sin()` (Rust/Kotlin, allowed); `if (c)` parentheses (JS, not needed); tuple destructuring (Swift/Rust, accepted); **`inout` (Swift, not accepted: the biggest gap in task 2)**; `guard let … else { continue }` (Swift, unsure); `switch … default:` (JS/Swift → `_`); template `${}` (JS → `{}`); `.with` (Rust/Kotlin, accepted); `1e-6` accepted, `Number` → `toF64`, `Math.PI` → `pi`.
