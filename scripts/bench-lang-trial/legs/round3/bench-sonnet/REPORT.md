# Round 3, Sonnet: the calculator evaluator

*Condensed by the main thread from the leg's final message; every guess, difference, rewrite and section 9 and 10 item kept.*

## 1. Difficulty: 3 of 5

The logic was easy and the shape was not. The original throws a `Fail` from deep inside a recursive walk. In Bench every call returns a union and every caller passes the failure up by hand, so a short evaluator became about 330 lines. The leg settled on one pattern, repeated at about 15 call sites:

```
let r = ev(…)
if r is .failed { return r }
valueOf(r)
```

Variadics, closures that assign and `forEach` needed rewrites. UTF-16 against code-point indexes was a real trap. The draft says nothing about mutual recursion, `return` inside `match` arms, or `Set(<variable>)`.

## 2. Per section of the draft

- **Failure:** right, and it was the whole design. Missing:
  - how to pass a failure up through loops and nested calls;
  - that without generics a separate union is needed per success type (`Eval`, `Outcome`, `KidResult`).
- **Absence:** narrowing after `if x == none { return … }` was very useful. It was used for every `kidOf` and `ctx.funcs[name]`.
- **`inout`:**
  - It fit the step counter.
  - The overlap rule pushed a split into a read-only `Ctx` passed by value and a separate `steps`.
  - Unsaid: whether `&steps` can be passed on from inside another function. The leg assumed yes.
- **Calls on a value:** chains (`names.contains`, `.trim().startsWith`) read well.
- **Strings:**
  - The task's UTF-16 indexes against `slice` in code points were the main trap.
  - There is no `trimStart`.
  - Nested quotes inside `{}` are not addressed.
- **Numbers:** `toF64() ?? nan` is fine, and the literal rule worked.
- **Records, enums and unions:**
  - `match` on strings with `_` worked.
  - Arms with several patterns (`"Sum", "Term" =>`) are not shown.
  - No example of `match` as a statement with `return` in its arms.
- **Lists, maps and sets:**
  - There is no `Set` from a list variable.
  - There is no spread for `Math.min(...args)`.
  - Assigning a map entry through a record field (`ctx.vars[k] = …`) is unspecified.
- **Variables and functions:**
  - Unclear whether a function type can mention `inout`.
  - "Recursion is allowed" says nothing about mutual recursion or declaration order.

## 3. Guesses (11)

1. `return match …` used as an expression.
2. `_` as an arm in a `match` on a union.
3. `match` as a statement whose block arms `return` from the function.
4. Mutual recursion and use before declaration (`ev`, `evChain`, `evCall`, `evKid`).
5. `pow` equals `Math.pow` bit for bit.
6. `min` and `max` on f64: order −0 below +0, and `nan` if any is `nan`. They are folded with `reduce`, since there is no spread.
7. An `if` expression giving a list literal.
8. `Set(<list variable>)`, to check for duplicate parameters.
9. `slice` with a start past the end gives an empty string.
10. `words()` splits on the same whitespace as `\s`.
11. A lambda `(lines) => calcBody(root, text, lines)` is accepted where `([Line]) -> Ran` is expected, and may capture variables around it.

## 4. Behavior that differs (4)

- **Stack overflow:** the `RangeError` catch can't be kept. A call-depth overrun is a host trap. The 120-call limit keeps its own message, but very deep nesting of parentheses or unary minus is not covered.
- **`oneLine`:** it counts and cuts code points, not UTF-16 units. Only text beyond U+FFFF differs.
- **`Number(s)` against `toF64()`:** `""` and `"0x10"` differ. This is moot for the real grammar.
- **`evChain` with no kids:** the original crashes with a TypeError; the port traps on index.

## 5. Rewrites (6)

- **Failure:** `Fail`, `fail`, `needKid` and `?? fail(…)` become unions plus a `fail` that builds the `failed` case.
- **`...names`** becomes `[String]`.
- **`guarded`:** its closure that pushes onto an outer list becomes a function from lines to a `Ran` record.
- **`src`:** its UTF-16 slice becomes a walk that converts a unit index to a code-point index, then `slice`.
- **`forEach` with assignments** becomes `for (i, st) in stmts.indexed()`.
- **Dispatch:** `"Sum"` and `"Term"` are split into two arms, and `ev` is split into `ev`, `evKid`, `evChain` and `evCall`.

## 6. Refusals expected

- A `match` missing a case or `_`.
- A missing `return` after a `match` whose arms all return.
- `Set(params)` from a variable.
- `ctx.vars[name] = …` through a record.
- `fail(…)` used as a statement with its result unused. This would usefully catch a forgotten `return`.
- A name used before its declaration.

## 7. What the leg would change

1. Say whether functions can be declared in any order and can call each other in a cycle.
2. Show `match` as a statement with `return` in its arms, and arms with several patterns.
3. **Give a way to pass a failure up.** A small `x?` would cut about 15 call sites. At the least, show the `if r is .failed { return r }` pattern.
4. Add `Set(<list>)`, and a way to take the minimum or maximum of a list (`xs.min()`).
5. Say whether a map entry can be assigned through a record field.
6. Add `trimStart`, and a slice in UTF-16 units.
7. Say how nested quotes inside `{}` work.
8. State `pow` against `Math.pow`, and the signed-zero rules for `min` and `max`.
9. Say whether a function type can include `inout`.
10. Call out the cost of a union per success type while there are no user generics.

## 8. Counts

433 lines (`wc -l`), about 330 of them code. 11 `GUESS`, 4 `DIFFERS`, 6 `REWRITE`.

## 9. What the leg reached for first

**JavaScript and TypeScript:**

| First wrote | Outcome |
|---|---|
| `throw new Fail`, `try/catch`, `instanceof` | refused; switched to unions |
| `...rest` | refused |
| `switch` with a combined `case` | `match`, arms split |
| `const` | `let`, accepted |
| `new Map(vars)` | a plain copy, accepted |
| `map.has`, `map.get` | `m[k]` and `contains` |
| `Number()` | `toF64()` |
| `Math.pow`, `Math.sqrt`, `Math.min(...)` | `pow`, `sqrt`, `reduce`; the spread has no form |
| `trimStart()` | not in the draft; used `trim` |
| `.length` | `.count` |
| `${}` | `{}` |
| the ternary | `if` expression |
| three-clause `for` | `while` |
| `forEach` with assignments | refused; `for … in indexed()` |

**Swift:** `inout` and `&` (accepted), `guard let` and `if let` (refused, with the fix), `.num(let v)` (`.num(v)` used).

**Rust:** `?` propagation (nearly written: the biggest gap), `Result<T, E>` (own unions used instead), `match` with `_` (accepted).

**Kotlin:** `val`. **Python:** `isinstance`.

## 10. Failure and `inout`

**Failure as a value:**
- It is honest: every place that can stop is visible.
- The cost is repetition: three lines per call that can fail.
- Without generics there is a union per success type, plus `valueOf` helpers that return a dummy 0 on a failure branch that can't be reached. The checker can't see that smell.
- The leg wants `let v = ev(…)?`, meaning "return the failure if it failed".
- `return r` of the same union type-checked, which helped.

**`inout`:**
- It fit the counter perfectly.
- The overlap rule shaped the design (the context split from the counter), which was a minor and reasonable nuisance.
- It wasn't used for the lines list: returning a `Ran` record was clearer.
- The leg wants it stated that `&x` can be passed on from an `inout` parameter, and whether a function type can carry `inout`.
