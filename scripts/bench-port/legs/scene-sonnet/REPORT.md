# Report: a camera's renderer, in Bench

## Difficulty

**2 of 5.** All seven entries passed on the first checker run. The work was in choosing replacements for what the original gets from JavaScript (closures, `map`/`filter`/`sort`, object spread, `parseInt`, `toString(16)`, `padStart`, a table built with `Array.from`). Each had a documented route. Finding what the list surface is took the most reading.

## What I built

`bench/lens.js` (camera, blurAt, limits, project, the outline test, ground depth), `bench/depth.js` (depthAt), `bench/render.js` (colors, paint, background, layers, pixelLevels, photograph). No `proposals.js`.

**7 of 7 pass the declared signatures.**

| Entry | Tier | Matching inputs |
|---|---|---|
| camera, blurAt, limits, project | Bench | 100/100 each |
| depthAt | Bench | 200/200 |
| pixelLevels | CPU | 160/160 (24 also in the interpreter) |
| photograph | CPU | 3/3 (1 also in the interpreter) |

The passing entries also lower together as one program. photograph used at most 2,190,587 steps and 295,144 list items in one interpreted call (limits 10,000,000 each), so a 64x48 picture at 128 samples and up to 12 shapes fits. I only know the figure for the inputs the checker ran.

The two renderer entries are CPU tier for three reasons:
- **Text.** The color is a string, and reading it needs `utf16Codes()`.
- **Heap.** The sample table and the sorted layer list are built at run time.
- **Loop.** I wrote the insertion sort with a `while`.

Only the first is forced by a documented rule (see What I bent).

## What I guessed

- That the Definition API's lambdas have no `sort`, `filter`, `map`, `reduce` or `Array.from`. `docs/kit/docs/lambdas.md` lists none. `docs/kit/lower/README.md` describes "Queries" (`filter`, `find`, `some`, `every`, `reduce`) as list operations an environment declares, and says there is no `map`. I did not try any of them against this checker, so some may work.
- That `%` on non-integers, `**` with a fractional exponent, `& 1` on a negative floor, and `Math.round`/`Math.floor` behave as in JavaScript. The matching outputs bear this out for the inputs run.
- That f64 has no methods (`toString(16)`) and there is no `parseInt`. I did not try them. I wrote a 16-string table instead.
- That a color is always `#` and six hex digits, as the signature note says. My digit reader accepts either case and does not imitate `parseInt` on malformed text.
- That a `?? <default>` on a read that cannot be empty is the intended way to satisfy the checker (`codes[at] ?? 48`, `HEX[n] ?? ""`).

## Where the docs or rules misled me

Nothing I used behaved differently from its page. Gaps and friction:

- The list operations available to a Definition API lambda are not stated in `docs/kit/docs/lambdas.md` ("The Runtime Subset"). It says what syntax is allowed but not whether `sort`, `filter` or other list methods exist. The only mention I found is in `lower/README.md`, which is written around the DMG dialect.
- `lambdas.md` says a constant is "plain data. Lambdas may read it", without saying whether its initializer may call a helper. I probed it (run 2): L004, "A const may not 'call sampleOffsets'". `define/README.md` explains that only a Dialect with `constants: { calls: "pure" }` allows it. A porter who cannot edit the Dialect has to find that in a second page.
- In the same probe, the first diagnostic was an L012 at the table helper ("no tier: "cpu" slot calls it, so it runs Bench"), ahead of the L004 that was the real cause. The L012 fix text also suggests `w.board` and `w.pool(name)`, which are DMG names that do not exist here. The L014 that followed says "a constant is an expression of literals and other constants", which `define/README.md` contradicts for Dialects with `calls: "pure"`.
- `lambdas.md` says "Nothing else is free, not even `Math` or `NaN` unless the Dialect declares it". That is consistent with task.md, which lists what this checker declares.

## What could not be expressed

- **A computed constant table** (the 128 sample offsets). A constant cannot call a helper here, and a Bench helper cannot build a list. I build it once per call in the CPU tier. The smallest change: allow pure calls in constants for this checker's Dialect (`constants: { calls: "pure" }`), plus a bounded way to build a list in Bench, such as a fixed-count list constructor or `map` over a bounded list. The setting alone would not be enough if the helper still needs `push`.
- **Reading a string in Bench.** `utf16Codes()` is CPU only, by design. The smallest change: a bounded read, such as a fixed-length `str` or an intrinsic that parses a hex color.
- **A sorted copy of a bounded list in Bench.** I found no documented sort. The smallest change: a stable `sorted(list, key)` that keeps the list's max.
- **Object spread** (`...project(cam, s)`) is not allowed (S109 per the docs, not tried). I wrote the fields out, at the cost of one line.

## What I bent

| Original | Mine | Cost |
|---|---|---|
| `camera` returns closures `blur`, `limits` | top-level `blurAt(lens, d)`, `limits(lens)`; three small helpers (`focalOf`, `focusOf`, `cellsPerMmOf`) share the setup (as the signatures ask) | `f` and `s` are recomputed per blur call; slightly longer |
| `depthAt` sorts by z and returns the first hit | one pass keeping the least z among hits, with a `found` flag | about the same length, still Bench, arguably clearer. Assumes no NaN depths, where a JavaScript sort has no defined order anyway |
| `OFFSETS` constant from `Array.from` | `sampleOffsets()` pushes 128 records, once per call | CPU tier (heap); rebuilt on every pixelLevels call |
| `filter().sort().map()` | `layersOf`: one loop with `push` and a hand-written stable insertion sort | the largest workaround: about 20 lines for 4, with null checks on both swapped reads; CPU tier (heap, loop) |
| `linear` with `parseInt(slice)` | `utf16Codes()` plus `hexDigit` and `channel` | about 8 lines for 1; CPU tier (text, heap) |
| `toString(16).padStart(2, "0")` | `HEX` table indexed by high and low digit | 3 lines, readable |
| color arrays and `for n < 3` loops, `color[n] +=` | `{ r, g, b }` records and three scalar accumulators | repeated lines for each channel; avoids list stores |
| `...project(cam, s)` | fields copied by name | trivial |
| `const ry` and depth inline in `depthAt` and `photograph` | shared `groundDepth` | none |

**On the tier.** pixelLevels is CPU as I wrote it, which is the natural way. Much of that could be avoided: the offsets could be computed inside each sample loop, and the layers could be visited in order by repeatedly picking the next farthest shape, with no list. The color string is the remaining obstacle. Since Bench may compare and concatenate strings, a color could in principle be recovered digit by digit by comparing it with growing prefixes. I did not build or test that: it would be a contortion that works against the stated rule that reading characters is CPU only. So I do not claim a Bench renderer is impossible, only that I found no natural one.

GLSL: no Bench entry passes the shader target as written, because each takes a struct or a list of structs (R002), and most also hold f64 (R001).

No proposed signatures.

## Checker runs

4 runs.
1. Full check: 7 of 7 entries passed; the only problem was BP180, REPORT.md missing.
2. `pixelLevels` alone, with a temporary probe (the offsets as `const OFFSETS = sampleOffsets()`): refused, first problem L012 at bench/render.js:9, then L004 and L014. I restored the file afterwards.
3. Full check after writing the report: 7 of 7 passed, no problems.
4. Full check after replacing the literal 64 and 48 in render.js with the imported WIDE and HIGH: the final confirmation.
