# Findings: Bench language trial, round 3

*2026-12-04, session 42, leaf `C6vYki`. One draft, [round 3's `bench.md`](../scripts/bench-lang-trial/drafts/round3/bench.md): C3 revised with [the foundations rulings](2026-12-04-bench-language-foundations.md) and round 2's gaps. Sonnet and Haiku each ported a routine of a new shape, the language playground's calculator evaluator ([task 3](../scripts/bench-lang-trial/task-calc.md): `evalkit.js` and `eval-calc.js` without the stack code). It walks a recursive tree, reports failure by throwing, and counts steps in a closure that changes them. Ports and reports: `scripts/bench-lang-trial/legs/round3/`.*

## The numbers

Counts with `grep -c "<MARK>:" scripts/bench-lang-trial/legs/round3/<leg>/calc.bench`. Lines with `wc -l`. "Failure plumbing" counts lines matching `return .*failed|is \.failed`. The original's two files are about 160 lines.

| Leg | Difficulty | Lines | GUESS / DIFFERS / REWRITE | Failure plumbing | Correct on valid input |
|---|---|---|---|---|---|
| Sonnet | 3 | 433 | 11 / 4 / 6 | 11 (plus a `valueOf` helper per success type) | yes |
| Haiku | 4 | 341 | 9 / 3 / 6 (plus 3 guesses, 1 difference and 2 rewrites it listed but didn't mark) | 34 | yes |

What I checked by hand in both ports:
- every failure message, including the plural in "takes 1 argument";
- the step limit (incremented before the test, `> 200000`) and the depth limit (`> 120`);
- turning −0 into 0;
- a function body seeing the global variables plus its parameters (the original's `new Map(vars)`).

Both keep the original's behavior. Where they differ from it, they marked it: slicing in code points against the task's UTF-16 indexes, and the `RangeError` catch, which becomes a depth trap.

## What the legs found

### 1. Passing a failure up is the cost (both legs, unprompted)

- **The cost in each port:** both legs carried every failure by hand.
  - Haiku: a third of its file is identical `.failed` arms.
  - Sonnet: the same three lines at about 15 call sites, with three unions (one per success type) and `valueOf` helpers that return a dummy 0 on a branch that can't be reached.
- **What each asked for:** a way to "give the value, or return the failure from here". Sonnet nearly wrote Rust's `?`, and Haiku proposed `let x = try ev(…)`. Both ranked it first.
- **The logic is hidden:** "the actual evaluation logic is hard to see" (Haiku).

This is the trigger the foundations doc set for propagation ("if round 3's legs show propagation pain"). It is also the first port to meet the generics trigger. Without user generics, a union per success type is the only way to carry a value or a failure, which is why Sonnet ended up with three unions. **A message-only failure built into the language serves the evaluator without generics**, which fits Ben's preference for the smaller surface (a call below).

### 2. `inout` fits a counter; state that is shared needs a stated pattern

- The step counter as `steps: inout int` "fit perfectly" (Sonnet).
- **Unsaid in the draft, and both legs needed it:** passing an `inout` parameter on to another call as `&<p>`. Haiku did it everywhere without marking it.
- **The overlap rule shaped both designs:**
  - Sonnet split a read-only context, passed by value, from the counter.
  - Haiku threaded a whole `State` record as `&st` through every signature, and so had to copy `st.vars` to a local before calling `ev(&st, <vars>, …)`.

  Both are correct. Sonnet's is the pattern to teach: **pass what a call only reads by value, which costs nothing until it is changed, and only what it changes `inout`.** Haiku asked for exactly that ("a way to read shared state without `inout`") without seeing that the draft already allows it.
- Also unsaid: whether a function type can carry `inout`, and assigning a map entry through a field of an `inout` record (`st.vars[k] = v`).

### 3. Gaps in the draft (cheap)

- **`match`:**
  - whether it is an expression (`return match …`), which both legs wrote;
  - block arms that `return`;
  - an arm with several patterns (`"Sum", "Term" =>`);
  - whether a function needs a final `return` after a `match` whose arms all return.
- **Declaration order:** whether functions may come in any order and call each other in a cycle. Both legs needed it.
- **Narrowing** after a block that returns on every path, not only a single `return`.
- **Library:**
  - `Set(<list>)` (both legs);
  - the minimum or maximum of a list, since there is no spread for `Math.min(...args)`;
  - `trimStart`;
  - a slice in UTF-16 units, or a string rebuilt from `units`.
- **Strings:** whether a string literal may appear inside `{…}`.
- **Numbers:** `pow` against `Math.pow`, and how `min` and `max` order −0 and +0.
- **Coming from JavaScript:** entries for `new Map(m)` (a copy is just assignment) and the three-clause `for` (`while`, or a range).

### 4. What legs reached for first

JavaScript again, in both: `throw`/`try`/`catch`, `instanceof`, rest parameters, `switch`, `forEach`, `Math.*`, `trimStart`, the three-clause `for`. The draft's table caught most of them. Two newer pulls:
- Rust's `?`, Sonnet's biggest gap;
- `match` as an expression (Rust, Swift), which both legs wrote.

## Recommendation

> **Ruled 2026-12-04 (Ben), and recommendation 1 revised before the ruling.** Ben asked whether a message alone lets a caller know how to handle a failure ("The typed errors in Swift allow branching"). It does not: branching on a message means comparing strings, and an outcome kept as a union got no `try`. So the failure carries a value of a type the function names, with a message as the default: `fails` (a `String`) or `fails <E>` (an enum, union or record), `fail(<e>)`, and `try <call>` only where the enclosing function fails with the same type. To pass on a failure of another type, the code converts it explicitly, with `match`. There is no hierarchy, no `any Error` and no `do`/`catch`. Ben: "Yep, that sounds pretty good." Built into [round 4's draft](../scripts/bench-lang-trial/drafts/round4/bench.md).

1. **Ben's call: a small built-in way to fail.** The smallest form that serves the evaluator:

   ```
   fn <name>(<args>) -> <T> fails       // may fail with a message
   fail("<message>")                     // returns the failure to the caller
   let <v> = try <call>                  // in a `fails` function: the value, or pass the failure up
   match <call> {                        // anywhere else: handle it
     .ok(<v>) => …
     .failed(<message>) => …
   }
   ```

   - **Message only:** there are no error types, no conversions and no `do`/`catch`. An outcome a caller must tell apart stays a union, as today.
   - **`try` as a prefix, not `?`:** `?` already means absence in `?.` and `??`, and JavaScript's `try` needs a block, so `try <call>` makes no false promise.
   - **`throw` is refused, with the fix `fail(…)`.** JavaScript's `throw` can be caught anywhere up the stack. Bench's failure goes back only through calls marked `try`.
   - **Lowering:** a tagged return and a branch on every backend, with no unwinding.
   - **What it would cut:** about a third of Haiku's port and all of Sonnet's helper unions.

   Passed over:
   - **A postfix `?` on any union with an `ok` case:** it needs a convention or generics, and it collides with `?.` and `??`.
   - **Typed failures:** Ben prefers a smaller surface than Swift's.
   - **Nothing:** both legs ranked this cost first.
2. **State the `inout` pattern in the draft:** pass on `&<p>`; pass a read-only part by value; and say that a function type can't carry `inout`, the smallest rule.
3. **Fill section 3's gaps.** The ones that change the language rather than its docs:
   - `match` as an expression;
   - arms with several patterns;
   - any declaration order, with mutual recursion;
   - `Set(<list>)` and `<xs>.min()` / `<xs>.max()`.
4. **Next test:** with the failure call settled, rerun task 3 on the revised draft (Sonnet and Haiku), and count the plumbing lines again.
