# REPORT (round 2, B2, Sonnet)

*Saved by the main thread from the leg's final message, condensed (every guess, difference, rewrite and section-9 item kept).*

## 1. Difficulty
Task 1: 3/5. Mostly mechanical; costs were the builder (tweak 8 made it easy and kept the chain), the regex replacement (where nearly all guessing was), top-level arrows to `function`, and `float(i)` in loops. Task 2: 2/5; only friction: `release` and `stepEnv` mutate their argument, which the draft cannot express.

## 2. Per section
- Tweaks and calls on a value: rule 8 gave `pathStart(x, y).arc(...).lineTo(...).done()` with no change at call sites. Missing: whether a chain step may return a different type; that `Node[]` is a legal chaining first parameter.
- Numbers: still wrote `2.0`, `4.0 / 3.0` because "a literal takes the type its place needs" does not say how far it reaches (`Math.max` arguments, `**`, nested arithmetic). Missing: the type of `v ** 3`.
- Top-level constants: misled; the literal-only rule refuses top-level arrow consts, noticed only by careful reading. Wants "top-level arrows are refused; write `function`".
- Strings: `words()`, `splitBefore`, `trim`, template float printing gave a regex replacement. Missing: signatures of `splitBefore` and `slice`; `parseFloat` vs `Number`.
- Absence: `rec.adv ?? (230 * F.w)` easy.
- Records: spread replaced the partial-merge `map`. Missing: a list alias `type Contour = Node[]`.
- Lists: `toReversed`, `entries`, ignorable `pop`/`shift`. Missing: `for (const [i, p] of c.entries())`.
- Task 2: "parameters are like const" silently means `release(e)` and `stepEnv(e)` cannot change the caller's envelope; never said for this case. `get` returning `V?` forced the NaN-edge corner into explicit code (good).

## 3. Guesses
Task 1 (5): `Math.max(1.0, <float>)` is float and `int()` of the ceil works; `3` in `v ** 3` is a float; `splitBefore` takes a one-character-string test, returns `string[]`, no empty first piece; `slice` as in JS, in code units; `reduce((n, k) => n + k.length, 0)` gives `int`.
Task 2 (4): `points` is `int`; `+=`/`-=` on a record field of a `let`; `.map((m) => [m.from, m.to])` gives `[string, string][]`; `KEYS_*` are `int`.

## 4. Behavior that differs
Task 1: `parseFloat(s) ?? NaN` vs `Number` on junk; L/C/Z before M (cur starts `[]`, Z traps on `cur[0]`); a missing coordinate traps (unmarked). Task 2: `order` skips an edge whose target is not in `names` (same effective result); `noteName` traps for NaN or infinite notes.

## 5. Rewrites
Task 1: builder to `pathStart`, `lineTo`, `arc`, `done` over `Node[]` (call sites keep their shape); top-level arrows to `function`; `map` to `mapNodes` returning a whole Node; `poly` indexing and `toReversed()`; `see` to a function over a Box (sentinel kept); regex to `splitBefore`, `slice`, `words()` (medium); GLYPH_NAMES to a Map with string keys.
Task 2: `release` returns the changed envelope (`e = release(e)`); `stepEnv` returns the stepped Env, caller reads `.level` ("a real shape change", copies per step); `order` indexes edges and replaces `shift()` with read-then-drop; `orderedOps` loops past a `find` miss.

## 6. Refusals expected
`v ** 3` mixed (write `3.0`); literals inside `Math.max` (write `2.0`); `4 / 3` int division; `splitBefore` callback signature; destructuring in `for`; `slice` units; `n.level +=` on a field; tuple inference in `map`; top-level arrow const ("use function").

## 7. Changes to the draft
1. How far literal typing reaches.
2. Signatures of `splitBefore`, `slice`, `words`, `indexOf`; a string-parsing recipe like the builder recipe.
3. One table of signatures for call-on-value functions.
4. Say plainly a function cannot change its argument; show `e = release(e)`.
5. Say top-level arrow constants are refused.
6. List aliases.
7. Destructuring in `for…of` and arrow parameters.
8. `<r>.<f> += <v>`.
9. A mutable-structure idiom for hot loops, or say the compiler elides the copy.

## 8. Counts
prims.bench 327 lines: GUESS 5, DIFFERS 2, REWRITE 8. synth.bench 165 lines: GUESS 4, DIFFERS 2, REWRITE 5.

## 9. What I reached for first
JavaScript, refused or avoided: top-level arrow `const`; `class`/methods for `path`; `forEach`; `reverse()`; `===`; `([x, y]) =>`; regex; `for (const [, to] of edges)`; `pop()` as a value; `obj[key] = v` (→ Map `set`/`get`).
JavaScript, accepted: `Math.*`, template literals, `Infinity`, spread, `for…of`, `??`.
Swift/Rust: nearly wrote `let (a, b) = t` and `if let`; used the draft's `const [a, b]` and `!= none`.
Python: `enumerate` (→ counting loops), `//` (→ `Math.floor` on floats).
TypeScript: `type X = T[]` (removed), `Node | undefined` (→ `Node?`).
Kotlin/Swift: `?:` (→ `??`).
