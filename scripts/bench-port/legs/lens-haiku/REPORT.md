# REPORT: the lens bench's optics in Bench

## Difficulty

**4 of 5.** The arithmetic ports directly. What made it hard was the data: the entries take and give records with optional keys and variable-length lists, and Bench has no way to read an absent optional field, no way to return a record whose keys differ by path, and no way to build a list whose length depends on the data without the CPU tier. Each of those cost a signature proposal or a restructured return. The first-order and geometry arithmetic passed in Bench with little change.

## What I built

Files, all under `bench/` except `proposals.js`:

- `bench/geometry.js`: `indices`, `sag`, `geometryProblems`, `buildSystem`
- `bench/paraxial.js`: `firstOrder`
- `bench/trace.js`: `traceRay`, `atPlane`, `aimedRay`, plus the helpers `rayOut`, `launch`, `planeHit`
- `bench/setup.js`: `setup`, `fieldConfig`, `sensorSides`, `pupilGrid`, plus the helper `systemOf`
- `bench/spots.js`: `chiefAt`, `spotField`, `spotStats`, `statsAt`, `bestShift`, `diffractionMtf`, `mtfCurve`, `spotReport`, plus the helpers `chiefFlat`, `fieldFrom`, `columnX`, `columnY`
- `bench/fans.js`: `fan`, `lsa`, `curvature`
- `proposals.js`: five proposed signatures (below)

**Results from the final `./check.sh` run:**

- **18 of 23 entries pass as declared.**
  - Bench tier (11): `indices`, `sag`, `firstOrder`, `atPlane`, `setup`, `fieldConfig`, `sensorSides`, `diffractionMtf`, `spotStats`, `statsAt`, `bestShift`.
  - CPU tier (7): `pupilGrid`, `mtfCurve`, `chiefAt`, `spotField`, `fan`, `lsa`, `curvature`. The CPU tier is there because these build lists by `push`, or call a helper that does.
- **5 more pass only with a proposed signature** (all CPU tier): `geometryProblems`, `buildSystem`, `traceRay`, `aimedRay`, `spotReport`. Each declared form was refused by the checker, and each proposal's inputs and outputs matched the original.
- The checker reports that the passing entries also lower together as one program.

Matches against the original, from the final run: `indices` 200/200, `sag` 300/300, `firstOrder` 200/200, `atPlane` 100/100, `setup` 200/200, `fieldConfig` 200/200, `sensorSides` 50/50, `pupilGrid` 7/7, `diffractionMtf` 200/200, `mtfCurve` 40/40, `spotStats` 60/60, `statsAt` 60/60, `bestShift` 60/60, `chiefAt` 80/80, `spotField` 24/24, `fan` 24/24, `lsa` 24/24, `curvature` 16/16. Proposed: `geometryProblems` 200/200, `buildSystem` 150/150, `traceRay` 400/400, `aimedRay` 250/250, `spotReport` 6/6.

No run-time budget trap was reported. The budget lines showed the largest interpreted call at about 33k list items (`spotField`).

### The proposals (`proposals.js`)

Each proposal changes the shape of a value and nothing else. Where the original's record has optional keys, the proposal either types them as `opt()` on input, or returns a flat record with flags and an adapter that puts the keys back.

1. **`geometryProblems`, `buildSystem`**: `WRITTEN.t` and `WRITTEN.stop` are `opt(...)` on input, because a plain `f64`/`bool` field cannot be read when absent. `buildSystem`'s `catalog` is declared as its own struct.
2. **`traceRay`**: returns `TRACE_FLAT`, one record shape with `hasAt` and `hasEnd` flags. The `result` adapter (`asTrace`) emits `at` and `x..dz` only when the flags say so.
3. **`aimedRay`**: returns `{ found, ray }` with `ray` a `TRACE_FLAT`, and the adapter gives `null` when `found` is false.
4. **`spotReport`**: returns `f0, f1, f2` (each a field record) and six MTF curves `m00..m21` as separate record fields. The adapter builds the declared `fields` list and the six-item `mtf` list.

## What I guessed

- **Entry shape.** I took `export function <entry>` in `bench/` as the entry, with its parameter and return types taken from `signatures.js`. I took the rule "every file's top-level names share one namespace" to mean names must be unique across files, and that a name read from another file must be imported.
- **Optional struct keys.** I read `struct({...}, { optional: [...] })` as "the record may omit this key". The docs do not say how a read of such a key is typed. I found it is typed as the plain type, and I did not find any Bench form that gives it a default. The proposal's `opt()` is my guess at the fix.
- **Null and absence.** I relied on the task's statement that an absent field and `null` compare equal, and on the checker's own output, which agreed.
- **Flag meaning.** For `traceRay`, `hasAt` is true on the blocked and `k < 0` paths, and `hasEnd` is true on the path that reaches the end. Those are the paths where the original returns `at`, and `x..dz`, respectively.
- **`stopI` out of range.** `aimedRay` finds the stop surface's `z` by a loop, and uses `0` when there is no valid stop. The original would throw. I assumed no checked input reaches that case, and the checker agreed.
- **`firstOrder` on an empty surface list.** I assumed `sys.surf` is non-empty, so `lastZ` taken by a loop is the last surface's `z`.
- **Air index.** `indices(1, 1)` stands in for the literal `[1, 1, 1]` (see below). I guessed that `indices(1, 1)` gives the same three values, which holds because its delta is 0.
- **Interpreting `fieldConfig`.** I read the original's `S.cfg(f)` as a function of `setup(sys, params, focus)`, and reproduced it per call.

## Where the docs or rules misled me

1. **Optional struct keys, and `??`.** `API.md` ▸ Types lists `struct({…}, { optional })` and `opt(t)`. `lambdas.md` says the left side of `??` must be "an item of a list or an optional". Neither says what a read of an optional struct key is typed as. In practice the read is typed as plain `f64`/`bool`: `s.t ?? 0` gives `L003 'f64 is never empty'`, and `s.t == null` gives `L003 'f64 and null can never be equal'`. The fix line for the first says "Drop the '?? …': s.t is always there", which is wrong for an absent key. At run time the key is absent, and the checker printed `result.surf[3].t is undefined, the original's is 0`.
2. **Bounds proof and length aliases.** `lambdas.md` says a counted loop `for (let i = 0; i < <list>.length; i++)` proves `<list>[i]` is not empty, on a parameter or a local. It does not say that a `const n = surface.length` alias breaks the proof. My `geometryProblems` used `n` and got `L008 's' may be empty` on every use. The proof also fails on a member: `sys.surf[i]` with `sys` a parameter is refused until `sys.surf` is bound to a local. Both fixes were mechanical once found, but the docs state neither.
3. **Returns with different keys.** Nothing in the docs says that a function returning a record with optional keys on different paths is a union of record shapes, and that the declared type does not join them. The checker reports `L003 This is {…} | {…} | {…}, but … needs {…}` at the signature, which says what is wrong but not that the cure is a flat type.
4. **Growable lists in list items.** `lambdas.md` says growable lists "cross record fields, not a list's items". That rule is clear, but the error the kit gives for it (`L003 … needs … 41`) does not mention it. I found it by trial.
5. **Loop-bound messages.** For `for (let k = 1; k <= K; k++)` with `K` a numeric argument, the L007 message says "not a constant, a param or a declared size", while its fix line says "a constant, a list's length or a member its Dialect declares a size". The two disagree about whether a parameter counts. I did not test the `<` form.
6. **Constant that calls a function.** `const GRID = pupilGrid(4)` at top level gives `L004 A const may not 'call pupilGrid'`, plus `L014` where it is used. The message is clear. The docs' statement that constants are "plain data" says the same thing, but only in passing.
7. **Namespace and crash.** `R1` says the namespace is shared. In practice a name declared in two files gave a per-file `BP104` diagnostic, but when `systemOf` was declared in both `spots.js` and `fans.js`, the three `fans` entries (`fan`, `lsa`, `curvature`) crashed the checker: `KIT CRASH … 'systemOf' is declared twice among a program's helpers and constants … this is a kit bug: report it`. That is a kit bug (the crash should be a diagnostic), not a doc issue. Reading a name from another file also needs `import` (`BP106`), which R1's "share one namespace" does not make obvious.
8. **Which tier ran.** For an entry whose Bench refusal is a type error (not `L012`/`L007`), the output printed no CPU attempt. I could not tell from the output whether the CPU tier was tried. In every case where a CPU attempt was printed, its reason was a tier-only construct.
9. **Advice in the `L008` fix line.** `if (s == null) return;` is the suggested fix for a possibly-empty index. I did not verify that the early-return narrowing works. I also saw a ternary null check (`ref === null ? a : ref[0]`) fail to narrow, so the suggestion was not the whole story.
10. **`push` fix example.** The `L003` fix line for an empty `surf` suggests `push({ kids: [<first item>] })`, a tree example that does not match this case. It is not wrong, but it does not help.

## What could not be expressed

1. **A list whose length depends on the data, in Bench.** `geometryProblems`, `buildSystem` (`surf`, `unknown`), `traceRay` (`pts`), `mtfCurve`, `pupilGrid`, `fan`, `lsa`, `curvature`, and the trace-based spot entries all need it. Bench has no way to build such a list (no `push` and no filter). They run in the CPU tier by `push`. Smallest change: allow `push` in a Bench loop whose count is bounded, with the list's declared `max` as the bound.
2. **Reading an optional struct key with a default.** `s.t ?? 0` and `s.t == null` are both refused. Smallest change: type an optional key as `opt(t)` when read (or allow `== null` on it). With that, `buildSystem` and `geometryProblems` need no proposal.
3. **A return whose keys differ by path.** Each return literal is its own record shape, and the kit does not check them against the declared return type. Smallest change: check each `return` against the declared type (contextual typing), so that a return may leave out an optional key.
4. **A growable list inside a list item.** `spotReport` needs six curves and three field records inside a list. Smallest change: allow a growable list inside a record that is itself an item of a growable list.
5. **Narrowing a possibly-empty value by a ternary.** `ref === null ? cx : ref[0]` still gives `L008 'ref' may be empty`. I did not test whether an early `if (ref == null) return` narrows. Smallest change: narrow on the branch of a `=== null` ternary.
6. **List combinators.** `map`, `reduce`, `findIndex`, `includes`, `flatMap` and `Array.from` are not available in Bench (`L002`, `L005`). I rewrote each as a loop. Smallest change: a small fixed set of bounded combinators.
7. **A numeric argument as a loop bound.** `for (let k = 1; k <= K; k++)` with `K` a function argument gives `L007`. The kit's own message says a parameter may bound a loop, but `K` did not. Smallest change: a declared `max` on an argument, used as the bound with `i < K`.
8. **Constants that compute.** A top-level constant cannot call a function (`L004`), so a grid computed by `pupilGrid(4)` must be recomputed on each call. Smallest change: a constant may be the result of a Library function, computed once.

## What I bent

Each entry below is a place where I wrote the computation differently from the original, and what it cost.

1. **Five signature proposals** (`proposals.js`). See the list above. Cost: the adapters now do the reshaping that the original's return object did directly, and a reader has to read the adapter to see the declared shape. `TRACE_FLAT` uses flags and zero-fills for absent keys.
2. **Optional fields read as `opt()`.** `geometryProblems` and `buildSystem` use `t ?? 0` and `stop ?? false` on the proposed types. Cost: none to behaviour; the defaulting is now visible.
3. **Air index.** `buildSystem` writes `indices(1, 1)` for `[1, 1, 1]`. The literal was refused: once the record is pushed into a growable list, the literal's type and `indices`' fixed type do not join. Cost: a reader must work out that `indices(1, 1)` is `[1, 1, 1]`. I left a comment.
4. **Bounds proofs by local binding.** `const surf = sys.surf` and `i < surf.length` in `trace.js`, `setup.js`, `spots.js`, `fans.js`. Cost: a local per function.
5. **Length aliases removed.** `geometryProblems` loops `i < surface.length` directly. Cost: a repeated expression.
6. **`prev` as a flag.** `aimedRay`'s `prev = null` becomes `hasPrev` plus four scalars. Cost: four variables instead of one record.
7. **Dynamic index with a default.** `s.n[w] ?? 1` in `firstOrder` and `traceRay`, where `w` is an `f64`. The default never fires for `w` in 0..2. Cost: a dead default in two places.
8. **`firstOrder`**: `lastZ` is taken by a loop, not `surf[surf.length - 1]`. `[0, 1, 2].map(...)` becomes three explicit `run` calls, and `near` is restructured so that `objDist === 0` uses the infinity runs. Cost: repetition.
9. **`aimedRay`** returns `{ found, ray }`, with `ray` the last trace when not found, where the original returns `null`. Cost: the adapter must re-make the `null`. The `zs` lookup is a loop, not `sys.surf[sys.stopI]`, so a `-1` stop index gives `zs = 0` instead of a throw.
10. **`rayOut`** is a twelve-argument constructor for `TRACE_FLAT`, and every `return` in `traceRay` calls it. Cost: noisy call sites.
11. **`setup`** returns no `cfg` closure and does not mutate `sys.rs`. `fieldConfig` and `systemOf` take the stop opening from the returned `rs`. Cost: `setup` runs again on each `fieldConfig`, `chiefAt`, `spotField` and `fan` call, where the original ran it once. `spotReport` runs `setup` once and `fieldConfig` four times.
12. **`chiefFlat`** replaces the original's `chiefAt` for internal use, because the `opt` list from `chiefAt` cannot be indexed after its null check. The entry `chiefAt` wraps `chiefFlat`.
13. **`fieldFrom`** replaces `Array.prototype` calls with loops. It also takes the grid as an argument: `pupilGrid(4)` is computed once per call of `spotField` and `spotReport`, because a top-level `GRID` is refused.
14. **`statsAt`** computes the shifted means and spreads directly, without building a shifted list (a list of new records is not buildable in Bench). The arithmetic is the same, so the two stats agree to the checker's tolerance.
15. **`columnX` and `columnY`** replace the original's `.map(p => p.x)`.
16. **`spotReport`** calls `fieldFrom` three times, with `FIELDS` indexed by constants, and returns `f0..f2` and `m00..m21` (see proposal 4). The diffraction curve is built by a loop.
17. **`curvature`** builds `good` as one `&&` chain, and `focusT` takes trace records and the chief ray. `zs` and `h` are computed as in the original.
18. **`fan`** returns `[]` before any push when there is no chief ray, as the original does.
19. **Helpers exported across files.** `chiefFlat`, `planeHit`, `systemOf` are exported so other files can import them. `planeHit` takes scalars so that `atPlane` and the trace records share one function (a helper's parameter takes one type across all its calls).
20. **`geometryProblems`** guards `surface[i + 1]` with `if (next != null)`. The index is always in range inside the `i < surface.length - 1` test, so the guard never fires.
21. **`buildSystem`** uses a catalog loop instead of an index, a `stopI` loop instead of `findIndex`, and the `unknown` list is a plain push.

## Checker runs

22 runs, logged in `log.jsonl` (22 lines). First problem of each, in order:

1. `indices sag geometryProblems buildSystem`: `geometryProblems` L008 `'s' may be empty` (geometry.js:20).
2. `geometryProblems buildSystem`: `buildSystem` L003 result shape (growable list where a 20-item list is declared).
3. `buildSystem` with `indices(1, 1)` for air: WRONG, `result.surf[1].stop is undefined`, the original's is `false`.
4. `buildSystem` with `stop: s.stop === true`: WRONG, `result.surf[3].t is undefined`, the original's is `0`.
5. `geometryProblems buildSystem` null-test probe: `L003 f64 and null can never be equal`.
6. `indices sag geometryProblems buildSystem` with proposals: `geometryProblems` L003 `'??' needs a possibly-empty value on its left`.
7. `buildSystem` with the `stopI` fix: `buildSystem` L003 `'??'` on `s.stop` (declared form).
8. `firstOrder`: PASS.
9. `traceRay atPlane aimedRay`: `traceRay` L003 result shape (union of records).
10. `traceRay aimedRay buildSystem geometryProblems` with the first proposal: `traceRay` L003 union at the signature; proposal REFUSED.
11. `traceRay aimedRay` with full-key records: L003 union of records, with `null` fields.
12. `traceRay aimedRay` with flat records and proposals: declared forms REFUSED (L003 union, then `aimedRay` L003); proposals PASS.
13. `setup fieldConfig sensorSides pupilGrid`: `setup` L008 `'sys.surf[i]' may be empty`.
14. `setup fieldConfig sensorSides pupilGrid` after binding `surf`: `setup`, `fieldConfig`, `sensorSides` PASS in Bench; `pupilGrid` PASS in the CPU tier.
15. The eight spot entries: `spotField` L008 `'ref' may be empty`.
16. `spotField spotReport chiefAt`: `spotReport` L003 growable inside list items (the declared shape).
17. `fan lsa curvature`: KIT CRASH, `'systemOf' is declared twice`.
18. `fan lsa curvature chiefAt spotField spotReport`, after moving `systemOf`: `spotReport` L003 (declared form only; its proposal passes).
19. Full run: 18 of 23 declared, 5 more with proposals. First refused entry: `geometryProblems` in its declared form (`L003 '??' … s.t`).
20. `buildSystem spotField` with the literal air index (experiment; the `GRID` substitution had not applied, so `spotField` still used `pupilGrid(4)` per call): `buildSystem` L003 `n` growable vs `[f64; 3]`; `spotField` PASS on the CPU tier.
21. `spotField` with top-level `GRID`: `spotField` REFUSED, first `pupilGrid` L007 loop bound; `GRID` refused L004 `A const may not 'call pupilGrid'`. Reverted.
22. Final full run: 18 of 23 declared, 5 more with proposals. First REFUSED entry: `geometryProblems` (declared form).

Not done: I did not test the `if (x == null) return` narrowing form, a numeric-argument loop bound in the `<` form, or the GLSL remarks (informational only). I did not read the kit's source, nor the checker's. The folder also holds `transcript.jsonl`, `stderr.txt` and `wall.txt`, which the task does not mention; I did not open them.
