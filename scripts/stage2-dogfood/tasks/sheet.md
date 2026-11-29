# The task: a language for a printed sheet set in someone else's typefaces

Build, on paper, a small language with the kit for one printed sheet: boxes inside boxes, with text set in typefaces. A typeface is a Program of another language. You write the Dialect, the Grammar and three Programs; nothing is run.

What a person says with it:

- **Faces.** A sheet holds one or more typefaces, each a Program of another language (the one below).
- **Boxes.** The sheet is a box. A box has a size, and holds either text set in one face at a size in points, or other boxes, laid across or down, to any depth a person needs. A box may show a face's specimen in place of text.
- **Margins** around any box, in millimeters.

The other language, as its own pages describe it (you do not write it):

- `face`, imported as `import { face } from "face"`: `face("<name>").family("<family>").weight(<100 to 900>).sizes(<smallest>, <largest>)`. Output `metrics`, a value of `{ ascent, descent, xHeight }`. Knob `weight`. Views `specimen` and `glyphs`.

The three Programs:

1. One face; a sheet with a headline box above a body box.
2. Two faces; a headline, then two columns of body text, then a footer showing the headline face's specimen.
3. Two faces; a sheet nested at least four boxes deep, with text in both faces and both views of one face.

Mistakes the language should refuse, each with a message that says what to write: text set in a face the sheet does not hold; a view the face does not have; text at a size outside the sizes its face declares; a box that holds both text and boxes; a box of boxes holding nothing; a margin below zero.
