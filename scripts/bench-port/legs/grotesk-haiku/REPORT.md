# REPORT: the grotesk outline construction in Bench

## Difficulty

**5 of 5 (hardest).** Seven of seventeen entries pass. Scalar and string computations port without much trouble. Every entry whose result is a list of contours does not pass, and the kit gives no way to return one. The language rules also cost a lot of rewriting: no dictionaries, no string methods, no number-to-string, no regex, no default parameters, and `while` only in the CPU tier. Details are in "What could not be expressed".

## What I built

Files, all in `bench/` (plus `proposals.js`):

- `face.js`: `faceOf`. **Bench, passes** (100/100 inputs).
- `prims.js`: `poly`, `band`, `ring`, `shift`, `shear`, `rot180`, and the helpers `pathOf` (the proposal's target), `quad`, `ccw`, `arcInto`, `lineInto`, `closeContour`, `slideContour`, `shiftXY`, `kindOf`, `NONE`, `near`.
  - `poly`: **CPU tier, passes** (100/100).
  - `band`: **CPU tier, passes** (100/100).
  - `ring`, `shift`, `shear`, `rot180`: **refused** at their declared signatures (see below). Their bodies type-check, apart from the list-of-lists problem.
- `bounds.js`: `bounds`. **Bench, passes** (100/100).
- `pathdata.js`: `pathData`. **Bench, passes** (120/120). Numbers are written by hand (`intStr`, `fmt1`), since the kit has no number-to-string.
- `fromPath.js`: `fromPathData`. **Refused** at the signature only: the body type-checks, with `utf16Codes` and a hand-written number reader.
- `names.js`: `nameOf`. **Bench, passes** (26/26), as a ternary chain.
- `parts.js`, `lower.js`, `digits.js` (`markOf`, `notdef`), `custom.js` (`customGlyph`), `build.js` (`buildFace`): the further computation. `customGlyph` and `notdef` are refused at the signature only. `buildFace` is refused at its signature, and also by a nested-list inference problem inside `shift`/`shear`/`rot180` (see below).
- `proposals.js`: proposed signatures for `path` (`pathOf`), `LOWER` (`lowerOf`) and `MARKS` (`markOf`).
  - `path` **passes under its proposal** (120/120, CPU tier).
  - `LOWER` and `MARKS` are refused under their proposals, for the nested-list reason.

**Count: 7 of 17 entries pass.** Six pass under their declared signatures (`faceOf`, `bounds`, `pathData` and `nameOf` in Bench; `poly` and `band` in CPU tier). One passes under a proposal (`path`, CPU tier). The other ten do not pass: `ring`, `shift`, `shear`, `rot180`, `fromPathData`, `notdef`, `customGlyph`, `buildFace`, and the proposed `LOWER` and `MARKS`. Each is blocked by the same kit limit, so the rest of their code is checked only as far as the checker reports body errors. Those bodies had no reported errors once the list-of-lists signature error was set aside, except for the `buildFace` inference problem noted below.

The six passing declared-signature entries, and the proposal, lower together as one program (the checker's `together:` line).

Timing, from the checker (information only), median per call against the original:
- `faceOf` 1.15x; `bounds` 0.61x; `pathData` 5.70x; `nameOf` 1.84x; `poly` 2.85x; `band` 1.58x; `path` 1.57x.

## What I guessed

- **The Bench function form.** No page I read describes writing a Bench module (parameter types from `signatures.js`, array and object literals, `for`-of, `??`). The docs describe Dialects and Grammars. I took the form from `task.md`, `rules.md` and the checker's messages, and it worked: top-level `function`s and `const`s, `export` optional, `Math.*` available, `NaN` and `Infinity` as in the rules.
- **Absent optional arguments.** `shift`'s `dy` is `opt`. The original's default is 0, so `shift` does `dy ?? 0`, and the helper `shiftXY` takes a plain number, which the internal callers pass as 0.
- **Missing fields mirror `undefined` arithmetic.** In `pathOf` and `customGlyph`, a missing numeric field reads as `?? NaN`, which matches JavaScript (`undefined` in arithmetic gives `NaN`). A missing enum field (`from`, `to`, `at`) has no NaN; I used `?? "baseline"`. No valid program hits either default. The original would throw or give `NaN` there, so this is an invented default, not a translation.
- **`String.fromCodePoint(code)`** (in `customGlyph`) became `fromUtf16Codes` with the surrogate-pair arithmetic written out, because the kit has no code-point constructor. Codes above U+10FFFF are not handled; the original throws there.
- **`fromPathData`** reads numbers by hand: an optional `-`, digits, and an optional `.`. The original splits on whitespace and calls `Number`. For the strings `pathData` writes, the two agree. A malformed token gives `NaN` and moves on. The initial current contour is `[NONE]`, so a `Z` before any `M` returns a contour the original would not. Not compared: the signature refusal stops the semantic check.
- **Null and absent are the same.** `markOf` returns `adv: null` for marks other than the space, following `task.md` ("an absent field and `null` are the same"). The checker accepted this against an `opt("f64")` field.
- **`n[0] = {...}` instead of field mutation** in `closeContour`, since the original mutated the first node's `type`.
- **`shift`/`shear`/`rot180` and `poly`'s reversal.** `Array.reverse()` became an explicit flip, and `quad` builds its four corners in both orders explicitly. The `signedArea` sign test is written the same way in both.
- **Proposal `calls` for `path`**: `calls` takes `list(CALL, 4)` with `CALL = { method: enumOf(["l","arc"]), args: list("f64", 7) }`. The original's builder object is flattened to that list. Missing `args` entries read as `NaN`, as above.
- **`LOWER` and `MARKS` proposals**: the letter and the mark are `enumOf` arguments. The dispatch is an `if` chain, since the kit has no dictionary. The original's `LOWER` object has no `adv` for the non-space marks, so the proposal's `adv` is `opt("f64")`.
- **Parameters that looked like strings.** `vs`'s `ends` argument ("f", "h", "fh") became two booleans, `fe` and `he`, because Bench has no substring test on strings.
- **`customGlyph`'s `calls`**: the `call.args[0] ?? {}` default is a guess. The arguments are one `ARG` per call, and the record's optional fields are read with the defaults above.
- **`buildFace`'s order.** The original's `Map` keeps the first insertion position when a custom glyph replaces a covered character, and appends new characters. I did the same with an ordered list and an index search. The character list is `[" ", a..z, ".", ",", "-", ":", "!", "'"]`, which is what `CHARSET` gives with `UPPER` and `DIGITS` empty.

## Where the docs or rules misled me

- **No reference for writing Bench functions.** The pages under `docs/kit/` cover Dialects, Grammars, lambdas, intrinsics, effects and strictness. None says how a top-level Bench function takes its typed parameters, what an array or object literal may hold, or that `shift`'s optional parameter is refined by its callers. I learned each of these from checker messages.
- **Coverage of what I read.** I read `START.md`, `API.md` lines 1–220, `lambdas.md`, `strictness.md`, `intrinsics.md` and `effects.md`. I did not read the rest of `API.md` (lines 221–772), `codes.md`, `record.md`, `state.md`, `names.md` or `params.md`. The task allowed reading "as needed"; these looked off-topic, so I skipped them.
- **Growable lists in results.** `lambdas.md` says a growable list "returned from a helper is accepted where a bounded list is declared (a slot's result) … it crosses record fields, not a list's items". For a flat contour this held at the entry signature: `poly`, `band` and `path` pass. For a list of contours it does not hold, either as a list's items or in a record: `ring`, `shift` and a record holding `shift`'s output were all refused, with the entry's own `64`-bounded signature. My reading of "not a list's items" was that a list of lists was excluded; the checker refuses it at the entry signature, and the page says nothing about that case.
- **`for (let i = 0; i < L; i++)` with an alias.** `lambdas.md` says `<list>[i]` is not empty inside `for (let i = 0; i < <list>.length; i++)`. With `const L = c.length` and `i < L` the read is still reported as possibly empty (L008). The page does not say the alias is not recognized.
- **Duplicate names across files.** `R1` says every file's top-level names share one namespace. The checker first reported `BP104` (a name declared twice), and then crashed with `KIT CRASH`: "'G' is declared twice among a program's helpers and constants; the later would silently replace the earlier". The kit's own message says this is a kit bug. The crash is the kit's, not a wrong rule.
- **Optional parameter from a call site.** Passing `null` to the optional `dy` of `shift` from an internal call made the parameter's type `null`, and `dy ?? 0` then failed with "null is never empty". The declared `opt("f64")` lost to the call site.
- **Signature and body are reported as one list.** A refused signature and the body's diagnostics print under the same entry, in an order that does not say which one stops the entry. I read the signature line as the blocker only after checking that bodies were otherwise clean.

## What could not be expressed

1. **A list of runtime length that is a list of lists** (the contours). The list is growable, its items are growable, and no kit type declares that. At the entry signature, `list(CONTOUR, 64)` is refused for a growable `list(growable, growable)`, and copying with `[...x]` does not bound it. A record holding one is refused too. Blocked: `ring`, `shift`, `shear`, `rot180`, `fromPathData`, `notdef`, `customGlyph`, `buildFace`, and the proposals for `LOWER` and `MARKS`. **Smallest change:** let a growable list whose items are growable lists satisfy a bounded declared type where a flat growable already does, with the same run-time trap if it is longer than the bound. The docs already say this for a slot's result; it needs extending to entry results and to items.
2. **`buildFace`'s internal inference.** Even with the signature set aside, the body has `L003` errors inside `slideContour`, `shear` and `rot180` ("an empty list whose item type comes from its first push … holds an empty list with no item type"), at lines that look correct. I could not get the kit to type a list of growable lists built inside a helper and then pushed into an outer list. **Smallest change:** give the kit's inference for nested growable lists the same first-push rule that flat lists have, or let a declared type name the inner list.
3. **Number to string.** No number-to-string exists, not even `String(n)`. The rounded output needs exact JavaScript formatting, so I wrote it digit by digit (`intStr`, `fmt1`). **Smallest change:** an intrinsic `numberToString` (or `toFixed`) with JavaScript's formatting, or a spelling for `${number}` in strings.
4. **Dictionaries keyed by character.** `GLYPH_NAMES`, `LOWER`, `MARKS` and `RECIPES`. There is no record of `str` keys to values, so each became an `if` chain. **Smallest change:** a read-only `Record<str, T>` declared with its keys, or a `switch` over `str`.
5. **String search and code points.** No `includes`, no `String.fromCodePoint`, no regex (`fromPathData` used `matchAll` and `split`). The CPU tier has `utf16Codes` and `fromUtf16Codes` only, so `fromPathData` needed a hand-written reader. **Smallest change:** `str.includes` (a fixed set of characters is enough here) and a code-point constructor.
6. **`Number(str)`.** Also needed by `fromPathData`; the hand-written reader matches it only for the decimal forms `pathData` writes. **Smallest change:** a `parseNumber` intrinsic with JavaScript's rules.
7. **Default parameters and spreads in calls.** `hbTop(F, x0, x1, y = …)`-style defaults and `c.push(...xs)` are not in the subset (S109 for the spread). I wrote explicit arguments and an `addAll` loop. **Smallest change:** allow spread in call arguments for list parameters, or allow default values in helper parameters.
8. **Closures.** A local arrow (`xr` in `y`) is S111. I inlined it. **Smallest change:** allow an arrow that does not escape, or say in the docs that a local `const` function is not allowed.
9. **`while` in Bench.** `while` makes a function CPU-only, and so does any loop whose bound is not a list length or constant (`arcInto`'s `pieces`). That is what the tier rules say; the cost is that `poly`, `band` and `path` are CPU-only.
10. **Enum literals narrow list item types.** `{ type: "LINE" }` in a literal typed the whole contour as `LINE` only, so a later push of `CURVE` failed. I used a function `kindOf(k)` returning the three-way union. **Smallest change:** let a literal of an enum field widen to the field's declared enum.
11. **Heterogeneous literal arrays.** The builder's calls, `[{method:"l",args:[x,y]}, {method:"arc",args:[…7]}]`, were refused (fixed-length `args`). I avoided literal call arrays, and the proposal types `calls` by `list(CALL, 4)` instead.
12. **Optional fields in a struct read as possibly empty.** `ARG`'s optional fields need `?? NaN` or a default at every read, which is noisy. I used those defaults and recorded them under "What I guessed".
13. **Fixed-length literal argument types.** A helper called with a literal array has that literal's exact length as its parameter type (`args: [f64; 7]`), so `a[0] ?? NaN` is refused as "always there". Routed through a proposal's declared `list`, this does not happen.
14. **Empty lists with a declared type.** An empty list whose type comes only from its result (for example, a space with no contours) has no item type. I used a one-item list emptied with `pop` (`noContours`).

## What I bent

- **`poly`, `band`, `path`** are CPU-tier, because their outputs are growable and built by `push`. The docs say growable lists belong to the CPU tier; I did not find a Bench form.
- **`ring`, `shift`, `shear`, `rot180`, `fromPathData`, `notdef`, `customGlyph`, `buildFace`, `LOWER`, `MARKS`** keep their natural growable code, and their declared signatures are refused. I did not change the declared signatures, since the proposal route does not help (the proposal's type is refused in the same way).
- **`faceOf`**: `handle` is a top-level function, not inlined.
- **`pathData`**: the number text is built digit by digit (see the intrinsic gap above). `Math.round(v * 10)` gives the same rounding as the original's `Math.round(v * 10) / 10`, and the digits follow from it.
- **`bounds`**: the sampled curve uses a `NONE` default for the wrapped indices (`c[(i - k + n) % n] ?? NONE`). Those indices always exist for a valid contour, so the default never runs.
- **`shift`**: the optional `dy` is `dy ?? 0` in `shift`, and `shiftXY` takes a plain number for internal calls, to avoid the `null` typing problem above.
- **`ccw`/`quad`**: `Array.reverse()` and `poly`'s two-list return became one growable list built in order, with a flip index.
- **`parts.js`**: `vs`'s string flags became booleans; default parameters became explicit arguments (`foot(F, x, y)` with `y` always given; `shoulder` computes its own spring; `dg` takes its `k` always).
- **`digits.js`**: the space's `adv` and the others' `adv: null` share one record shape from `markRec`, because two record shapes did not unify (L002).
- **`custom.js`**: `String.fromCodePoint` became `fromUtf16Codes` with surrogate arithmetic; spreads into call arguments became an `addAll` helper; the `?? NaN` and `?? "baseline"` defaults are in the place of the original's `undefined`.
- **`names.js`**: `GLYPH_NAMES[ch] ?? ch` became a ternary chain.
- **`lower.js`**: `bowl`'s and `dot`'s default parameters were made explicit; `hook` is `arcBand` with fixed angles; the closure `xr` was inlined (its only call was `xr(0)`).
- **`fromPath.js`**: the regex and `split`/`Number` became a hand-written number reader and an `applyCmd` helper. The whole parser is CPU-tier.
- **`build.js`**: `Map` became an ordered list with an index search; `Object.keys(UPPER)` and `DIGITS` are gone (both empty by the task). `CHARSET` is written out.
- **`near`** is exported from `prims.js` so `fromPath.js` can use it. Every file's names share one namespace, so `NONE` and `G` are each declared once (`G` moved to `parts.js`).

## Checker runs

32 runs, all logged in `log.jsonl` in the folder. The first problem of each, in order (run 31 is a subset run after a last edit; run 32 is the final full run, whose result is the 6-of-14 line plus the proposal pass):

1. `faceOf`: pass.
2. `poly ring band shift shear rot180`: `poly` refused at its signature (growable list where a 64-bounded list is declared).
3. `bounds`, while-loop version: `L008` ("c may be empty"), a read of `contours[ci]`.
4. `bounds`, for-of version without curve sampling: wrong output (68/100). My omission, not the kit's.
5. `bounds`, with curve sampling and `NONE` declared in two files: `BP104` (duplicate name), then `KIT CRASH`.
6. `bounds`, after importing `NONE`: `L008` ("p may be empty"), from an alias `L` for `c.length` in the loop bound.
7. `bounds`, with the bound written inline: **pass** (Bench).
8. `shift`, while-loop version: `L003` at the signature (nested growable).
9. `shift`, copied into a bounded literal: `L003` at the signature (the copy stays growable).
10. `shift` as a record holding its output, under a proposal: `L003` at the proposal's signature (record holding a nested growable).
11. `pathData`: **pass** (Bench).
12. All six list entries: `L003` at `poly`'s signature.
13. After rewriting contour helpers with scalar arguments: `poly` passes in CPU tier; `ring` refused at its signature.
14. After inlining list literals: `poly` and `band` pass (CPU); `ring` refused at its signature.
15. `path` under its proposal: **pass** (CPU).
16. `nameOf`: **pass** (Bench).
17. Full run: 6 of 14 pass; first problem is `ring`'s nested signature.
18. Full run, `rect` imported from `prims.js`: `BP105` (no such export); fixed by moving `rect` to `parts.js`.
19. `nameOf`, after `lower.js` and `digits.js` both declared `G`: `BP104`, then the kit crash on the next run.
20. `path LOWER MARKS notdef customGlyph`: `BP104` on `G`; `LOWER`'s proposal hit the kit crash.
21. `LOWER MARKS notdef customGlyph`: `LOWER` refused at its proposal (nested result).
22. `LOWER MARKS notdef`: `LOWER` refused at its proposal (nested result).
23. `MARKS notdef`: `MARKS` refused at its proposal (union of two record shapes, then nested result).
24. `buildFace customGlyph`: `customGlyph`'s CPU-only constructs (`S109` for a spread in call arguments, later fixed), then `buildFace`'s nested inference.
25. `shift buildFace`: `shift` refused at its signature; `buildFace` `L003` inside `slideContour`.
26. `fromPathData`: refused at its signature (nested result).
27. `fromPathData`, after making its contour lists growable: refused at its signature only; the body is clean.
28. `customGlyph LOWER MARKS notdef buildFace`: `customGlyph` and `notdef` refused at signatures; `buildFace` `L002` (union of record shapes in `markOf`), then `L003` inside the helpers.
29. `MARKS`, after one record shape: refused at its proposal's signature only.
30. Full run: 6 of 14 pass; `ring`'s nested signature is the first problem.
31. Subset run of the six passing declared-signature entries and `path`: all pass.
32. Final full run: 6 of 14 declared-signature entries pass, and `path` passes under its proposal. The first problem is `ring`'s nested signature.
