# Findings: three Bench language drafts, one dry blind translation

*2026-12-03, session 41, leaf `eLjN7e`. Six blind legs (Sonnet and Haiku on each of three drafts) ported Grotesk's `prims.js`, plus `GLYPH_NAMES`, `nameOf` and `shape` from `build.js`, into Bench. Nothing parses yet, so the evidence is the ports, the legs' reports and my reading of each port against the original. Principles: [the Bench language principles](2026-12-03-bench-language-principles.md). Drafts, task, ports and reports: `scripts/bench-lang-trial/`.*

## The numbers

Counts with `grep -c "<MARK>:" scripts/bench-lang-trial/legs/<leg>/prims.bench`. Tokens are approximate: characters of non-comment lines divided by 4 (`grep -v -E "^\s*//" <file> | wc -c`). The original `prims.js` is about 1,690 by the same measure, but it has no types and leaves out `shape`.

| Leg | Difficulty | Lines | GUESS | DIFFERS | REWRITE | Tokens | Correct on valid input (my reading) |
|---|---|---|---|---|---|---|---|
| A Sonnet | 2 | 345 | 7 | 4 | 13 | 2,640 | yes |
| A Haiku | 4 | 330 | 4 | 4 | 20 | 2,370 | yes, on the parts I checked |
| B Sonnet | 2 | 378 | 20 | 7 | 19 | 2,600 | yes |
| B Haiku | 4 | 337 | 13 | 2 | 13 | 2,590 | yes, on the parts I checked |
| C Sonnet | 2 | 350 | 7 | 2 | 8 | 2,050 | yes |
| C Haiku | 4 | 274 | 12 | 7 | 6 | 1,670 | **no**: `r1` rounds halves away from zero. `shape`, `nameOf` and `GLYPH_NAMES` are missing (the leg read them as out of scope) |

**The difficulty scores measure the model, not the draft.** Sonnet scored every draft 2 and Haiku scored every draft 4. The marked lines, the rewrites and correctness are what separate the drafts.

I read the three Sonnet ports and C Haiku's in full. For A Haiku and B Haiku I checked only `r1`, `pathData` and `bounds`. "Correct" means a port behaves like the original on input the original handles; every leg changed what happens on malformed path data, because the drafts have no `undefined` and no exceptions.

## What the legs wanted, and the ways to give it

### 1. Basic syntax every draft left out (all six legs)

This is the largest single source of GUESS lines, and it says nothing about which design is better. Every leg guessed at some of the following:

- how to write a function type, which blocked the original's shared `map(contours, f)` in all six ports, and how a local lambda gets its types;
- the boolean type's name: `Bool`, `boolean`;
- `!=`, `+=`, `else if`, unary minus, `1e-6`;
- top-level constants, and what "no globals" means;
- string escapes such as `"\t"`;
- whether `pop()`'s result may be dropped;
- tuple indexing;
- `let` with no value;
- whether `type` may be a field name. C Haiku renamed the field to `kind`.

**Fix: write these down in every draft before the next round.** It is cheap and it is not a design choice. B left the most open because "everything else means what it means in JavaScript" made legs unsure which JavaScript survived: B Sonnet marked 20 GUESS lines, the most of any leg.

### 2. Building a value step by step

All six legs replaced the builder object that `path` returns (methods changing a list the object holds) with functions that take a node list and return a longer one. That is the shape every draft makes natural. What differs is how the call site reads:

- A and B produce nested calls: `done(arcTo(lineTo(arcTo(path(ox, oy), …), ix, iy), …))`. B Sonnet broke the nesting up with a named intermediate.
- C's rule that `<a>.<f>(…)` means `<f>(<a>, …)` kept the original's chain: `start(ox, oy).arcTo(…).lineTo(ix, iy).arcTo(…).finish()`. Both C legs named it the most useful part of their draft.

Ways to enable this:

1. **C's call on a value**, as drafted.
2. Add the same rule to B. JavaScript throws "not a function" on such a call, so the rule gives a meaning to a refused line rather than redefining a valid one.
3. A pipe operator (`|>`).
4. Swift's `inout` parameters (`arc(&c, …)`).
5. Document the `c = step(c, …)` idiom with a placeholder snippet.
6. Allow records with function fields, which is a lowering problem and an escape hatch.

Option 1 is C's clearest advantage, and option 2 would test whether it carries over to B. Draft A cannot take it and stay valid TypeScript.

### 3. Changing a value in place

The original changes a node in place (`n[0].type = "CURVE"`), pops a node, and pushes to lists it has handed off.

- **B (values are copied):** both B legs ported this almost line for line (`out.pop()`, `out[0].type = "CURVE"`).
- **C (values are copied):** both legs used `.with(type: .CURVE)`, briefly.
- **A (records frozen, a list frozen once handed off):** A forced copies everywhere. Its list rule confused both A legs: does `out.push(cur)` freeze `cur`? Does `[...xs]` count as a list the function made? Can `off = []` be pushed to again? A Haiku's 20 REWRITE lines are mostly this.

**Values that are copied on assignment beat A's freeze rule.** The rule is the most confusing one in any draft, and it exists only to keep every program valid JavaScript.

### 4. A closure that assigns the variables around it

All six legs rewrote `bounds`' `see` closure, which assigns four outer variables. They found three shapes:

- a `grow(box, x, y)` function that returns a new box (two legs);
- lists of the points seen, then `reduce` or `min`/`max` over them (four legs);
- an explicit loop.

None found the rule hard. **Fix: the refusal's message names the "return a new value" shape.**

### 5. A familiar name with a different meaning

This is the most important finding. Draft C's `round` rounds halves away from zero, while JavaScript's `Math.round` rounds them up. The difference was planted, and the draft states it.

- C Sonnet caught it and wrote `floor(v * 10 + 0.5)`.
- C Haiku kept `round`, marked a DIFFERS and called it "forced by the draft". It was not forced. The result: `pathData` writes `-0.3` where the original writes `-0.2`, for every coordinate whose tenths fall exactly on a negative half.

A second, smaller case: C spells a range with the end left out as `a..b`, and C Sonnet wrote Swift's `0..<pieces` without marking it. `..` already means different things in other languages: the end is excluded in Rust and included in Kotlin.

**Principle 6 holds even in a language of its own.** An agent brings every language it knows to a familiar name. Options:

1. Give `round` JavaScript's meaning.
2. Offer no bare `round`; name the rule (`roundHalfUp`, `roundHalfEven`).
3. Keep it and let the refusal or a lint warn.
4. Spell ranges `a..<b` (Swift's, which reads the same in every language) and refuse a bare `..`.

I'd take 2 and 4. A name that means different things in different languages gets no bare form at all.

### 6. Text without regular expressions

All six legs wrote a character scanner of 45 to 60 lines in place of the original's two regular-expression lines. It was C's largest rewrite, and the largest in A and B after the builder. They all needed the same two things: splitting on runs of whitespace, and cutting a string where a character class begins (`M`, `L`, `C`, `Z`). Four legs hand-listed whitespace characters, and two split on single spaces only, which gives different results on other input.

Ways to enable this:

1. `<s>.words()`, which splits on runs of whitespace.
2. `split` with a predicate: `<s>.splitBefore(<c> => …)`.
3. Character predicates: `isSpace`, `isDigit` (C has them).
4. A small pattern language whose matching every backend implements identically.
5. Leave it out and say so.

Options 1 and 3 are small and cover this routine. A pattern language (4) is a design of its own, so leave it to the backlog until a second workbench needs it.

**Parsing numbers.** A Haiku found that `pathData` writes `Infinity` for an infinite coordinate, and the draft's parser refuses it, so the round trip breaks. **Rule: the number parser reads back everything the number formatter writes**, including `Infinity`, `-Infinity` and `NaN`.

### 7. Numbers

- B and C made legs convert integers to floats in about eight places each (`float(k) / 8.0`, `f64(i) * th`). The legs called this clear, and it caught every integer division.
- A, whose default number type is a float, needed none.
- B Haiku wrote `.0` on every float literal because it did not trust "a literal takes the type its place needs". **Fix: one placeholder line showing a whole-number literal used as a float.**
- No leg was confused by the overflow traps.

### 8. Absence

`??` with parentheses, an optional record field (`adv`) and the unwrapping rules caused no trouble in any draft. C's `guard let <last> = <n>.last else { … }` read well. This routine uses few optionals, so it says nothing about C's binding-only unwrapping against A and B's narrowing in place. **A routine with more optional values is needed before choosing between them.**

### 9. One construct brings in its whole source language (Ben, 2026-12-03)

Ben's point: `if let` and `T?` may lead models to write Swift. The C ports show this already. C Sonnet guessed `Bool`, wrote `0..<pieces` without marking it, and used `guard let`. C Haiku asked whether `else if` exists. The question is whether to lean toward that association or away from it:

- **Lean in:** make C faithful to Swift wherever it overlaps (`Bool`, `..<`, `[T]`, `if let`, `guard let`). Swift's guesses then come out right. The catch is that Swift's `rounded()` also rounds halves away from zero, so being faithful to Swift and faithful to JavaScript conflict on exactly the name that caused section 5's bug. Every name the two languages share needs its own ruling.
- **Lean away:** use TypeScript-style narrowing (`if (x == none) return`) and JavaScript's words, so the language agents reach for is the one most of Bench's ports come from.
- **Anchor on one language on purpose:** whichever language a draft borrows its look from, it should mean what that language means for every borrowed spelling. This is principle 6 applied to the anchor language, not only to JavaScript.

Variants C2 (JavaScript's words) and C3 (narrowing in place) below test this directly: count the Swift spellings that turn up in each.

## Weighing the drafts

| | A: strict TypeScript | B: JavaScript with tweaks | C: a small language |
|---|---|---|---|
| Rewrites | most (13, 20): copying instead of changing in place | middle (19, 13) | **fewest (8, 6)** |
| Guesses | fewest, after the shared gaps | **most (20, 13)**: unclear what JavaScript is left | middle (7, 12) |
| Behavior bugs | none | none | **one**: a familiar name with a new meaning (`round`) |
| Builder | nested calls | nested calls | **the original's chain** |
| Changing in place | confusing freeze rule | **ports nearly verbatim** | brief, with `.with` |
| Size | 2,370 to 2,640 tokens | about 2,600 | **about 2,050** (Sonnet, complete) |

C has clear advantages: the fewest rewrites, about 20% fewer tokens, and the builder chain kept. Its one bug came from a familiar name given a new meaning, which is a fixable decision, not the shape of the language. B's copied values are the right semantics, but its promise of "the rest is JavaScript" made agents guess the most. A's immutability, the price of staying valid TypeScript, cost the most rewrites and the most confusing rule.

## Recommendation

1. **Drop A.** Staying valid TypeScript costs too much, and the gain (existing tools) is not something an agent that writes Bench needs. Ben's call, since it settles the question of a JavaScript subset.
2. **Fill the shared syntax gaps** (section 1), and add the fixes from sections 4 to 7, in every surviving draft before the next round.
3. **Next round: one changed variable per draft**, with a second task that has more optionals and more state (the FM synth's voice step is a candidate):
   - **B′:** B with the gaps filled and C's call on a value, the familiar control.
   - **C1:** C with the gaps filled, `round` renamed and `..<`.
   - **C2:** C1's rules written with JavaScript's words (`function`, `const`/`let`, `boolean`, `(x) => …`), to test whether C's advantage is its rules or its look.
   - **C3:** C1 with narrowing in place instead of `if let`, decided by the optionals task.
> **Correction (2026-12-03, round 2): C2 was dropped.** Writing it showed that C3's rules in JavaScript's words converge on B′. JavaScript's words bring JavaScript's declarations with them: object literals rather than `record`, `switch` rather than `match`, and `'a'` as a string, so it cannot be a `Char`. Round 2 runs B′ (`b2.md`), C1 and C3, aligned so that C1 to C3 changes only how an optional is opened, and C3 to B′ changes only the look and the library. Ben agreed to round 2 as recommended ("let's do your version of round 2").

4. **Keep the counting method**, and drop the difficulty score as evidence.

## The harness

The harness refuses a subagent's write of a report file ("Subagents should return findings as text"). Five of six legs could not write `REPORT.md`, so the main thread saved each leg's final message as its `REPORT.md`. `LEG-PROMPT.md` should ask for the report as the final message.
