# Grotesk: what a person experimenting with a type-design workbench expects

Written before the build (2026-12-02), from the domain (a parametric grotesque sans, as a type designer works in Glyphs or RoboFont, and as the Grotesk sketch in `project/2026-11-27-workbench-sketches.md` describes it), not from the two trial legs, which drew 6 and 7 glyphs. Each item is checkable; REPORT (the build's final message) says met, partly or not met.

## The character set
1. **Lowercase a to z**, all 26, each recognizably its letter. Check: the specimen view shows them.
2. **Uppercase A to Z**, all 26. Check: same.
3. **Digits 0 to 9.** Check: same.
4. **A few marks: space, period, comma, hyphen, colon, exclamation point, apostrophe.** Not covered, plainly: accented letters, ? ; " ( ) / & @ % $ # + = and every other symbol and script. They are the .notdef (item 22).
5. **Single-storey or two-storey a, and single-storey or two-storey g**, each chosen by a setting. Check: a and g change shape on the page, all other letters stay.

## Face-level numbers (each moves every letter that depends on it)
6. **x-height, cap height, ascender, descender** are each one number that every glyph reads. Check: moving x-height changes a, e, n, o, r, s, u and the rest of the lowercase at once; no glyph holds its own copy.
7. **Stem weight** (the thick stroke), one number for every glyph.
8. **Contrast** (how much thinner the horizontal strokes are than the stems).
9. **Roundness**, from a rounded square (a squircle) to a circle, for every curve.
10. **Width**, a proportion that narrows or widens every glyph without thickening the stems.
11. **Slant**, in degrees, for an oblique.
12. **Optional slab serifs** on the main stems, from none to long. Check: i, l, H, I, N, M, T, E and others gain feet; round forms stay plain.
13. **Overshoot**: round forms rise above x-height and cap height and sink below the baseline by this much.

## Spacing
14. **Automatic side bearings** from each glyph's drawn width, one number; **tracking** added to every pair.
15. **Kerning pairs** in the Program text (at least 20 common pairs: AV, AT, LT, To, Wa, Yo, and the like), each editable on the page, and applied in every set text. Check: setting "AV" is tighter than "A" plus "V".

## Seeing it
16. **Type any text and see it set in the face**, with kerning, at a size that fits the view. Check: a typed word draws.
17. **A specimen**: the whole character set in lines, and a pangram, drawn from the same numbers, so every change shows everywhere at once.
18. **Guides**: baseline, x-height, cap height, ascender and descender drawn as labeled lines.
19. **Grips bound to the face-level numbers**: a handle on each guide line for x-height, cap height, ascender and descender; one beside a stem for stem weight; handles for contrast, roundness, width, slant, bearings and serifs. Dragging one changes the Program's text on release and moves every glyph.
20. **A metrics table**: one row per glyph with its advance, side bearings, bounds, contours and nodes.

## Starting points and export
21. **Presets**: at least a Light, Regular, Bold and Black weight, a Condensed and a Wide, an Italic, a Slab, and a single-storey geometric. Each is a short Program. (Gallery entries; the page itself runs one Program.)
22. **A typed character the face lacks is a visible .notdef box**, never silently skipped and never a crash. Check: type `?` or an accented letter.
23. **Export a .glyphs file** (all glyphs, the master's metrics, the kerning pairs) and an **SVG specimen**.

## Looking close (Ben, 2026-12-11)
26. **A Close up** that draws a few chosen characters big: click a letter in the text or the specimen, or type up to eight. Zoom to 16 times with buttons or a slider, drag to move, Fit to start over. Check: click a letter, press +, drag.
27. **A curvature comb** along every outline in the Close up, switched on and off: teeth stand off the outside of each bend, longer and redder the tighter it is; straight lines have none. With it off no curvature is computed. On-curve and off-curve points and handles can be shown with it.
28. **Jumps are marked**: where curvature steps (a ring and a step in magenta) or the direction turns slightly without making a corner (a red ring), inside a contour and where one contour runs straight on into another. Check: the foot of the arch of n.

## Errors and edges
24. **A mistake in the Program is refused with a message and a fix**: x-height above cap height, a descender at or above the baseline, a kerning pair that is not two characters, a missing param, a custom glyph with no code point. Check: `refusals/*.js`.
25. **Extremes behave**: stem weight at its limits, contrast at 0 and at its maximum, a very wide or narrow face, a slant of 20 degrees, a long text, an empty text. No glyph turns inside out or leaves the page.

## Honest limits (checked against the list above, not hidden by it)
Overlapping contours are exported overlapping (no overlap removal). No variable font, no TTF or UFO, no ink traps, no interpolation between two settings, no double-click editing of a single letter's points. No wheel or pinch zoom (Bench has no such gesture). The comb reads the contours as drawn: overlaps are not merged, so it also runs along edges hidden inside the ink. The diagonal strokes (K, M, N, R, V, W, X, Y, Z, k, v, w, x, y, z) have flat horizontal ends, not hand-tuned joins.
