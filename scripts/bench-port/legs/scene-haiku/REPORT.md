# Report: the camera's renderer in Bench

## Difficulty

**3 of 5.** Five of the seven entries are direct transcriptions of plain arithmetic and passed in the Bench tier on the first try. The difficulty sits in the render path. `pixelLevels` and `photograph` read hex colour strings and build per-shape layer lists at run time, and neither is possible in Bench. Getting them through the CPU tier meant reshaping the code in several places (see "What I bent"). The CPU-tier runs are also slow: one interpreted `photograph` call took 13 to 33 s on this machine.

## What I built

All code is in `bench/optics.js` (one file, no proposals). Seven entries pass:

- **Bench tier (5):** `camera`, `blurAt`, `limits`, `project`, `depthAt`.
- **CPU tier (2):** `pixelLevels`, `photograph`. Both need `text` (reading the hex digits of a colour string through `utf16Codes`) and `heap` (growable lists built with `push`). The checker's Bench attempt refused them with L012 and L007.

The checker's "together" step reports that all passing entries also lower as one program. The final full run reported 7 of 7 entries passing.

Inputs checked per entry: 100 (`camera`, `blurAt`, `limits`, `project`), 200 (`depthAt`), 160 (`pixelLevels`), 3 (`photograph`). The `photograph` count is much lower, which I take to be a time limit, not a choice of mine. The checker does not say.

`textPicture` is not written (the task excludes it). I did not open `original/examples/`; the checker supplied the inputs.

## What I guessed

- **Top-level constants with `Math`.** `const GOLDEN = Math.PI * (3 - Math.sqrt(5));` at the top of the file. The docs say intrinsics exist only in lambdas, so I expected this to be refused. The checker accepted it in both tiers.
- **Hex colour parsing.** Missing digits read as `NaN` (`?? NaN`), which matches `parseInt("", 16)`. For a malformed colour (a non-hex character, or a partial colour), `parseInt` stops at the bad character and mine does not, so those cases may differ. Every checker input was a well-formed `#rrggbb`. Uppercase digits are read as well.
- **Output format.** The `photograph` note says "A color is '#' and six hex digits", and it is not clear whether the `#` belongs in each pixel. The original writes six digits with no `#`. I first wrote a `#` before each pixel and the checker caught it (see Checker runs). I took the note to describe a colour, not a pixel string.
- **Stable sort.** The original's `sort` is stable (ES2019+). I assumed that when shapes have equal `z`, they draw in the order given. My rank rule depends on this, and the checker's inputs agreed.
- **`depthAt` without a sort.** The original sorts by `z` and returns the `z` of the first hit. Only that `z` is returned, so the minimum `z` over the hits gives the same answer. I assumed ties in `z` return the same value either way, which holds because only the value is returned.
- **`kind` values.** I assumed `kind` is one of the four enum values. Other values would fall through to the same branches as the original.
- **Wrong-length lists.** `pixelLevels` returns `[r, g, b]` from a list of three. I assumed the three levels are the whole numbers the original's `hex2` writes, so the level is `Math.round(clamp(v)^(1/2.2) * 255)`. The checker confirmed this on 160 inputs.

## Where the docs or rules misled me

- **The docs describe a different form.** `START.md`, `API.md` and `docs/kit/docs/lambdas.md` describe Dialects, Grammars, slots and Programs. None describes the plain `bench/<file>.js` form this task uses (top-level `const`/`function`, `import`/`export`, entry functions called by name). I had to take the Bench rules from `lambdas.md`'s subset and from checker messages. The task's own text, and `rules.md`, were the only sources for the file form.
- **Wrong location for L008.** The first refusal was `bench/optics.js:46: L008 'shape' may be empty here`, at a line inside `project`. The real cause was in `layersOf`, where I read `shapes[i]` under a bound taken from a different list. The message's fix line, `if (shape == null) return;`, would have added a check inside `project`, which would have hidden the cause. The message should point at the read that is not safe.
- **Fix line for a list read.** `L003 ... base[0] may be empty: check it in a const first, if (base[0] != null)` suggests a null-check. The lambdas doc suggests `?? <default>`. Neither is the natural answer for a fixed-shape record, and I changed the code to a struct instead (see "What I bent").
- **Ambiguous signature note.** The `photograph` note (quoted above) put a `#` next to "color" in a way that could be read as belonging to each pixel.
- **Unexplained final line.** The checker's last line reads `BP180 REPORT.md is missing` until `REPORT.md` exists. No document explains the `BP180` code.
- **Input counts.** The docs do not say how many inputs the checker runs per entry, or why `photograph` gets 3 and `pixelLevels` gets 160.

## What could not be expressed

- **Reading a colour string in Bench.** Bench cannot read characters of a string (L012). `utf16Codes()` is CPU-only. The smallest change that would let me write `pixelLevels` and `photograph` in Bench is a Bench-allowed read of a fixed-length string's code units (or a `parseInt(s, 16)` intrinsic). Either would also need the `?? NaN` case to be expressible.
- **Growable lists.** The per-shape layer list is built with `push` at run time, which is CPU-only (L012). I did not try a version that avoids the list (it would iterate shapes in rank order without storing them), because the colour read alone rules out Bench for both entries.
- **Returning closures.** The original's `camera` returns `blur` and `limits` as functions. Bench refuses escaping closures. The declared signatures already split these, so I wrote `blurAt` and `limits` as separate functions.
- **Hex output and hex input.** There is no number-to-hex (`toString(16)`, `padStart`) and no `parseInt`. I wrote the digits as character codes and built strings with `fromUtf16Codes` (CPU-only). The smallest change is a Bench `hex(n, digits)` intrinsic, and an intrinsic `parseInt(s, 16)` for the reverse.
- **Sorting.** There is no `sort` and no `.filter`/`.map` on lists in either tier as far as I can tell. I did not test whether `sort` exists in the CPU tier, so this is a guess, not a finding. I avoided both by using a minimum over hits and a rank rule.
- **Constant tables from `Array.from`.** The original builds its 128-entry offset table with `Array.from(...)`. Neither tier has it in the form I found (I did not test it directly). I used a per-sample function instead.

## What I bent

Each change below was made because of the language. Each has a cost in clarity or in run time.

1. **Closures to functions.** `camera` returns `{ eye, scale }` and no functions. `blurAt` and `limits` each recompute the same `blurScale(lens)` from the lens. The original computes it once in `camera`. Cost: small repetition, and a `blurAt` call does more work than the original.
2. **Offset table to a function.** The 128-entry `OFFSETS` table is replaced by `sampleAt(i)`, which computes one sample's offsets when called. The numbers are identical. Cost: `sin`/`cos`/`sqrt` are recomputed for every sample of every pixel (this is the main reason `photograph` takes 3 million steps per call).
3. **Sorting to ranks or a minimum.** `depthAt` keeps a running minimum over the hits, not a sort. `layersOf` computes each shape's rank in the original's draw order (larger `z` first, ties by index) and emits shapes in rank order. Cost: O(n²) per pixel in a loop over the shapes, which is at most 12.
4. **Colour arrays to structs.** `[r, g, b]` values became `{ r, g, b }`. The checker refuses unchecked reads of list items (L008, L003). Cost: longer code. Only `pixelLevels`'s output and the `layers` list stay as lists.
5. **Colour parsing.** `linear(hex)` (with `parseInt`) became `linearOf`, which reads character codes with `utf16Codes()` and a `hexValue` table, then applies `** 2.2` per channel. Cost: it is CPU-only, and it has the `NaN` edge cases above.
6. **Output formatting.** `hex2` (with `toString(16)` and `padStart`) became `level(v)`, which returns the number 0 to 255, plus `hexPair`, which writes two digits with `fromUtf16Codes`. Cost: more code, and `photograph` is string-building with `+` in a loop.
7. **Layer records.** The original's objects with closure fields became records pushed into a list. Cost: a growable list, which is what forces the CPU tier.
8. **Proposed signatures.** None. I considered an adapter that would parse each colour to three numbers before the call. I did not write it: the parsing and the power-2.2 step are part of the computation, and `task.md` says an adapter may only change shapes.

## Checker runs

Six runs were logged in `log.jsonl` before this report, and one more after it. First problem of each:

1. `check.sh camera blurAt limits project`: all four pass. No problem.
2. `check.sh depthAt`: passes. No problem.
3. `check.sh pixelLevels photograph`: refused. First problem: `bench/optics.js:46:32: L008 'shape' may be empty here` (the list read in `layersOf` was under the wrong bound; fixed by iterating the list it reads).
4. `check.sh pixelLevels photograph`: `pixelLevels` passes in the CPU tier. `photograph` WRONG: the rows had a `#` before each pixel, which the original does not write (my error; fixed).
5. `check.sh photograph`: passes (3 of 3 inputs, CPU tier, about 13 s).
6. `check.sh` (all): 7 of 7 pass. The only non-pass line was `BP180 REPORT.md is missing`, which this report resolves.
7. Final `check.sh` after this report was written: 7 of 7 pass, no `REPORT.md` line. `log.jsonl` now has 7 lines, so seven runs in total.
