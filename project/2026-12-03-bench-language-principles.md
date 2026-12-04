# Bench language principles

*2026-12-03, session 41, leaf `235Vkl`. Ben's five principles and six added in discussion, which Ben agreed to. They are the yardstick for the three drafts in `scripts/bench-lang-trial/drafts/` and the dry blind translation that tests them (leaf `eLjN7e`). This reopens the questions in [the priorities proposal](2026-12-03-bench-priorities-proposal.md) about type declarations and standard library names, and the larger question in [the session 40 handoff](2026-12-03-handoff-session-40.md): should Bench be a JavaScript subset at all?*

## The principles, ranked

When two principles conflict, the higher one wins. The order is **3 > 8 > 6 > 2 > 1 > 7 > 9 > 10 > 11 > 4 > 5**.

| # | Principle | What it means | How a blind run tests it |
|---|---|---|---|
| 3 | **If it parses, it runs** (LoadHigh) | A program the checker accepts cannot fail for any reason the checker could have caught. The only stops at run time are named traps: an integer overflow, an index out of range, an integer divided by zero. | Count lines in a leg's port that the draft accepts but that would go wrong. |
| 8 | **Same answer everywhere** | The interpreter, emitted JavaScript, C, wasm and the GPU give the same bits, or the program is refused. The host decides nothing: number formatting, rounding, sort stability, the clock and random numbers are specified or passed in. This turns the ruling against a JavaScript escape hatch into a property of the language. | Count lines whose meaning depends on the backend. |
| 6 | **Familiar means faithful** | A line that looks like JavaScript or TypeScript means what it means there, or it is refused. It is never redefined. The worst result is a guess that parses but means something else. | Count guesses that would be accepted with a different meaning. |
| 2 | **Easy to guess** | Given little instruction, agents write what the language means. When several agents guess the same spelling and it makes sense, we consider adopting it. | Spellings a leg used that its draft never gave it, and whether legs agree on them. |
| 1 | **Easy to learn** (LoadHigh: `ldh help`, progressive disclosure) | The core fits in a short reference, and the rest is found when needed. | The draft's length, and what a leg had to look up or guess. |
| 7 | **Every refusal teaches** | An error shows the fix as source code. A fix that cannot change meaning is applied by a tool (LoadHigh's `ldh fix`). This is what pays for principle 3: strictness costs trips through the checker only when the error does not say what to write. | Not measurable dry. Legs list the errors they expect to see. |
| 9 | **Costs you can see** | A reader can tell roughly what a line costs: no hidden allocation, no hidden wide multiply (LoadHigh's `56 * age`), lists with a known maximum where a backend needs one. | Lines whose cost would surprise a reader. |
| 10 | **Check locally, write types at boundaries** | A function's meaning comes from its signature, never from its callers. Types are required where code meets other code and inferred inside a function. That is how LoadHigh kept principle 3 without Rust-level friction. | Whether legs wrote complete signatures without being told twice. |
| 11 | **One way to say each thing** | One kind of absence, one way to loop over a list, one way to declare a type. When legs converge on a spelling, the other spellings become refusals that name it. | Places where a leg hesitated between two spellings. |
| 4 | **Readable for humans** | Not first, but it helps. | A reader's judgment of the ports. |
| 5 | **Token-efficient** | Not first, but it speeds things up. | Tokens in each port, against the original. |

How the conflicts resolve: an agent's guess is honored when it is safe and portable. When it isn't (`s.length` on a backend with a different string encoding, `arr.sort()`, integer `x / y`), it is refused with a fix, and never quietly given a new meaning (6 > 2). Same answer everywhere outranks familiarity (8 > 6), so a JavaScript behavior that depends on the host is refused even when it is familiar.

## What carries over from LoadHigh

From LoadHigh's design (`../loadhigh/project/design/03-types.md`, `../loadhigh/project/2026-11-11-mixed-arithmetic-survey.md`, `../loadhigh/project/2026-11-11-optional-chaining-design.md`, and its help pages on numbers, types and text). The test for each decision: was it forced by a Game Boy, or is it about how agents write code?

**Numbers.** Kept: both sides of an operator are one type, and a mix of two types is refused with the cast as the fix. A bare literal takes the other side's type. Two numbers of different types compare by their true value. `+% -% *%` mean wrap on purpose, and `+| -|` stop at the type's limit. A narrowing conversion is spelled out and checked. Dropped: a literal with no context taking the smallest type that fits (LoadHigh's own listed trap, `var k = 0` is a `u8` for good), the `fx`/`px` fixed-point pair (specific to games), and wrapping in the shipped build (every backend must trap alike). New: rules for floats (where `f32` rounds, what NaN does). Open: **the GPU cannot trap**, so integer arithmetic there must be wrap-on-purpose, proven in range, or float only.

**Optionals.** Kept: `?.`, `??` (parenthesized when mixed with arithmetic), two absent values compare equal, an optional must be unwrapped before it is used. Reversed: LoadHigh allowed only references to be optional, to save memory on the ROM. In Bench any type may be optional, and there is one kind of absence: no `null` versus `undefined`, no difference between a missing key and a present key that holds nothing. Reconsidered: LoadHigh unwrapped a field only into a new name, because a field could change behind a reader's back. If Bench's records are values, flow narrowing of fields is sound.

**Strings.** LoadHigh had no strings at run time, only literals and templates that were shown and never built. Bench needs them (parsing, names, keys). Kept: templates as the main way to build a string, with format codes the language defines (`{v}` is the shortest decimal that reads back as the same number). From Swift (session 40): the unit is always named. Code units and code points are views, grapheme clusters and canonical equivalence are left to the host, and `==` compares code units exactly.

## What the drafts are for

Each draft is one coherent answer to these principles, and they sit at different distances from JavaScript. Draft A is strict TypeScript: every program is valid TypeScript and means the same when run as JavaScript. Draft B is tweaked JavaScript: it looks like JavaScript, but values are copied, there is one absence and integers are their own type. Draft C is a small language of its own, from the LoadHigh and Swift line. They differ where the principles are in tension: what `s.length` and integer `/` mean, how a value is unwrapped, whether records are values, how a builder is written. The blind translation tells us which tensions cost agents the most.
