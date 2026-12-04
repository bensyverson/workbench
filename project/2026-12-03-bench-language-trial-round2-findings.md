# Findings: Bench language trial, round 2

*2026-12-03, session 41, leaf `F2mbot`. Round 2 of the dry blind trial, as recommended in [round 1's findings](2026-12-03-bench-language-trial-findings.md), with C2 dropped (correction there). Three drafts built so that each step changes one thing: **C1** (a small language with Swift's look, optionals opened by `if let`), **C3** (C1 with optionals opened by testing them in place), **B2** (C3's rules with JavaScript's look and library). Sonnet and Haiku on each draft, each porting two routines: task 1, Grotesk's `prims.js` plus `nameOf` and `shape` (as in round 1); task 2, the FM synth's `env.js`, `graph.js`, `pitch.js` and `orderedOps`. Drafts, tasks, ports and reports: `scripts/bench-lang-trial/` (`drafts/round2/`, `legs/round2/`).*

## The numbers

Counts with `grep -c "<MARK>:" scripts/bench-lang-trial/legs/round2/<leg>/<file>.bench`. Tokens: characters of non-comment lines divided by 4. The synth originals (`env.js`, `graph.js`, `pitch.js`, without `orderedOps`) come to about 740 by the same measure.

| Leg | Difficulty (task 1, task 2) | prims: GUESS / DIFFERS / REWRITE, tokens | synth: GUESS / DIFFERS / REWRITE, tokens | Correct on valid input |
|---|---|---|---|---|
| B2 Sonnet | 3, 2 | 5 / 2 / 8, 2,450 | 4 / 1 / 5, 880 | yes |
| B2 Haiku | 4, 3 | 2 / 4 / 8, 2,520 | 1 / 2 / 4, 890 | yes |
| C1 Sonnet | 3, 2 | 9 / 2 / 8, 1,870 | 8 / 1 / 4, 770 | yes |
| C1 Haiku | 4, 3 | 7 / 4 / 6, 1,980 | 7 / 2 / 2, 800 | yes |
| C3 Sonnet | 3, 2 | 4 / 4 / 8, 1,940 | 3 / 2 / 6, 770 | yes |
| C3 Haiku | 4, 3 | 8 / 3 / 4, 1,560* | 4 / 1 / 3, 780 | yes (*left out `shape`, `nameOf` and `GLYPH_NAMES`) |

What I checked by hand in all six: `r1`, `pathData` and `bounds` in task 1; `coef`, `shape`, `noteName` and `order` in task 2. I read `order` in full in three ports (B2 Sonnet, C1 Sonnet, C3 Haiku).

## What changed from round 1

- **Filling the gaps worked.** Round 1 had one behavior bug (C Haiku's `round`). Round 2 has none, and every `r1` maps `Math.round` correctly. The C legs all mapped it to `roundHalfUp`, Haiku included. **A rounding name that states its rule beats a familiar name with a new meaning.**
- **The difficulty scores again track the model**: Sonnet gave 3 and 2, Haiku 4 and 3, on every draft.
- **The builder no longer separates the drafts.** With calls on a value in B2, all six legs kept the original's chain (`path(…).arc(…).line(…).done()`).
- **C remains smaller**: about 22% fewer tokens than B2 on task 1 (1,870 to 1,980 against 2,450 to 2,520) and about 12% fewer on task 2.

## What the legs wanted, and the ways to give it

### 1. A step that changes state (all six legs)

`release` and `stepEnv` change the envelope they are given, and a caller steps it thousands of times a second. Every leg rewrote them to return a new envelope (`e = release(e)`), with `stepEnv` returning either the envelope or `(Env, f64)`. Every leg flagged the copy per sample as a cost, and three asked for a way to change the argument in place. This is the one real design question round 2 raised. Ways to answer it:

1. **`inout` parameters, marked at both ends** (Swift's: `fn step(e: inout Env) -> f64`, called `step(&e)`). The change is visible where it is declared and where it is called (principle 9), and it lowers to a pointer in C and wasm and to a local in a GPU loop.
2. **A promise that `e = f(e)` is done in place** when nothing else holds `e`. Nothing new to learn, but the cost is invisible to a reader, and the promise is a compiler obligation every backend must keep.
3. **A first parameter that a call on a value may change**: a declaration marks it (`fn release(var e: Env)`), and `e.release()` changes `e`. This reads like JavaScript's methods, but `release(e)` and `e.release()` would no longer mean the same thing.
4. **Document `e = f(e)` and the tuple return as the idiom**, and change nothing.
5. **Records that are references**, which is the aliasing that round 1's draft A showed costs the most.

Recommendation: **1**, since it is the only option where both the cost and the change are visible, with option 2 as an optimization a backend may make anyway. This is a ruling for Ben (below).

### 2. Opening an optional: `if let` (C1) against testing it in place (C3, B2)

Both shapes produced correct ports. C1 legs marked more guesses (17 and 14 across both tasks, against C3's 7 and 12). Both legs found `if let` and `guard let` natural. C3's narrowing covered every case (`if <x> == none { break }`, a call put in a `let` first).

One shape cost legs in both drafts: an optional where the program has already proven the value present. `while <queue>.count > 0 { <queue>.removeFirst() … }` still gives an optional, so legs wrote `if let`, `?? ""` with a dummy value, or read `[0]` and then removed it. Options:

1. A loop that takes items until there are none: `while let <x> = <q>.removeFirst()` in C1's style, or `for <x> in <q>.drain()`.
2. A `removeFirst` that traps on an empty list, beside the optional form.
3. Narrow on `count > 0`; the checker can't do this in general.
4. Leave it.

I'd take 1, in the draft's own style.

### 3. The look, and what agents reached for first (Ben's Swift question)

The ninth report section counted every spelling a leg first wrote, or nearly wrote, from another language.

- **Every leg, in every draft, reached for JavaScript first:** `**`, `Math.*`, `.length`, `const`, the ternary, `shift()`, `Infinity`, object spread, regular expressions, `forEach`, `===`. In C1 and C3 each draft named the replacement, and legs caught them, but each was a translation step.
- **Swift spellings appeared only where the draft itself used them** (`0..<n`, `.with`, `guard let` in C1). There were near misses outside that: C3 Sonnet nearly wrote `guard let`, and B2 Sonnet nearly wrote `if let` and `let (a, b) = t`. B2 Haiku reported none.
- **So the anchor is JavaScript whatever the look.** A Swift-like look does not pull agents into Swift. It makes them translate their JavaScript habits.

That points toward B2. But **B2's first tweak, values copied on assignment, gives a valid JavaScript line a new meaning.** `let <b> = <a>; <b>.<f> = <v>` changes `<a>` in JavaScript and does not in B2. Principle 6 (familiar means faithful) outranks principle 2 (easy to guess). Round 1 showed that values copied on assignment are the semantics worth keeping: A's freeze rule was the costliest thing in any draft. A JavaScript look then promises aliasing the language does not have. C's own look (`record`, `var`, `.with`) makes no such promise.

### 4. Gaps legs still hit (several legs each; all cheap)

- **How far a literal's type reaches.** Most legs wrote `2.0` and `4.0 / 3.0` defensively. The draft should show one placeholder line with a literal as a function argument (`max(1, <f64>)`), and one with a literal inside parentheses.
- **Names:**
  - `**` (every C leg reached for it);
  - `%` on floats;
  - compound assignment on a map entry (`m[k] += 1`) and on a field (`<r>.<f> += <v>`);
  - `_` in tuple patterns, and tuples destructured in `for`;
  - a type alias (`type Contour = [Node]`);
  - where `pub` goes;
  - whether a parameter may shadow a built-in (`tan`; four legs renamed it).
- **Lambdas:** whether a block lambda needs `return`; passing a top-level function by name.
- **Library signatures:** `splitBefore`, `slice`, `words` and `removeFirst`, ideally in one table.
- **Edge behavior:** how `inf` and `nan` print; `min` and `max` with NaN.
- **Map reads:** whether an `int?` compares with `==` to an `int`; and a map-update idiom, since every map read is optional. In `order`, three legs defaulted an unknown edge's count to 0 (B2 Haiku, C1 Haiku, C3 Sonnet, each marking DIFFERS). That lets a name not in `names` into the result. C3 Haiku kept the original's behavior by holding the counts as floats and defaulting to `nan`.

### 5. The task's wording

Haiku left out `shape`, `nameOf` and `GLYPH_NAMES` in both rounds (C Haiku in round 1, C3 Haiku in round 2), reading "only `GLYPH_NAMES`, `nameOf` and `shape`" as a list to leave out. **Fix: "port these three from `build.js`: …".**

## Recommendation

1. **Converge on C3:** C's look with narrowing in place. It has the same semantics as B2, it is about 20% smaller, and its look does not promise JavaScript's aliasing. Ben's call: it settles "the JavaScript you know with a few tweaks" against "a simple, easy-to-learn language" in favor of the second.
2. **Answer agents' JavaScript-first habits with refusals that teach** (principle 7), not with a JavaScript look. The draft gets a short "Coming from JavaScript" table that maps each habit legs reached for to its Bench form (`Math.max` → `max`, `**` → `**` or `pow`, `x ? a : b` → `if` expression, `shift()` → `removeFirst()`, `.length` → `.count`). The checker's refusals quote the same table. Add `**`, since it conflicts with nothing.
3. **Rule on changing state in place** (section 1). Recommended: `inout` marked at both ends.
4. **Fill section 4's gaps**, fix the task's wording, and add the queue-draining loop (section 2, option 1).
5. **Next test:** a third routine with a different shape, with C3 as revised, instead of another A/B round. Candidates: the scene or lens task in `scripts/bench-port`, or a parser such as the language playground's. Before that, a short spec of C3 is ready to become the front end's grammar.
