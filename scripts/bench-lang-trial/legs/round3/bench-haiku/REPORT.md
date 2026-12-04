# Round 3, Haiku: the calculator evaluator

*Condensed by the main thread from the leg's final message; every guess, difference, rewrite and section 9 and 10 item kept.*

## 1. Difficulty: 4 of 5

The logic is small. The cost is the plumbing for failure as a value and for `inout`:
- Every call that can fail needs a two-arm `match`, and failure is passed up by hand through about ten functions.
- The state the original closes over (the step counter, the variables, the function table) became a `State` record passed as `&st` through every call.

## 2. Per section of the draft

- **Lines and files; Types at a glance; Numbers:** clear, and nothing was missing.
- **Values:** copy on assignment made `var inner = st.vars` a plain copy. Misled: `ev(&st, st.vars, …)` is refused by the overlap rule, so the leg copied to a local first. That is correct but easy to trip on.
- **Calls on a value:** `args.push(v)`, `names.contains(x.r)` and `reduce` were all fine.
- **`inout`:** the one-place rule is clear. Unsaid: whether an `inout` parameter can be passed on as `&st`.
- **Strings:** interpolation, `words`, `join`, `slice`, `trim`, `startsWith` and `toF64` were fine. Nested quotes inside `{…}` are not addressed.
- **Absence:** `if x == none { return … }` was used about ten times. The leg was unsure whether `funcs[name] != none` inside a larger `||` narrows.
- **Records, enums and unions:**
  - The tree record (`k: [Node]`) was clear.
  - Not spelled out: `match` with block arms; whether `match` is an expression.
- **Lists, maps and sets:** unclear whether `Set(<list>)` is a constructor or only a literal. There is no C-style `for` (`while` was used instead).
- **Coming from JavaScript:** has no entry for `new Map(m)` (a copy), or for the C-style `for`.

## 3. Guesses: 9 marked, 3 unmarked

**Marked:**
1. An absent optional field reads as `none` on the host.
2. `words()` covers the same characters as `\s`.
3. `toF64() ?? nan` matches `Number(s)` for decimal tokens.
4. `return match n.r { … }` is an expression.
5. Top-level functions may be mutually recursive.
6. The grammar always gives at least one operand (`parts[0]`).
7. `min` and `max` order −0 against 0 as `Math.min` does.
8. `Set(params).count`.
9. `st.funcs[name] = …` through a map index on an `inout` record.

**Unmarked:**
- Passing an `inout` parameter on as `&st` from inside another function (used everywhere).
- `st.vars[name] = v` inside a `match` arm.
- Narrowing after `if known == none { … }`, where every path in the block returns.

## 4. Behavior that differs

- **`slice`:** `src` slices in code points, not UTF-16 units, and the draft has no way to rebuild a string from `units`.
- **`oneLine`:** its length test counts code points.
- **The `RangeError` catch is gone:** past the host's depth budget, the program traps.
- **Unmarked:** `LineKind` is an enum, not strings. The playground's consumer compares strings.

## 5. Rewrites

**Marked:**
- **Failure:** the `NumOr` union replaces `fail`, `Fail` and `guarded`. About a third of the file is `match`-and-return plumbing, about a dozen `=> { return .failed(message: message) }` arms.
- **Rest parameters:** `kidsOf` and `kidOf` take a list of names.
- **`needKid`** becomes `kidOf` (returning `Node?`) plus `missingKid`.
- **`oneLine`:** the regex becomes `words().join(" ")`.
- **The C-style `for`** becomes `while`.
- **`Math.min(...args)`** becomes `reduce`.

**Unmarked:** the global mutable state becomes a `State` record passed `inout`. This was the largest change of shape.

## 6. Refusals expected

- `ev(&st, st.vars, …)`: overlapping places. The fix is to copy to a `let` first.
- `return match …`: possibly "match is a statement". That would be the first refusal.
- Narrowing after a block with returns nested inside it.
- `Set(params)`.

## 7. What the leg would change

1. **A way to pass a failure up:** "give the value, or return the failure from this function" (a postfix `?`-style form, or `let x = try ev(…)`). This is the biggest cost.
2. **`inout` through recursion:** whether `&p` can be passed on, and whether a field of an `inout` record can be assigned through an index.
3. **A pattern for walking a tree with state that changes,** without a class.
4. **Narrowing after a block** that returns on every path.
5. **`match`:** whether it is an expression, whether arms can be blocks, and whether an arm can take several patterns.
6. **`Set(<list>)`.**
7. **The C-style `for`** in the JavaScript table.
8. **String literals inside `{…}`.**

## 8. Counts

About 250 lines (estimated). 9 `GUESS` (plus 3 unmarked), 3 `DIFFERS` (plus 1 unmarked), 6 `REWRITE` (plus 2 unmarked).

## 9. What the leg reached for first

| First wrote | From | Outcome |
|---|---|---|
| `return match …` | Rust, Swift | unspecified; marked GUESS |
| `_ =>` | Rust | accepted |
| interpolation | | accepted |
| `if` expression | | accepted |
| arrow lambda | | accepted |
| `push` | | accepted |
| `inner[p] = v` | | accepted |
| `Set(params)` | | unclear |
| `[String: f64]()` | Swift | accepted |
| `new Map(vars)` | JavaScript | the copy rule covers it |
| `Math.*` | JavaScript | dropped, per the table |
| `!x.isFinite` | | accepted |
| `indexed()` | | accepted |
| C-style `for` | JavaScript, C | switched to `while` |

## 10. Failure and `inout`

**Failure as a value:**
- It was most of the work: about a dozen identical three-line `.failed` arms.
- The evaluation logic is hard to see.
- The leg wants to bind the success value and return the failure in one step (`?`, or `let x = try ev(…)`).

**`inout`:**
- Workable, but every signature carries `st: inout State` even when it only reads.
- It forced copying to a local before a call (the overlap rule).
- The leg wants a way to read shared state without `inout`.
- Narrowing worked well; keep it.
