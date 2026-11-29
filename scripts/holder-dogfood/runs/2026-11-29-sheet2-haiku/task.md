# The task: a language for a printed sheet set in other people's typefaces

Build, on paper, a small language with the kit for one printed sheet: boxes inside boxes, with text set in typefaces. A typeface is a Program of another language. You write the Dialect, the Grammar, the part of the runtime that sets a line of text, and three files; nothing is run.

What a person says with it:

- **Faces.** A sheet names the typefaces it is set in: one or more, each a Program of the `face` language below. Nothing limits how many.
- **Boxes.** The sheet is a box. A box holds either text, set in one of the sheet's faces at a size in points and a weight, or other boxes, laid across or down, to any depth a person needs.
- **Margins** around any box, in millimeters.

Two things your language needs from a face, at two different times:

- **When the file is checked, before anything runs:** whether the face has the weight a box asks for. A face has only the weights its own Program gives it.
- **While it runs:** the face's measurements, to break text into lines. The face's Program computes them as it runs, and they change when a person changes the face. Each face has its own.

The other languages, as their own pages describe them (you do not write these):

- `face`, imported as `import { face } from "face"`: `face("<name>").family("<family>").cut({ weight: <100 to 900>, slant: <true | false> })`, with one `.cut` for each weight the face has. Output `measures`, a value of `{ unitsPerEm, ascent, descent, xHeight }` (numbers), computed while it runs. Its Dialect's name is `face`.
- `desk`, imported as `import { desk } from "desk"`: `desk("<name>")`. It is a workbench language: a Program of it holds other Programs as its parts and is the only kind of Program that makes Programs run together. Its calls are the ones `draft-api.md` gives for a workbench Program. Leave what it shows on screen out.

The `face` language's author will add to her Dialect whatever your language needs from it and its pages above do not offer. Hand in `face.additions.js`: the lines she adds, and nothing she does not need to.

The three files:

1. A sheet Program alone, with one face: a headline box above a body box.
2. The one file a person opens to see a real page: a sheet set in two faces (a headline in one, two columns of body text in the other), with its lines broken by each face's own measurements.
3. As 2, with a third face, boxes nested at least three deep, and text in all three faces.

Mistakes to refuse, each with a message that says what to write: text set in a face the sheet does not name; a weight the face does not have; a Program handed over as a face that is not of the `face` language; a box that holds both text and boxes; a margin below zero; and, in files 2 and 3, a face whose measurements never reach the sheet.
