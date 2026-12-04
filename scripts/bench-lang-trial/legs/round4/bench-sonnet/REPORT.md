# Round 4, Sonnet: the calculator evaluator again

*Condensed by the main thread from the leg's final message; every guess, difference, rewrite and section 9 and 10 item kept.*

## 1. Difficulty: 2 of 5 (round 3: 3)

Round 4 gave the pieces the port needed: `fails`, `try` and `match`; `inout`; and shortest-decimal printing with `-0` as `0`. The work was restructuring, not guessing:
- the original's three outer mutables became a read-only `Ctx` record plus `steps: inout int`;
- `guarded` takes a body that returns an `Outcome`.

The one thing the draft can't express is catching a stack overflow.

## 2. Per section of the draft

- **Failure:**
  - It mapped directly onto `Fail`, `fail` and `guarded`.
  - Missing: whether `try` can sit inside an expression (`-try f()`, `acc += try f()`, an `if` condition, a lambda body). Writing `let v = try …` every time made the code long.
  - Missing: how to call a function value that fails (`match run() { … }`).
  - Missing: whether a `fails` function may end in `fail(…)` with no `return`.
- **`inout`:** `&steps` passed on fits the counter. "Pass what a call only reads as a plain value" produced the `Ctx` design. `ev` has five parameters.
- **Values:** `var inner = ctx.globals` was a natural copy of `new Map(vars)`.
- **Strings:**
  - `{x}` printing matches `String(x)`.
  - `.units.slice` plus `String(units:)` covers slicing in UTF-16 units.
  - Missing: whether `slice` clamps an end that is out of range.
- **Absence:** narrowing worked. A map read tested directly (`scope[name] != none`) is not stated, but was assumed.
- **Records:** maps in fields and `ctx.funcs[name] = …` are stated, which helped.
- **`match`:** string patterns and `_` worked, and a statement `match` whose block arms all return is exactly JavaScript's `switch`. Missing: whether an arm ending in `fail` counts as returning.
- **Numbers:** literal context was easy. Not stated: `-0 == 0`, and what unary `-` does to `0.0`.
- **Top-level constants:** "a literal, a list, map or record of literals" rules out `Set([…])`, so a list was used.
- **Lambdas:** a lambda with no parameters, `() => { … }`, is not shown.

## 3. Guesses (8)

1. The record is named `EvalResult`, not `Result`, in case it clashes with `.ok`/`.failed`.
2. `words().join(" ")` equals the regex collapse plus trim.
3. `slice` with a negative end (`max` of 0).
4. `units.slice` takes a start and an end.
5. `slice` on units clamps an end that is out of range.
6. `String(units:)` is never `none` for a node's span, so `?? ""`.
7. `parts[0]` on an empty list traps.
8. `.trim().toF64()` for `Number`'s trimming.

## 4. Behavior that differs (4)

1. **`guarded` loses the lines pushed before a failure,** because the body returns its lines only on success. They are always empty at that point for the calculator.
2. **A stack overflow can't be caught.**
3. **`oneLine`:** a cut inside a surrogate pair falls back to a code-point slice.
4. **`Number("")` and `Number("0x10")`** both give `nan`. Not reachable from the grammar.

## 5. Rewrites (12)

- **`Fail`/`fail`** become `fails` and the built-in `fail`.
- **Rest parameters** become a list argument.
- **`?? fail(…)`** becomes a test, then `fail`.
- **`guarded`** takes a body that returns an `Outcome`, the biggest change.
- **The `Set` constant** becomes a list.
- **The outer state** becomes `Ctx` plus `steps: inout int`.
- **`forEach`** becomes `for`.
- **`need`** is dropped for `needKid`.
- **`Math.min(...)`** becomes a fold.
- **`evaluateCalc`'s callback** becomes a lambda returning an `Outcome`.
- **Every `try ev(…)`** is a `let` plus a use (not each marked).

## 6. Refusals expected

- An `if` expression inside a list literal or a call.
- `return match run() { … }`, if a function value that fails can't be called bare.
- Arms ending in `fail`: "missing return".
- `scope[name] != none`.
- `??` mixed with `+` (parentheses were added).
- An empty-map literal in a record constructor.

## 7. What the leg would change

1. **Allow `try` anywhere an expression is**, left to right. The `let v = try …` style tripled the line count where calls nest.
2. Show how to call a function value that fails, with a `guarded`-style example.
3. A way for a failure to carry partial output, or a lambda that can take `inout`.
4. A depth stop the program can catch.
5. Say that a block or arm ending in `fail` needs no `return`.
6. Say how `slice` clamps and what a negative end does.
7. Say what `min()` and `max()` do with `nan`.
8. Show the lambda with no parameters.
9. State `-0 == 0`.
10. Variadics (minor).

## 8. Counts

337 lines (`wc -l`). 8 `GUESS`, 4 `DIFFERS`, 12 `REWRITE`.

## 9. What the leg reached for first

**JavaScript:**

| First wrote | Outcome |
|---|---|
| `...rest` | refused |
| `?? fail(…)` | refused: `fail` is a statement |
| `switch` | `match` |
| `new Set` as a constant | refused; a list |
| `throw`, `try/catch` | refused; `fail`, `match` |
| `i++`, `++steps > N` | split into an increment and a test |
| `Number.isFinite` | `.isFinite` |
| `===` | `==` |
| `forEach` | `for` |
| `.length` | `.count` |

**Swift:** `if let` and `guard let` (refused; `!= none` worked), `func` (wrote `fn`), `inout`/`&` (accepted), `try?` (not used). **Rust:** `Result<f64, String>` (replaced by `fails`). **Python:** `isinstance`, `strip`.

## 10. Failure and `inout`

**`fails` and `fail`:**
- They fit the single `Fail` class.
- Ending a `fails` function in `fail(…)` reads naturally.
- The cost is the marking: nested calls like `-ev(…)` or `pow(base, ev(…))` each become a `let` plus a use, 3 to 4 times as long in those places.

**`try`:**
- Passing a failure up is good.
- The leg wants `-try ev(…)`, `pow(base, try ev(…))` and `acc += try ev(…)`.

**`inout`:**
- It fits the counter.
- `&steps` at every recursive call is noisy; the leg forgot it once.
- It forced the `Ctx` split, since a lambda can't assign and a function type can't carry `inout`.

**`guarded`** needs a body that appends lines. Either a failure carries its partial output (`fails Stopped(message, lines)`), or a lambda may take `inout`.
