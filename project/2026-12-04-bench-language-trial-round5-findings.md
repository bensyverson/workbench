# Findings: Bench language trial, round 5

*2026-12-04, session 43, leaf `m6U61N`. [Round 5's draft](../scripts/bench-lang-trial/drafts/round5/bench.md) is round 4 with [its recommendations](2026-12-04-bench-language-trial-round4-findings.md) adopted (`try` in any expression, `fail` as an expression that never gives a value, the `inout` pattern with one state record, `fails <E>` carrying data, spaced placeholders, the smaller gaps), plus three core items from the modules probe (union patterns by field name, top-level constants computed before the run, `[]` where typed). Task 4 is new: the playground's PEG runner and the branch of `analyze` that reads its result (`task-peg.md`), so a caller branches on the kind of failure. Ports and reports: `scripts/bench-lang-trial/legs/round5/`.*

## The numbers

Marks with `grep -c` over each `peg.bench` (`GUESS:`, `DIFFERS:`, `REWRITE:`); lines with `wc -l`.

| Leg | Difficulty | Lines | GUESS / DIFFERS / REWRITE | Correct on the spots checked |
|---|---|---|---|---|
| Sonnet | 3 | 451 | 12 / 5 / 9 | yes |
| Haiku | 5 | 500 | 10 / 3 / 12 | yes, but sorts the expected list by code point where the original sorts by UTF-16 unit (marked GUESS) |

What I checked by hand in both:
- the caret: one space per UTF-16 unit, a tab kept, as the original's `/[^\t]/g` does;
- the expected list: sorted, cut after 8 with `", …"`;
- `lineCol`: only `\n` ends a line, and a surrogate pair is one column;
- the two failure kinds reaching `parseInto`'s branch.

The task is harder than task 3, and the scores show it. These numbers don't compare with round 4's, since the task changed.

## What round 5's changes did

- **`fails <E>` where the caller branches works.** Both legs made a `Failure` union (a syntax error with its place, and gave up), and both called the result clearer than the original's two record shapes. Sonnet: "`parseInto`'s nested `match` is clear."
- **`try` in any expression and `?? fail(…)`** were used without a guess. Neither leg asked for them again.
- **The `inout` pattern with one state record** turned the original's six closure variables into one `State` and a read-only `Ctx` in both ports: "the `Ctx` and `State` split worked well."

## What the legs hit

| Finding | Legs | Recommendation for round 6 |
|---|---|---|
| **Do `inout` changes survive a callee that fails?** The gave-up report needs the steps and stats counted so far | Sonnet, ranked second | **Yes, and say so:** a change through `inout` is made in place, and a failure leaves it made. (Swift writes an `inout` back on a throw too.) It is what makes a partial result cheap |
| **A union whose case holds its own union** (`not(e: Expr)`, `seq(items: [Expr])`) | 2 | Allowed, directly or in a list, map or optional, as a record may; say so. `Expr.ref(n: …)` with the type's name is allowed too |
| **String order** (`<` on strings, and sorting) | 2 | `<` on strings compares by code point. A port of JavaScript's default sort, which compares UTF-16 units, marks DIFFERS; the two differ only between a character past U+FFFF and one from U+E000 to U+FFFF |
| **Missing literals:** hex (`0xd800`), the `\r` escape, and Char escapes | 2 | Add `0x…` and `\r`; a Char literal takes a string's escapes |
| **Integer conversions** between sized integers (`int(<u16>)`) | 2 | Widening is exact and allowed: `int(<u16>)`; narrowing traps as `u8(<n>)` does |
| **Working in UTF-16 units** (`startsWith` at an index, `lastIndexOf`), and truncating a list (`kids.length = kl`) | 2 | List functions that serve both: `<xs>.startsWith(<ys>, at: <i>)`, `<xs>.lastIndexOf(<x>)`, `<xs>.truncate(<n>)` |
| **Changing a map entry's field in place** (`st.stats[name].calls += 1`) | Haiku, the most verbose part of its port | `<m>[<k>, default: <v>]` as a place: `<m>[<k>, default: <v>].<f> += 1` (Swift's form). Every map read stays optional |
| **A thousands separator** (`toLocaleString`) | 2 | `{<n>:,}` in a string's braces |
| **Tuple destructuring in `for`** (`for (a, b) in <list of tuples>`) | Sonnet | Allowed; say so |
| **A depth stop** for "nested too deeply" | 2 | Unchanged (round 4 declined it): a trap is not catchable; count depth in the state |

## Recommendation

1. **Round 6 adopts the table.** All of it refines the core without changing a ruling. The `inout`-survives-failure rule is the one with weight: say it in the Failure section and in the `inout` section.
2. **Then** the next core task should be numeric or a view's computation (Lens Bench or the scene), since rounds 3 to 5 were all text and trees.
3. The modules probe's core items (union patterns by name, `[]` where typed, constants computed before the run) caused no friction in this round.
