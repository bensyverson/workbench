# Task: a typeface workbench

You build a **workbench for designing a sans-serif typeface**: a language in which a face and its letters are written as a Program, and a page where the letters are drawn, a word is set in them, handles change the Program, and the font is saved. You build it with the Workbench Kit, from its documentation alone.

## What the person who asked wanted

> A DSL for Grotesk-style typeface design. The builder pattern allows individual letters, groups of letters, or the entire face, to be built from components. The user can express things like the roundness/squircleness of the round forms, angle of attachment between arched/round forms and a straight stem, narrowing of forms as they join, light/ink traps, and obviously weight, contrast, width, and face-level things like x-height, cap height, and so forth. In this face it should be possible to compose a two-storey or single-storey `a` and `g`, a `G` with different leg styles, different `R` and `K` strategies, `Q` stroke options.
>
> Bonus points if the font can be produced as a variable font.
>
> At the end, the font can be emitted as an open format like .glyphs or robofont, or perhaps even a compiled font.
>
> **Who:** Users who want to quickly generate a unique sans for a project, or experiment with different proportions.
>
> **How they interact & what they see:** A Glyphs-like UI, where you can type words in your font, and double click to edit a letter. The UI should show bezier points as hidden/disabled, and instead reveal handles which correspond to the builder properties, placed where they make the most sense in-context (e.g. stem width on the side of the stem).

## This slice

All of the sketch is more than one session's work. This slice is the loop through it, in a few letters:

1. **A language.** A Program names a face and gives its proportions as numbers (a stem width, a contrast, how round the round forms are, an x-height, a cap height: your names, your choice of which to offer). Each glyph is built from **components**: stems, bowls, arches or arcs, whatever you call them, joined as the Program says. A glyph is a few builder calls, and every number in them is a **literal written at its call**. You choose the glyphs; build **at least six**, with at least one straight stem and at least one round form.
2. **The letters, drawn.** A view draws the glyphs' outlines as SVG `path` elements in the page. The outlines are computed from the Program's arguments by your code, from first principles: curves from the roundness, stems from the stem width. No outline is typed in as path data, and no font file is read.
3. **A word.** The person types a word into a text Control, and the page sets it in the font, glyph after glyph at each one's advance.
4. **Handles.** Handles in the picture, bound to **arguments of builder calls**: dragging one writes the new number back into the Program's text, and the outlines follow. Offer at least two. One of them changes the stem width, and sits where it makes sense (beside the stem).
5. **The font, saved.** The package declares an **action that gives a file**: the whole font as a `.glyphs` file (an OpenStep plist, the text format of Glyphs), one master, each glyph's outline as nodes (straight points, and cubic curves as two off-curve points then a curve point), each path closed.
6. **A check on the font.** The page shows a table of glyph metrics (advance, node count, and so on, one row per glyph), or a basic interpolation-compatibility check between two settings of the face, or both.

Not in this slice: a variable font, a compiled font (TTF), a UFO, importing a font, double-clicking a letter to edit it, ink traps, `a`/`g` variants. If you have time left, say what you would do; do not build them.

## Where your work goes

In your folder (the one that holds this file): `workbench.js` (the Program, as a workbench file), one **package folder** (the language: a Dialect, a Grammar, a UI with its views, Controls, Grips and action, a runtime that computes the outlines), and `REPORT.md`. The Program, with the face's numbers and every glyph, is written in `workbench.js`, so that the text a handle writes back to is the file you hand in. The kit is at `<KIT>`; run `node <KIT>/scripts/wb/wb.js` as the documentation says to play the workbench with no browser.

## What `./check.sh` does

It opens your workbench as the page does and reports every problem the kit finds. Then it does what a person would: types a word into your text Control; drags each of your handles in its view; asks your file action for its file, as the page's host would, and reads the file with a plist reader of its own; and changes the stem width number in `workbench.js` and reads what the font becomes. It checks that:

- the workbench loads with no error and runs;
- your views draw glyph outlines as paths, and two different typed words give two different pictures;
- each handle writes one number into the text, and the outlines follow;
- the file parses as a plist, holds at least six glyphs, each with a closed path, and has at least one curve;
- a different stem width gives different coordinates in at least two glyphs, and thicker stems never make a glyph lighter (so no outline is a typed-in list of numbers);
- the picture or a tile shows a metrics table of at least six rows, or an interpolation check;
- no file of yours reaches the network or Node.

It runs no element and sees no pixels: how the letters look is for you to judge by reading your own outlines. It prints, besides problems, any **kit gap** it knows of: a thing this task asks for that the kit cannot do. Those are not your fault and do not fail the check. List the ones you meet in REPORT.md.
