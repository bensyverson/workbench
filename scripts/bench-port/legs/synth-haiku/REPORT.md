# REPORT: the FM synth in Bench

## Difficulty

**4 of 5.** The small pure parts (pitch, envelope steps, `lengthOf`, `containerBits`) went across in an afternoon of edits. The hard part is the per-sample renderer and what sits around it. Bench has no growable state, so every sample-level value that changes had to become a rebuilt record or a store into a list. Bench has no lists it can build at run time, so anything that returns a computed-length list is CPU-only. Every index read is possibly empty, so each read needs a `??` fallback. The renderer then runs out of the kit's 10,000,000-step budget at the real size. The two entries that refuse are refused for one reason, an optional growable list. The hardest single part was `renderPatch`: it passes at test size (3.4x slower than the original), and at the pad preset's real size it traps on the step budget.

## What I built

Files in `bench/` (565 lines of Bench; the original is 366 lines of JavaScript):

- `pitch.js`: `noteHz`, `opHz`, `noteName` (with a hand-written integer-to-text helper, CPU tier).
- `env.js`: `makeEnv`, `release`, `stepEnv`, `shape`.
- `graph.js`: `orderList` (a helper: Kahn's queue with a head index), `order`.
- `patch.js`: `orderedOpsList`, `cyclicPatch`, `orderedOps`, `patchOfState`, `patchOfRecord`.
- `synth.js`: `schedule`, `lengthOf`, `renderPatch`.
- `render.js`: `renderAll`.
- `wav.js`: `containerBits`, `encodeWav`, `base64`, `exportWav`.

`proposals.js` proposes signatures for `release`, `stepEnv`, `patchOfRecord`, `exportWav` (no declared signature), and for `order` and `orderedOps` (see "What I bent").

**Result (final `./check.sh`, timing on):** 13 of 15 declared-signature entries pass as declared. Tiers: Bench 5 (`noteHz`, `opHz`, `makeEnv`, `lengthOf`, `containerBits`); CPU 8 (`shape`, `schedule`, `renderPatch`, `noteName`, `renderAll`, `patchOfState`, `encodeWav`, `base64`). Six more pass only under a proposed signature: `release` (Bench), `stepEnv` (Bench), `order` (CPU), `orderedOps` (CPU), `patchOfRecord` (CPU), `exportWav` (CPU). So all 19 entries pass under some signature, and 13 under the declared one. The 13 declared passers also lower together. The checker prints no "together" failure.

The two declared entries that fail are `order` and `orderedOps`: the kit refuses a growable list as `opt(list)` (see "What could not be expressed").

**At the synth's real size** (run once by the checker, the pad preset's phrase at 44.1 kHz unless noted):
- `renderPatch`, `renderAll`, `exportWav`: trap the 10,000,000-step budget (`renderPatch` at about 10,000,001 steps and 1.15M list items). The original renders the same phrase in about 0.3–0.4 s. I did not work around the budget.
- `encodeWav` (20 s, 24-bit, 96 kHz): passes, 195 ms against the original's 4.6 ms.
- `base64` (20 s, 16-bit wav): passes, 31 ms against 41 ms.

**Speed at test size** (median; emitted JavaScript against original): `makeEnv` 0.25x, `noteHz` 0.44x, `stepEnv` 3.2x, `shape` 12x, `schedule` 1.6x, `lengthOf` 2.0x, `noteName` 2.6x, `renderPatch` 3.4x, `renderAll` 1.6x, `encodeWav` 8x (3 s tone).

## What I guessed

- **File layout.** Entries are top-level `export function`s in `bench/*.js`, helpers are unexported `function`s, and every file's names share one namespace (the checker's own BP104 message says so). I did not find this in the kit's docs.
- **Proposal adapters.** I took "changes the shape of values and nothing else" to allow: keyed objects to lists with a `name` field (`patchOfRecord`, `exportWav`); a tuple to an object; a flag and list to `list | null` (`order`, `orderedOps`); a state-held list to the caller. The join work (`heard`, each operator's envelope) stays in Bench.
- **Fallbacks for index reads.** Each `xs[i]` read that is possibly empty gets `?? NO_X` with a constant record of the right type. I assumed these are never reached in range.
- **Missing lookups.** In `patchOfState` and `patchOfRecord`, the original's `{...undefined}` gives `{}` for an operator whose envelope name is not in the list. Bench cannot express an envelope without `attack`, so I return a zero spec carrying the name. This differs from the original on that input. The checker's inputs never hit it (60 of 60 pass), so I did not see it.
- **Duplicate operator names.** The original's `index[o.name]` keeps the last match; my `opIndex` keeps the first. I assumed the Grammar refuses duplicate names. It was not checked.
- **Sort.** The original sorts timeline items with a total order (start, then phrase index), so an insertion sort gives the same result.
- **`stepEnv` evaluates all three stage updates** and picks one. The values match the original; the original does not evaluate the others, but the arithmetic has no side effects.
- **The `L008` loop message.** I guessed that the counted loop in `orderList` lost its "not empty" guarantee because a helper is called with a growable list (`indexOfName(names, …)`), as `lambdas.md` describes. I did not confirm this by experiment.
- **`noteName` for NaN or Infinity.** The original gives `"undefined"` or `"NaN"` text, and I did not reproduce that. The checker's 100 inputs did not include them, as far as the output shows.
- **`transcript.jsonl` and `wall.txt`** appeared in the working folder (`transcript.jsonl` grew during my run). I did not open them. I assumed they are not mine.

## Where the docs or rules misled me

1. **No page covers the `bench/` task.** The kit's pages describe Dialects, Grammars, workbenches and lambdas. Nothing says how a top-level function entry is judged, that its `export` is needed or optional, how tiers are chosen for a top-level function (the checker chooses per entry), or what the budget numbers are. `lambdas.md` gives the Runtime Subset for lambda bodies only. The budget numbers (10,000,000 steps and list items) appear only in checker output, not in `docs/`.
2. **Growable lists returned to a declared list.** `lambdas.md` says a growable list is "accepted where a bounded list is declared (a slot's result)". In practice it is accepted for a top-level entry declared `list(…, max)` (`shape`, `schedule`, `renderPatch`'s `samples`), but refused for `opt(list(…))`, with no mention of `opt` in the docs.
3. **Kit crash on duplicate names.** A name declared in two `bench/` files gave the diagnostic `BP104`, then `KIT CRASH: 'NO_SPEC' is declared twice among a program's helpers and constants ... this is a kit bug: report it` for every entry that reached it. The rule R1 says the names share a namespace, so a crash rather than an error is a kit bug.
4. **Verifier bug.** `shape` gave `V002 ... lowering made a Kernel the IR verifier refuses: report this, it is a kit bug`, while `stepEnv` had a `let stage = e.stage` that was reassigned to `"decay"`. The `let` widened the enum to `str` with no diagnostic at the `let`.
5. **Contradictory index messages.** In one loop, `edges[k][1]` got `L003 '??' needs a possibly-empty value ... edges[k][1] is always there` (fix: drop the `??`), while `edges[k]` in the same loop got `L008 'edges[k]' may be empty here` (fix: bind and check). The two fixes point in different directions for the same loop.
6. **Object-literal unions.** A function returning two or more object literals that differ in a string-literal field gives a union, and a member read on it fails: `L002 ... has no member 'env'`. Nothing in `docs/` says the literal types join this way.
7. **`L013` on a struct field in CPU tier.** `v.released = true` (a field of a record inside a growable list) is `L013 'released' is read-only at run time`. The docs say only a list store is allowed; a field write is not mentioned.
8. **`L012` for `??` in a loop test.** `while (i < xs.length && (xs[i] ?? d).start === n)` gives "This loop's test needs statements of its own". The docs do not say that `??` counts as statements.
9. **The GLSL lines.** The checker prints GLSL R001/R002 lines for every passing entry, saying `f64` has no GLSL form, and some lines are "takes it" for `containerBits` with f32. I did not use these; no page explains them to a Bench author.

## What could not be expressed

1. **A list whose length is computed at run time, in Bench.** There is no `[]` with `push` in Bench, and a bounded list is literal only. So every function that returns samples, bytes, a filtered list or a sorted list is CPU-only. *Smallest change:* a growable list accepted wherever a bounded list is declared (top-level results, not only slot results).
2. **A growable list under `opt(...)`.** `order` and `orderedOps` are refused as `L003 This is [str; growable, mutable]?, but ... needs [str; 16]?`. *Smallest change:* accept a growable list under `opt(list)` with the same run-time length trap the bounded case already has.
3. **Keyed objects.** `patchOfRecord` and `exportWav` take objects keyed by the Program's names, and Bench cannot walk keys. I proposed lists instead. *Smallest change:* an iteration over an object's entries (for example `Object.entries`, or a `for…in` over a declared record) in a Bench or CPU lambda.
4. **Number to text.** No intrinsic turns a number into digits. I wrote a digit loop (`intText`) in CPU tier. *Smallest change:* a `numberText(n)` intrinsic, or `String` with a declared meaning.
5. **Writing a record field inside a list.** `v.released = true` on a voice record is `L013`, so each voice is rebuilt every sample. *Smallest change:* allow a field assignment on a growable list's record items (or on a `let` record).
6. **An index read without a fallback.** Lists of records (`envs[k]`, `ops[k]`, `edges[k]`) read as possibly empty even inside a counted loop over another list, so each read needs `?? NO_X`. *Smallest change:* an indexed read that traps on a bad index, for lists the loop bound already covers.
7. **An absent value.** An envelope with no `attack` cannot be written in `ENV_SPEC`. The original's `{...undefined}` is `{}`. *Smallest change:* an optional field group, or a way to say "absent" for a struct as a whole.
8. **A loop bounded by a parameter.** `for (n = 0; n < frames; …)` with `frames` an `f64` parameter is not Bench (`L007`). Bench also has no `while`. *Smallest change:* a Bench loop bound from a declared parameter.
9. **A local keeping an enum.** `let stage = e.stage` followed by a reassignment widens the enum to `str`. I used a single expression per local. *Smallest change:* a `let` with a declared type, or joining a literal into the enum.
10. **The step budget at real size.** `renderPatch` needs more than 10,000,000 steps for the pad preset's phrase. The budget is the kit's; I did not change it. *Smallest change:* a per-entry budget, or a budget that scales with the declared list maximum (`FRAMES`).

## What I bent

- **`release` and `stepEnv`** (mutate-and-return in the original). The Bench versions return a new envelope (`stepEnv` returns `{level, env}`), and the caller rebinds. In `renderPatch` each voice record is rebuilt after its envelopes change. *Cost:* the caller carries the envelope; more allocation per sample.
- **`order` and `orderedOps`** (`list | null`). The kit refuses a growable list under `opt`, so Bench returns `{ok, names}` (or `{ok, ops}`), and the result adapter gives `ok ? list : null`. The flag is decided in Bench. *Cost:* two proposed signatures, and the declared entries stay refused, so the adapter is the only place the optional shape exists.
- **`patchOfRecord` and `exportWav`** (keyed objects). The args adapter lists the keyed `ops` and `envs` with their names and turns `mod` tuples into objects. Bench does the join (`heard`, each operator's envelope). `exportWav` builds its name (`record.name + ".wav"`) in Bench. *Cost:* the adapter does real reshaping, and I cannot say it is only shape without reading it as one.
- **`renderPatch`**: `shift()` is a rebuild that drops the first voice; the quiet-voice removal is a new list; the timeline sort is an insertion sort (same result, the comparator is total); the feeders are a flat cable list in the patch's order (same summation order); `index` is a linear search; the `Float64Array` is a growable list of zeros; index reads use `?? NO_X` fallbacks; each voice is rebuilt after its release. *Cost:* about 180 lines against the original's 94, with rebuilt records per sample. This is the largest cost in clarity.
- **`encodeWav`**: `DataView` and `Uint8Array` become pushes with a little-endian helper, the header text from `utf16Codes()`. *Cost:* more CPU work than the original at test size (8x).
- **`base64`**: a code list and `fromUtf16Codes` in place of string concatenation.
- **`noteName`**: a hand-written integer-to-text helper, CPU tier, because the kit has no number-to-text.
- **`stepEnv`**: picks one of three precomputed values, rather than branching, so it has one exit (a `let` would widen the stage).
- **Proposed signatures:** `release`, `stepEnv`, `order`, `orderedOps`, `patchOfRecord`, `exportWav` (see `proposals.js`). Each has a `why`. None changes a declared signature of an entry that passes as declared.

## Checker runs

24 runs (`log.jsonl` has 24 lines). The first problem of each run:

1. All entries, timing off: `noteHz` missing (no code yet).
2. `noteHz opHz makeEnv noteName`: `noteName` wrong (no digits: `"C"` against `"C9"`).
3. `release stepEnv`: none; both have no declared signature, and the proposals are not written yet.
4. `shape`: `L003` (the union from `stepEnv`'s literal returns).
5. `makeEnv release stepEnv shape`: `V002`, a kit bug (`let stage` widened to `str`).
6. `stepEnv shape`: none; `stepEnv` passes under its proposal, `shape` in CPU tier.
7–11. `order` (five runs while I tried returns): `L003` growable list under `opt`.
12. `schedule lengthOf renderPatch orderedOps order`: `L003` on `order`.
13. Same set, after the `renderPatch` rewrite: `L003` on `order`.
14. `schedule lengthOf renderPatch`: `renderPatch` `L008` (a counted loop's `edges[k]` maybe-empty read).
15. `order renderPatch`: `L003` on `order`.
16. `orderedOps`: `L003` on `orderedOps` (the same gap).
17. `noteName`: none; passes in CPU tier.
18. `patchOfState renderAll`: `KIT CRASH`, duplicate name `NO_SPEC` across files.
19. Same, after renaming: none.
20. `containerBits encodeWav base64`: none.
21. `patchOfRecord exportWav stepEnv release`: none under proposals.
22. Full run, timing off: `order` `L003`.
23. `order orderedOps`, with flag-and-list proposals: none under proposal; declared refused.
24. Full run, timing on, final: `order` `L003` (declared); 13 of 15 declared pass; real-size budget traps in `renderPatch`, `renderAll`, `exportWav`.
