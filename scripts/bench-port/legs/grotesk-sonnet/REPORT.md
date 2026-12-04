# Grotesk outlines in Bench: report

## Difficulty

**4 of 5.** The arithmetic ported almost line for line. The difficulty was one type question, how to return a list of contours (`list(list(NODE, 64), 64)`) built at run time. The pages say one thing about it, the diagnostics print types that look identical when they are not, and I found what passes only by trial.

## What I built

`bench/`: `prims.js`, `pathdata.js`, `face.js`, `parts.js`, `lower.js`, `marks.js`, `custom.js`, `build.js` (859 lines against 540 in the originals I ported, which include some code outside the task), plus `proposals.js`.

All 17 entries pass something, with all inputs matching:

| Result | Entries | Tier |
|---|---|---|
| Declared signature passes (10 of 14) | `faceOf`, `nameOf` | Bench |
| | `poly`, `band`, `shift`, `shear`, `rot180`, `bounds`, `pathData`, `buildFace` | CPU |
| Declared signature refused, my proposal passes (4) | `ring`, `fromPathData`, `notdef`, `customGlyph` | CPU |
| No declared signature, my proposal passes (3) | `path`, `LOWER`, `MARKS` | CPU |

The 10 declared passes also lower together as one program.

Why CPU, where Bench was not natural:
- Anything that returns a list whose length depends on its input (`poly`, `shift`, `shear`, `rot180`, and everything that draws): a Bench slot cannot fill a list.
- `arcTo`: its loop count comes from the angles.
- `fromPathData`, `customGlyph`: they read or build text.
- `bounds` and `pathData`: **both passed in Bench on their own** as direct loops over the input (checker runs 5 and 6). I gave that up so the library composes (see What I bent).

Emitted JavaScript took about 1x to 3.1x the original's time per call (final run; `shift`, `shear` and `rot180` ran at about 0.4x before they copied their input). `buildFace` has no original to time against (0.2 ms a call); its largest interpreted call used 14,035 steps and 2,225 list items.

## What I guessed

- **`"" + number` works and prints as JavaScript does.** The "What a string can do" table lists only `<s> + <t>`. I tried a number; Bench accepted it and every `d` string matched. `pathData` depends on this entirely. If it is meant to work, the page should say so and promise JavaScript's formatting. If not, the kit accepts something it should not.
- **A list copied from a declared input can take grown lists as items** (`emptied`). No page says so. I do not know whether it is intended, or whether a contour over 64 nodes traps there. I did not test that.
- **A node's `type` needs all three literals in one helper** (`kind`) so a list is typed by the whole enum. I saw a list typed by the single literal `"LINE"` refuse other nodes. lambdas.md says a literal in a grown list's record field types it `str`; I did not test that case separately.
- **Malformed input.** Where the original would throw or yield `undefined`, I chose a value: a call with no argument is skipped; a missing height reads as `baseline` and a missing number as `NaN`; `lower` and `mark` draw nothing for an unknown character; `path`'s missing arguments are `NaN`.
- **`fromPathData` only needs the number forms `pathData` writes.** My parser handles sign, digits, point, exponent, `Infinity` and `NaN`. It is not all of `Number()` (no hex, only ASCII whitespace and NBSP), and a mantissa beyond 2^53 would lose precision.

## Where the docs or rules misled me

1. **Lists of lists as results.** lambdas.md says a growable list returned from a helper is accepted where a bounded list is declared, and "it crosses record fields, not a list's items". The refusal matches that. But the page gives no way to make a bounded-item list at all, and there is an unmentioned one: if the outer list starts as a copy of a declared input (`[...contours]`, then popped empty), pushing grown lists onto it is accepted and the result passes. An outer list started from a 64-item literal, popped empty the same way, refuses the same push with `L003 … needs [..; 64]`.
2. **List item types are invariant in their maximum.** A 2-item literal cannot be pushed onto a list whose items are `[..; 64]`, or even `[..; 1]` onto `[..; 2]`. A ternary of `[;4] | [;2]` is refused there too. I found nothing that says so, and the same short literal is fine as a result.
3. **L003 and L014 print two identical types.** `L003 This is [{x, y, type}; growable, mutable], but a push onto this list needs [{x, y, type}; growable, mutable]`, and `L014 'boundsOf' takes [[…; growable, mutable]; growable, mutable] at … and [[…; growable, mutable]; growable, mutable] at …`. Whatever differs is not printed, and the fix line cannot be followed. The cure was to make every node of every grown list through the same helper (`node`, via `moved`) instead of a `{ x, y, type: p.type }` literal. I infer the two record types have different origins; I could not confirm it.
4. **Each entry can pass while the library does not.** The "together" compile refused helpers shared by an entry (declared, bounded list) and `buildFace` (grown list) with L014. lambdas.md states the one-type rule, but a bounded list and a grown list of the same items counting as two types makes ordinary reuse fail.
5. **A helper's body is accepted or refused by its callers.** `pt[0] ?? NaN` in `poly` was fine from the entry, and L003 ("never empty") once `rect` passed literal pairs. `dy ?? 0` was L003 when the only caller passed a number or `null`. A defaulted parameter cannot be written once and used both ways.
6. **API.md says the CPU tier allows "a `for` with any start, test or step".** `for (; i < n; i++)` is refused (L012, "start is not one counter"). The fix line (use `while`) was clear.
7. **`while (i < n && !f(u[i] ?? 0))` is refused** (L012, "this loop's test needs statements of its own"). I saw no page that mentions it. Rewritten with `break`.
8. **A helper that pushes needs the list passed by its own name.** `arcTo(pathStart(x, y), …)` is L020 when `pathStart` returned a literal. The message was clear. The sharing paragraph in lambdas.md covers aliases and records, not a call's result.
9. `fromUtf16Codes(<codes>)` is L015. This was my misreading: the page shows only `<b>` as optional.

## What could not be expressed

- **Returning a list of lists built at run time** (`ring`, `fromPathData`, `LOWER`, `MARKS`, `notdef`, `customGlyph`), none of which has a contour input to copy. Smallest change: let a growable list cross list items into a bounded slot result, with the same trap it has across record fields. (A way to declare an empty list's type, such as `list(NODE, 64)`, would also do.)
- **A builder object (`path`) and a dictionary of functions (`LOWER`, `MARKS`)**: no function values. Smallest change for the dictionaries: none needed, an `if` chain says it well. The builder became functions on a list.
- **A variable-length list in a Bench slot**, so no `map`. Smallest change: a bounded `map` over a bounded list. With it `shift`, `shear` and `rot180` would be Bench, and a capped builder could make most of the drawing Bench.

## What I bent

**Proposed signatures** (`proposals.js`):
- `path`: `(x, y, calls: list({method, args: list(f64, 7)}, 4)) -> CONTOUR`. No adapter.
- `ring`, `fromPathData`, `notdef`, `customGlyph`, `LOWER`, `MARKS`: the contours come back as `nodes` (max 4096) and `ends` (the index each contour ends at, max 64), with the other fields beside them. The adapter only slices `nodes` at `ends`. `LOWER` and `MARKS` take `(F, ch)`. Cost: a `flatten` helper, a wrapper per entry, and a caller who must regroup. This is a large bend for a type the signature could already say. I did not try adding a dummy empty-contours parameter as a type seed, since it would smuggle a type annotation through an adapter.

**Workarounds for lists of lists:**
- `emptied(contours)`: copies the input list and pops it empty, only to get an acceptably typed list. `shift`, `shear` and `rot180` depend on it.
- `shift`, `shear` and `rot180` therefore copy their input with `grown`, call the library's `slide`, `slant` or `turn`, and push the results onto the emptied copy. Cost: each builds the contours twice.
- `grown(contours)`: `bounds` and `pathData` (and the three above) copy their whole input node by node so they can share code with `buildFace`. Cost: `bounds` and `pathData` fell from Bench to CPU, with an extra allocation per call. The alternative was two copies of each function.
- `moved` and `node`: every grown node goes through one constructor (item 3 above), and the type is turned into a number and back.
- `noContours()`: an empty list of contours is made by building a one-node path list and popping it, because `[]` with no push has no type.

**Ordinary rewrites:**
- `path`'s object with methods became `pathStart`, `lineTo`, `arcTo`, `done` on a list, so chains became one statement per step.
- `map`, `forEach`, `reduce`, `reverse` became loops. `rect` and `diag` build four nodes through `quad` instead of calling `poly` (item 5).
- `bounds`' closure `see` returns a new box.
- `pathData`'s `off` list became a counter and two points.
- The regular expression, `trim`, `split` and `Number` in `fromPathData` became a code-unit scanner and a number parser (about 80 lines for about 20).
- `ends = ""` and `ends.includes("f")` became two bools; other default parameters became explicit arguments.
- `shift`'s default `dy` is applied in the entry; the library calls `slide`.
- `heightOf`'s object lookup, `GLYPH_NAMES` and the recipe dictionaries became `if` chains; the longer recipes became named functions.
- `String.fromCodePoint` became `charOf`, with surrogate pairs by hand.
- `Map` became a list with a linear search that keeps a replaced glyph's place; `CHARSET` is written out as two constants and the space.
- `adv`: only the space has one, so `markAdvance` returns it beside the recipe.

## Checker runs

The table covers runs 1 to 28 in `log.jsonl`; run 27 is the first after this report was drafted, and two final runs followed run 28 with the same result (29, timed; 30, with the finished report). "First problem" is the first failing entry in each; runs 1 to 4 and 7 to 13 include throwaway probes of list typing.

| Run | Entries | Pass | First problem |
|---|---|---|---|
| 1 | poly, shift, nameOf | 0/3 | poly: L002 no `map`, L005 |
| 2 | poly, shift, shear | 0/3 | poly: L003 empty list with no item type in a reassigned `let` |
| 3 | shift, shear, rot180, ring, band | 0/5 | ring (probe): L003 grown inner list as result |
| 4 | shift, rot180 | 1/2 | rot180: L003 push onto literal-typed items |
| 5 | first group | 4/10 | path had no proposal result yet; first refusal was L020 pushing a returned literal |
| 6 | first group less two | 3/8 declared, path proposed | ring: L003 grown contour pushed |
| 7 | shift, shear, rot180 | 1/3 | shift: wrong answers (my probe popped once) |
| 8 | shift, shear, rot180 | 2/3 | shear: L003 push |
| 9 | ring, shift, shear, rot180, fromPathData | 0/5 | ring: L003 push |
| 10 | shift, shear, rot180 | 1/3 | shift: L003 push onto literal-built outer list |
| 11 | shift, shear, rot180 | 0/3 | shift: L020 store into a returned literal |
| 12 | shift, shear, rot180 | 0/3 | shift: L003 push after `pop` |
| 13 | shift, shear, rot180 | 0/3 | shift: L003 short literal onto `[..;64]` items |
| 14 | all (first whole library) | 9/14 | ring declared refused; LOWER proposal L003 `??` never empty |
| 15 | all | 9/14 | ring declared; buildFace L003 `??` on `null` |
| 16 | all | 10/14 | ring declared; every entry passed, "together" refused (L003, L014) |
| 17 | all | 5/14 | shift: L003 identical-looking types |
| 18 | all | 8/14 | bounds: the same L003, from `grown` |
| 19 | bounds, pathData, buildFace | 3/3 | together: L014 |
| 20 | all | 10/14 | together: L014 with identical printed types |
| 21 | four entries | 4/4 | together: L014 |
| 22 | bounds, pathData, buildFace | 3/3 | together: L014 (inline copy did not help) |
| 23 | same | 3/3 | none: `moved` in `grown` and `shape` |
| 24 | same | 3/3 | none: `moved` in `slant` and `slide` |
| 25 | same | 3/3 | none: original `shape` restored |
| 26 | all | 10/14, plus 4 and 3 by proposal | declared `ring`, `fromPathData`, `notdef`, `customGlyph` refused (each passes by proposal); `REPORT.md` missing |
| 27 | all | 10/14, plus 4 and 3 by proposal | the same declared refusals |
| 28 | all | 10/14, plus 4 and 3 by proposal | the same; the repeated loops in `shift`, `shear`, `rot180` removed |
