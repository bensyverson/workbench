# Round 4, Haiku: the calculator evaluator again

*Condensed by the main thread from the leg's final message; every guess, difference, rewrite and section 9 and 10 item kept.*

## 1. Difficulty: 4 of 5 (round 3: 4)

The logic is small. The failure and `inout` rules shaped every function:
- each of the roughly 15 calls that can fail needs its own `let` plus `try`;
- the state (the step count, the globals, the functions) is threaded through by hand.

## 2. Per section of the draft

- **Lines and files, Numbers:** clear. The literal rule made `0` and `1` f64 without casts.
- **`inout`:** the central pain. `&steps` goes at every recursive call. Unsaid: whether `steps += 1` works on an `inout` int (GUESS).
- **Strings:** `String(units:)` returning an optional needed `?? ""` (DIFFERS). The leg stored `s.units` in `Ctx` so it isn't recomputed.
- **Absence:** `let found = scope[name]`, then `if found != none { return found }`, was the cleanest pattern. Narrowing after `if x == none { fail(…) }` worked.
- **Records:** `ctx.globals[name] = v` on a `var` was "a pleasant surprise".
- **Lists, maps and sets:** clear. A `Set` can't be a top-level constant, so a list was used.
- **Variables and functions:** a statement `match` whose block arms return is clear.
- **The JavaScript table:** no rows for `Map.has`, `Map.get` or building a `Set`.
- **The range placeholder (main thread's note):** the draft's `0..<<n>` read as `0..<<n`. The leg first wrote `0..<n` (right), then "corrected" it to `0..<<pairs` (wrong). This is a bug in the draft's notation, not in the leg: the placeholder's `<` runs into `..<`.

## 3. Guesses (4)

- **`oneLine`:** whether `\s` matches Bench's whitespace.
- **`steps += 1`** on an `inout` int.
- **`args.reduce(args[0], (acc, x) => min(acc, x))`** for `Math.min(...args)`.
- **`toF64() ?? nan`** for `Number(…)`.

## 4. Behavior that differs (4)

- **`src`:** a lone surrogate gives `""`.
- **`oneLine`:** a lone surrogate at the cut gives `""`.
- **The `RangeError` catch** becomes a depth trap.
- **A node with no children:** an index trap where the original had a TypeError.

## 5. Rewrites (7)

- **`Fail`/`fail()`** become `fails String` and `fail(…)`.
- **The closure state** becomes a `Ctx` record, plus a separate `steps: inout int`.
- **`BUILTINS`** becomes a list.
- **Variadic names** become `[String]`.
- **`guarded`** is replaced by `okResult` and `failedResult` plus a `match`. The lines list is always empty on failure, so "the lines so far" is dead code.
- **`oneLine`:** `words()` instead of the regex.
- **The `switch`** becomes a `match` on strings. About 40% more lines, because each call that can fail needs `let` and `try`.

## 6. Refusals expected

- `return try ev(…)` (avoided).
- `try` inside an argument or a lambda (avoided, so `args` became a loop).
- `fail` used as a name.
- `Set` as a top-level constant.
- Quotes inside a braced string.

## 7. What the leg would change

1. **`try` anywhere a value appears:** arguments, `return`, and lambdas whose type fails.
2. **State carried as one `inout` record.** (The draft already allows it: main thread's note.)
3. A generic `Result`, or a `match` that gives a value, so a `guarded`-shaped helper is written once.
4. **`fail(…)` in an expression, for `?? fail(…)`.**
5. A `Set` as a top-level constant.
6. What `slice` on a list does out of range.

## 8. Counts

287 lines. 4 `GUESS`, 4 `DIFFERS`, 7 `REWRITE` (`wc -l`, `grep -c`).

## 9. What the leg reached for first

- **Accepted:**
  - arrow lambdas, `filter`/`find`/`reduce`/`map`/`join`/`trimStart`/`startsWith`, `.count`;
  - `[String: f64]`, `String?`;
  - `Set(params)`, `.isFinite`, `pow`/`**`;
  - narrowing, `for (i, p) in indexed()`, `var`, `fn`.
- **`try` as a prefix (Swift):** accepted in a `let`. The leg nearly wrote `return try`.
- **`..<` ranges (Swift):** first `0..<n` (right), then misled by the placeholder.
- **Rust naming** (`Result`, `.ok`/`.failed`): the draft's `match`.

## 10. Failure and `inout`

**Failure was the hardest part:**
- `fails String` fits the messages, and `try` is clear once understood.
- Only in a `let`, though, so each call that can fail costs two lines and can't sit in an argument or a lambda. That turned `args.map(…)` into a loop.

**`inout`** is needed for the counter and is noisy at every call.

**What the leg wants:**
- `try` anywhere a value is, including lambda bodies;
- state carried as one `inout` record;
- a generic `Result`, or a `match` that gives a value;
- `?? fail(…)`.
