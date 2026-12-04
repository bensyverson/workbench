# REPORT (round 2, B2, Haiku)

*Saved by the main thread from the leg's final message, condensed (every guess, difference, rewrite and section-9 item kept).*

## 1. Difficulty
Task 1: 4/5. Nearly every idiom that depends on closures or JavaScript objects was rewritten (builder, `see`, partial-spread `map`, regex, object-keyed GLYPH_NAMES); int/float conversions add noise to every loop in `arc` and `bounds`. Task 2: 3/5. "Parameters are like const" turns `release` and `stepEnv` into functions returning a new Env; `order` needed Map get/set and an optional-opening pattern.

## 2. Per section
- Types at a glance: float/int split clear. Missing: how a literal in a bare subexpression, `(4 / 3) * f`, takes its type.
- Numbers: "/ on two int is refused" applied as `4.0 / 3.0`. Missing: `**` exponent literal (wrote `3.0`); whether `Math.round` then `int()` is the way to index a list.
- Calls on a value: the best part; `path(x, y).arc(...).line(...).done()` read cleanly.
- Strings: chars, words, codeUnits helped. Missing: `parseFloat` vs `Number` on hex.
- Absence: `if (n == none) { break }` opened a `shift()` result cleanly; the `??` parenthesis rule caught `rec.adv ?? 230 * F.w`. Missing: `int? == 0`.
- Records: shorthand, spread for copy-with-changes, `type` as a field name helped. The partial spread from JavaScript is not in the draft, so nodes were rebuilt by hand.
- Lists and maps: push with several arguments, `at`, `reverse` on a let, Map for indegree. Missing: return types of `reverse()`, `sort()`; a top-level Map.
- Variables and functions: top-level arrows refused and the draft says so; local typed arrows worked. Missing: whether a closure may read outer parameters.

## 3. Guesses
prims: top-level `GLYPH_NAMES: Map<string, string> = new Map([...])`; `int(-0)` is 0. synth: `indegree.get(n) == 0` on an `int?`.

## 4. Behavior that differs
prims: absent number is NaN (original undefined); `parseFloat` rejects hex that `Number` accepts; Z with no nodes or L/C before M traps; after a Z, a following L/C without M starts an empty contour (the original changed the pushed contour through aliasing). synth: an edge to an unknown name is counted and can enter the order (original NaN never did); `noteName` traps on NaN, infinite or out-of-range notes.

## 5. Rewrites
prims (8): builder to `path`, `line`, `arc`, `done`; top-level arrows to functions (one tag, misplaced); partial-spread map to `moveNode`, `shearNode`, `turnNode`; `see` to `seeBox` returning a Box, cubic sample in a helper; `forEach` to a counting loop; destructured arrow params to tuple indexing; GLYPH_NAMES to a Map; regex to `commandsOf` plus `words()` (largest, about 40 lines).
synth (4): `release` and `stepEnv` return a new Env (`e = stepEnv(e)`, a record copy per sample); object map to Map, `null` to `none`; inline pair to a named `edgeOf`.

## 6. Refusals expected
`4 / 3`; `===`/`!==`; `forEach`; regex; top-level arrow const; int and float mixed; `Number(t)`; `indegree[to] += 1` on a Map; `??` with arithmetic; object literal with methods or `this`; `cur[0]` on empty (a trap, should name the index); `([x, y]) =>`; partial record spread ("a record needs every field").

## 7. Changes to the draft
1. How a record parameter can change without copying each step ("a design question, not a rule fix").
2. What a top-level const may hold (`new Map`, nested lists, numeric-looking keys).
3. How a literal in a bare subexpression takes its type; whether `**` takes a float exponent.
4. Int/float conversion is heavy in loops; name it as a finding.
5. The NaN story: `parseFloat` returns none; is `?? NaN` the idiom?
6. `int? == int`.
7. `Math.round` then `int()` for NaN and out of range.
8. Return types of `reverse()`, `sort()`, `push()`.
9. Tuple destructuring in `for…of`.
10. Say object literals with methods are refused.

## 8. Counts
prims.bench 322 lines: GUESS 2, DIFFERS 4, REWRITE 8. synth.bench 145 lines: GUESS 1, DIFFERS 2, REWRITE 4.

## 9. What I reached for first
All JavaScript: `4 / 3` on ints (refused → `4.0 / 3.0`); top-level arrows (refused → functions); `===`/`!==` (refused → `==`/`!=`); `forEach` (refused → loops); regex and `split(/\s+/)` (refused → chars, `words()`); `Number(t)` (not listed → `parseFloat ?? NaN`); object key lookup (→ Map get/set); `([x, y]) =>` (→ indexing); `for (const [, to] of edges)` (holes refused → index); `return null` (→ `none`); object literal with methods (→ functions); partial spread (→ rebuild). All but the methods and the spread were refused by a line in the draft, caught on second read. No Swift spellings reported.
