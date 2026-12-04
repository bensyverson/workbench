# Lens bench optics in Bench

## Difficulty

**3 of 5.** The numerical code ported almost line for line, and every entry that lowered matched the original on the first comparison (the only WRONG result was a probe I wrote on purpose). The difficulty was in the types at the boundaries: results with optional keys, lists built at run time inside an optional or inside a list's items, and reading optional input keys. None of these is explained well by the pages I read, and three declared signatures could not be met.

## What I built

`bench/geometry.js`, `paraxial.js`, `trace.js`, `setup.js`, `spots.js`, `fans.js`, and `proposals.js`.

**20 of 23 entries pass their declared signature. The other 3 pass only a proposed signature.**

| Tier | Entries (declared signature) |
|---|---|
| Bench (10) | indices, sag, firstOrder, atPlane, setup, fieldConfig, sensorSides, diffractionMtf, spotStats, bestShift |
| CPU (10) | geometryProblems, buildSystem, pupilGrid, mtfCurve, statsAt, chiefAt, spotField, fan, lsa, curvature |
| Proposed only, CPU (3) | traceRay, aimedRay, spotReport |

Group `first`: 10 of 12 declared, plus 2 proposed. Group `further`: 10 of 11 declared, plus 1 proposed.

Why entries are CPU tier:
- **A list built at run time.** geometryProblems, buildSystem, mtfCurve, statsAt, fan, lsa, curvature and pupilGrid all build one.
- **The ray's path.** Everything that traces a ray (traceRay, aimedRay, chiefAt, spotField, spotReport, fan, lsa, curvature) inherits CPU from `pts.push`. The tracer's arithmetic and loop are otherwise Bench: the loop is bounded by `surf.length`.
- **A loop bound.** pupilGrid also loops to `K` and `6 * k`.
- statsAt could probably be made Bench by folding the shift into a second copy of spotStats' loops. I did not try it; I kept the original's shape.

No run-time budget trapped. The largest reported use was 60,178 steps (spotReport) and 28,967 list items (spotField), against limits of 10,000,000.

## What I guessed

- That "what `docs/` says every Bench or CPU-tier lambda has" excludes the query callbacks (`reduce`, `every`, …) in `lower/README.md`, since that page says an environment declares them. I wrote loops, then confirmed with a probe: `a list has no member 'reduce'`.
- That a helper's returned record with `f64?` fields would be the nearest accepted form of optional keys. The checker confirmed it only under a proposed signature.
- That destructuring (`const { t } = s;`) is how to read an optional struct key. One line of `lower/README.md` mentions "an optional struct key read by destructuring" giving an empty value. I found no page that says to do this.
- That the checker calls each entry like a helper, so a result's type is inferred from the returns and then compared with the declared one. The diagnostics behave that way; I did not see it stated.
- I did not try default parameter values, local closures, object spread, or a top-level constant calling a helper (`const GRID = pupilGrid(4)`). I wrote around them from the start: all arguments are passed, closures became top-level functions, fields are written out, and `pupilGrid(4)` is called inside the function. So I report nothing about whether they work.

## Where the docs or rules misled me

1. **Reading an optional struct key as a member is typed as present, and gives `undefined` at run time. This looks like a soundness hole.** With `WRITTEN`'s optional `t`, `const t = s.t;` lowers with no diagnostic. The checker then reports WRONG, 0 of 150: `result.surf[3].t is undefined, the original's is 0`. So a checked lambda returns `undefined` in a field declared `f64`; the interpreter and the emitted JavaScript agree on it.
   - `s.t ?? 0` is refused: `'??' needs a possibly-empty value on its left, and f64 is never empty. fix: Drop the '?? …': s.t is always there.` Both the message and the fix are false, and following the fix produces the bug above.
   - `s.t != null ? s.t : 0` is refused too: `f64 and null can never be equal`.
   - `const { t } = s; t ?? 0` works.
   - A probe that used `s.t + …` directly in geometryProblems passed all 200 inputs, so the checker's inputs do not catch this everywhere.
2. **That destructuring fails on an item read by index, even after a null check.** After `const s = surface[i]; if (s == null) continue;`, `s.radius` is fine but `const { stop } = s;` is `L003 This is {…}?, but { … } takes the fields of a struct`. `lower/README.md` says such a const "is then narrowed as present". The fix offered, "Read each field on its own: const x = p.x", leads to item 1 for an optional key.
3. **`API.md` ▸ A slot's `tier`** says "A read `<xs>[<i>]` is possibly empty in both tiers (write `?? <default>`)". For a constant index into a list of known length (`imgZ[1]`, `atPlane(…)[0]`), adding `??` is an L003 error. `lower/README.md` ▸ List indexing has it right.
4. **Growable lists at a result boundary.** `docs/lambdas.md` says a growable list "crosses record fields, not a list's items". That is accurate for spotReport, but nothing says it also does not cross `opt(...)`: `opt(struct with a built list)` is refused where `opt(struct with list(…, 21))` is declared (aimedRay). The diagnostic prints both whole types and does not point at the growable list or the optional.
5. **Optional keys in results.** `API.md` ▸ Types shows `struct(…, { optional })`, but no page I read says how a lambda produces one when different returns have different keys. The diagnostic prints a union of three structs and says "Give it a {…} value".
6. **Follow-on diagnostic.** `'surf' is an empty list whose item type comes from its first push, and this item holds an empty list with no item type either` appeared on a push whose items had values. It went away once an unrelated error earlier in the same function was fixed (seen with buildSystem, and with spotField's `raw`). Its fix is irrelevant in that case.
7. **Broken fix text:** L005 prints `fix: Callbacks are allowed only in .` (the list of places is empty).
8. **Confusing tier line.** For a passing CPU entry, the checker quotes the Bench refusal ending "no tier: "cpu" slot calls it, so it runs Bench" under "tier: CPU". It describes the first attempt but reads as a contradiction.
9. `START.md` and much of `API.md` are about defining languages and workbenches. The pages relevant to writing plain Bench functions are `docs/lambdas.md`, one bullet in `API.md`, and long single-line bullets in `lower/README.md`, which `START.md` does not point to.

## What could not be expressed

1. **A result with optional keys that differ between returns** (`TRACE`, for traceRay and aimedRay). Each literal's key set makes a different struct, the union is refused, and a record with every key typed `f64?` is not accepted as one with optional `f64` keys. *Smallest change:* let `f64?` fields (and omitted keys) satisfy declared optional keys when returns are joined or checked.
2. **A list built at run time inside an optional result** (aimedRay: `opt(TRACE)` with `pts`). *Smallest change:* let the growable-to-bounded crossing (with its length trap) go through `opt`.
3. **A list built at run time inside an item of a result list** (spotReport: `fields[i].pts`, `mtf[i].v`). *Smallest change:* let the crossing go through list items, or give a checked conversion such as `bounded(xs, 200)`.
4. **Building a variable-length bounded list in Bench.** The ray path has a static maximum (one point per surface, plus one), but any `push` makes the whole ray tracer CPU tier. I found no Bench way to write it. *Smallest change:* a Bench list builder with a declared maximum, pushed only inside bounded loops.
5. **Passing no `map`/`reduce`/`flatMap`/`includes`/`findIndex`/`Array.from`.** All are expressible as loops, so this costs length, not meaning.

## What I bent

**Proposed signatures** (adapters only reshape values):
- **traceRay:** `TRACE`'s optional keys become `opt("f64")` keys, all written, `null` where the original lacks them. No adapter. In the code this needed a positional constructor, `traced(...)` with 10 arguments, so that every return has one type; that is noticeably less readable than the original's object literals.
- **aimedRay:** as above, and the optional result becomes `{ found, trace }`, via a second function `aimedRayFound`. It needs a dummy trace (`noTrace`) for the not-found case. The adapter returns `found ? trace : null`. About 15 extra lines.
- **spotReport:** `fields` becomes a record `{a, b, c}` and `mtf` a record `{m0 … m5}`, via `spotReportRecords`; the adapter puts them back into lists. The loop over `FIELDS` is written out three times, which costs about 25 lines and fixes the field count in the code.

The declared-name functions `traceRay`, `aimedRay` and `spotReport` remain in `bench/` and are the ones refused (traceRay itself is the same function in both cases).

**Rewrites forced or chosen:**
- `reduce`, `map`, `flatMap`, `every`, `includes`, `findIndex`, `forEach` and `Array.from` became loops. bestShift's `m(k)` with `p[k]` became four explicit sums. `firstOrder`'s `[0,1,2].map` became three calls each.
- `for (const s of surface)` with a hand-kept index in geometryProblems and buildSystem, to get a non-optional item that can be destructured (item 2 above).
- Local arrows (`focusT`, `m`) and `S.cfg` became top-level functions (`focusT`, `configAt`). `S` carries no `sys`; the tracer's lens is rebuilt with the new `rs` by `stopped(sys, rs)`.
- The entries chiefAt, spotField, fan, lsa, curvature and spotReport call `setup` and then internal functions (`chiefOn`, `fieldSpots`), because the entries' parameters differ from the original's.
- Object spreads became written-out fields. `null`-or-object `prev` became a flag and four numbers.
- `rayEnd(r)` copies a trace's end into a plain ray with `?? 0` fallbacks, used only after `ok && !blocked`. `aim` uses the same kind of fallback on `r.x` and `r.y` after `ok` with clipping off.
- **Fallbacks that differ from the original only on inputs outside its contract:** `s.n[w] ?? 1` (a `w` outside 0–2 gives NaN in the original); `lastZ = 0` for an empty lens and `null` from `aim` when `stopI` names no surface (the original throws); traceRay stops at the last surface if `upTo` exceeds it (the original throws).
- statsAt builds a moved list as the original does. `moved` and spotField's `pts` are built with loops.

## Checker runs

13 runs, 12 before this report and 1 after it. Probe runs used temporary edits to `bench/`, which I then restored.

| # | Entries | Result | First problem |
|---|---|---|---|
| 1 | 7 first-group | 3/7 | geometryProblems: L003 `??` on `s.t`, "f64 is never empty" |
| 2 | 4 | 1/4 | geometryProblems: L003 destructuring an optional `s` |
| 3 | 3 | 0/3 | geometryProblems: the same L003, after adding a null check |
| 4 | 4 | 2/4 | traceRay: L003 at the signature, `f64?` keys against optional keys (proposal passed; aimedRay's refused on the built list in `opt`) |
| 5 | 5 | 4/5 | aimedRay: L003 at the signature (new proposal passed) |
| 6 | 11 further | 7/11 | spotField: L003 `??` on `g[0]`, known length |
| 7 | 4 further | 3/4 | spotReport: L003 at the signature, built lists inside list items (proposal passed) |
| 8 | probe: `s.t` direct; `reduce` | 1/2 | spotStats: L002 no member `reduce` (the `s.t` probe passed) |
| 9 | probe: `s.t != null`; destructure after index | 0/2 | geometryProblems: L003 "f64 and null can never be equal" |
| 10 | all | 20/23, 3 proposed | traceRay: L003 at the signature (also BP180, no report yet) |
| 11 | probe: `const t = s.t` | 0/1 | buildSystem: WRONG, `t is undefined` |
| 12 | buildSystem, sag after restoring | 2/2 | BP180, no report yet |
| 13 | all, after this report | 20/23, 3 proposed; passing entries lower together | traceRay: L003 at the signature (the 3 expected refusals; exit 1) |
