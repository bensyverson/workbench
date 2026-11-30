# The task: a language for a printed sheet set in other people's typefaces

Build a small language with the kit, as a package, for one printed sheet: boxes inside boxes, with text set in typefaces. A typeface is a Program of another language. You write the package (its Dialect, Grammar and the runtime that breaks text into lines) and three files that run.

What a person says with it:

- **Faces.** A sheet names the typefaces it is set in: one or more, each a Program of the `face` language. Nothing limits how many.
- **Boxes.** The sheet is a box. A box holds either text, set in one of the sheet's faces at a size in points and a weight, or other boxes, laid across or down, to any depth a person needs.
- **Margins** around any box, in millimeters.

Two things your language needs from a face, at two different times:

- **When the file is checked, before anything runs:** whether the face has the weight a box asks for. A face has only the weights its own Program gives it.
- **While it runs:** the face's measurements, to break text into lines. The face's Program computes them as it runs, and they change when a person changes the face. Each face has its own. Keep the line-breaking rule simple (for example, an average width worked out from the measurements) and the lines in your run's state.

You are given the `face` language as a package, `face/`; its `README.md` says what it is. Its author lets you add to her package whatever your language needs from it that it does not offer. Add only what you need, and nothing she would not have to write; the check lists the lines you changed. Run `./hash.sh face` after.

The three files, each one a person opens to see a real page:

1. `play1.js`: a sheet with one face: a headline box above a body box.
2. `play2.js`: a sheet set in two faces (a headline in one, two columns of body text in the other), with its lines broken by each face's own measurements.
3. `play3.js`: as 2, with a third face, boxes nested at least three deep, and text in all three faces.

Leave what a screen shows out.

Mistakes to refuse or report, each with a message that says what to write: text set in a face the sheet does not name; a weight the face does not have; a Program handed over as a face that is not of the `face` language; a box that holds both text and boxes; a margin below zero; and, in a file a person opens, a face whose measurements never reach the sheet.
