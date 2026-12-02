# REPORT: Grotesk, completed

Built by a Sonnet agent against `COMPLETE.md` (25 items plus a limits section) on 2026-12-02, merging the two trial legs (Haiku's idea of naming a height instead of repeating a literal; Sonnet's face parameters). Neither leg's geometry survived: 70 glyphs were rewritten around one shared face object. Difficulty 3 to 4 of 5 (the geometry took the time). `wb check`: 0 errors, 11 examples, 4 refusals, 2 of 2 tests, 10 to 40 s. Not looked at in the page: dragging a handle, the `.glyphs` and `.svg` output, the last tweak (frame narrowed, right-hand handle labels right-aligned).

## What it is

70 glyphs (A to Z, a to z, 0 to 9, and `space . , - : ! '`; accents and other symbols show as a visible red `.notdef`), drawn from 15 face params (x-height, cap height, ascender, descender, stem, contrast, roundness, width, slant, overshoot, serif, bearing, tracking, a-storey, g-storey). 12 Grips on those numbers, a Kerning tab (26 pairs), typed text and a specimen, 11 faces (regular, light, bold, black, condensed, wide, italic, slab, geometric, high-contrast, squircle, each a gallery entry), a metrics table, `.glyphs` and `.svg` actions, four refusals (T100, T102, T104, T106; T101, T103, T105, T107, T108 are written without a refusal example).

## The shared-number finding

**Mechanism chosen: params, read by a runtime that draws every glyph.** The runtime reads the 15 params into one object `F` and every glyph recipe reads only `F`, so a Grip on `param.xHeight`, or a panel slider, moves every letter. Weighed: a symbolic height in a glyph call (`.stem({ x, from: "baseline", to: "xHeight" })`, kept for Program-drawn glyphs); a literal per call (cannot be shared); `$` in a lambda (needs a Dialect Math object, and a lambda cannot return outline geometry).

**What the kit could not say:** `.glyph("n").stem({ x: 0, from: "baseline", to: "xHeight" }).arch({ x0: 0, x1: "nWidth" })` where a number argument is arithmetic over face params. A `data("number")` argument takes only a literal; `$` exists only inside a Runtime Lambda. So the 70 recipes live in runtime JS, not Program text; only extra or replacement glyphs are Program calls. **Smallest change:** let a `data("number")` slot accept a param reference (`$.xHeight`) that the page writes through on a Grip drag, or add a numeric lambda convention usable as a glyph argument. (This is B4 in [the options doc](../../../project/2026-12-02-composition-and-friction-options.md).)

## COMPLETE.md

Met by building and rendering outlines at default and extreme settings; page behavior (drag, export contents) not exercised. Partly: 5 (the two-storey g is the weakest drawing), 12 (serifs on the main stems of most letters; round and diagonal forms stay plain), 19 (Grips not dragged; handles cluster near the first letter on narrow panes), 25 (extremes at stem 200, width 0.6 and 1.7 not rendered). Not met: none. Limits: no overlap removal, no variable font, no interpolation, no per-glyph editing. Weakest glyphs: two-storey g, G, y tail, 9 tail, shallow K and R legs.

## Kit gaps

1. **OOM from judging panel `edit` sliders:** 26 kern sliders at 120 steps each (about 3,100 rebuilds) killed the worker ("JS heap out of memory"). Reduced to step 10 over -200..100. (The judging fix of `a16c8b0` came after the leg's first runs; this one may be cheaper now: retest before accepting the cap.)
2. Math is not allowed in UI lambdas, including a table column's `value`.
3. `ctx.error`'s `at` must name an existing call, so a child glyph cannot be pointed at from the root check.
4. A single `each` Grip (`each: "dials"`, `to` a lambda returning a string from state) places every handle and names every target, and avoids the unanchored-Grip gap (no item, no handle).
5. Not tested: whether a typed text survives a Grip commit's rebuild (`text` has `delivery: { keepLast: 1 }`).

## Where the brief was wrong

`scripts/pkg/hash.js` rewrites the whole `files` list; only `lib`, `modules` and `examples` are by hand. `wb check` is 9 to 40 s (each example plays 4 s plus panel judging), not instant.
