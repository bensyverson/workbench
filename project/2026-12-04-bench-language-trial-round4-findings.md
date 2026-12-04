# Findings: Bench language trial, round 4

*2026-12-04, session 42, leaf `6OR9EX`. [Round 4's draft](../scripts/bench-lang-trial/drafts/round4/bench.md) is round 3 with failure as `fails` / `fails <E>`, `fail` and `try` (Ben's ruling, [round 3's findings](2026-12-04-bench-language-trial-round3-findings.md)), the `inout` pattern, `match` as an expression, any declaration order, and round 3's gaps. The same task as round 3, the calculator evaluator, so the two rounds compare: Sonnet and Haiku, fresh legs. Ports and reports: `scripts/bench-lang-trial/legs/round4/`.*

## The numbers

Counts with `grep -c` over each `calc.bench`:
- **Failure plumbing:** `return .*failed|is \.failed`;
- **`try`:** `\btry `;
- **marks:** `GUESS:`, `DIFFERS:` and `REWRITE:`.

Lines with `wc -l`.

| Leg | Difficulty | Lines | GUESS / DIFFERS / REWRITE | Failure plumbing | `try` lines | Correct on valid input |
|---|---|---|---|---|---|---|
| Sonnet, round 3 | 3 | 433 | 11 / 4 / 6 | 11 | 0 | yes |
| **Sonnet, round 4** | **2** | **337** | **8 / 4 / 12** | **0** | 31 | yes |
| Haiku, round 3 | 4 | 341 | 9 / 3 / 6 | 34 | 0 | yes |
| **Haiku, round 4** | **4** | **287** | **4 / 4 / 7** | **1** | 30 | yes |

What I checked by hand in both round 4 ports:
- every failure message and the plural;
- the step limit (incremented, then `> 200000`) and the depth limit (`> 120`);
- the `Sum`/`Term` loop's pairing of operators and operands (Haiku's `parts[1 + 2k]`, `parts[2 + 2k]`);
- turning −0 into 0;
- a function body seeing the globals plus its parameters.

Both keep the behavior, with the differences marked: slicing at a lone surrogate, the `RangeError` catch becoming a depth trap, and `guarded` losing lines before a failure (empty in this task).

## What changed

**The plumbing is gone:** from 11 and 34 lines to 0 and 1. The ports are 22% (Sonnet) and 16% (Haiku) shorter, and guesses fell from 11 to 8 and from 9 to 4. Sonnet's difficulty fell from 3 to 2. Haiku's stayed at 4, and it named the reason: each `try` had to be a `let` on its own line.

## What the legs want next

### 1. `try` anywhere an expression is (both legs, ranked first)

The draft showed only `let <v> = try <call>`. So both legs wrote about 30 `try` lines where the original nests calls: `-ev(…)`, `Math.pow(base, ev(…))`, `acc += ev(…)`, `args.map((a) => ev(a, …))`. Haiku turned a `map` into a loop to avoid a `try` inside a lambda.

**Recommended: `try` is a prefix on any call, in any expression, evaluated left to right.** That includes `return try …`, arguments, and the body of a lambda whose function type `fails`. This is Swift's rule. It keeps what matters, that every place a failure can leave is marked, and it costs nothing in lowering. Passed over: `try` only in a `let`, which is the friction measured here.

### 2. `?? fail(…)` (both legs reached for it)

The original writes `kidOf(…) ?? fail(…)`, and both legs tried to keep it.

**Recommended: `fail(…)` is also an expression of a type that never gives a value,** like Swift's `Never`. It fits anywhere: `let <k> = <x> ?? fail("<message>")`, or an `if` arm. A block or `match` arm that ends in `fail` then needs no `return`, which Sonnet asked to have stated. Passed over: an `orFail` function (one more name for the same thing).

### 3. `fails <E>` found its first use unprompted

To keep `guarded`'s "lines so far" on failure, Sonnet proposed `fails Stopped(message, lines)`, a failure that carries a record. That is exactly the typed form Ben ruled, reached for without being shown. The draft should show it.

### 4. `inout` is noisy but sound

- `&steps` at every recursive call. Sonnet forgot it once while writing (a checker would refuse that).
- Haiku asked to carry all the changing state as one `inout` record, which the draft already allows. It didn't because the draft's pattern line ("pass what a call only reads as a plain value…") showed only a single counter.

Fix: show both halves in the pattern:

```
fn <walk>(<n>: <Node>, <ctx>: <Ctx>, <st>: inout <State>) -> <R>
```

Here `<ctx>` is read-only (by value) and `<st>` holds everything that changes.

### 5. A bug in the draft's own notation

Haiku first wrote `0..<n` (right), then "corrected" it to `0..<<pairs` from the draft's `0..<<n>`: the placeholder's `<` runs into the operator. `Set<<T>>` has the same problem. Fix: write those two with spaces (`0 ..< <n>`, `Set< <T> >`) and say that the spaces are optional.

### 6. Smaller gaps

- **Lists and strings:** what `slice` does when an index is past the end or negative.
- **Numbers:** `-0 == 0`.
- **Lambdas:** one with no parameters, `() => …`.
- **Constants:** a `Set` as a top-level constant (both legs used a list).
- **Failure:** calling a function value that fails, as `match <f>() { … }`.
- **A depth stop the program can catch (Sonnet):** declined. A trap stays uncatchable by design (principle 3). The evaluator's own depth counter already gives its message, and only "nested too deeply" for parentheses (the original's `RangeError`) is lost, which the leg marked.

## Recommendation

1. **Adopt 1 to 5 in round 5.** They refine Ben's rulings without changing them.
   - `try` in any expression, and `fail` as an expression that never gives a value: both are Swift's own rules for its typed throws.
   - The rest are documentation and notation.
2. **Then task 4, the PEG runner** (`peg-run.js` plus the branch in `analyze.js`), on round 5, with Sonnet and Haiku. Its caller branches on what kind of failure happened (a syntax error with a position, or gave up), which tests `fails <E>` where it matters.
