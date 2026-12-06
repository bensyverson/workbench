# Workbench task: a typeface and two proof sheets

Write a workbench file, `typeset.bench`, that puts two packages together: a typeface, and a page setter that breaks a text into lines and pages using the typeface's letter widths. Both packages are in your folder under `packages/` (`grotesk` and `setter`); `use` them by name and don't change them. You may read them. Your file is the only file you write (plus `scratch-<anything>.bench` files).

This is not a game and not a picture: it is a table of numbers going from one package to two others, and one slider read by two parts.

## What the workbench is

A person shapes a face (wider letters, thicker stems, looser tracking) and two proof sheets set the same text with it, one narrow and one wide, side by side. Each sheet breaks its lines again whenever the face changes. One slider sets the type size of both sheets together.

The two packages know nothing of each other. The workbench file is the only place they meet.

## The two packages

**`grotesk`** builds a face: four params (`width`, `stem`, `bearing`, `tracking`) and a family name. Its language has:

- one **value output**, `metrics`: the face's table, a record of `advance` (a list of at most 95 numbers, one per character from code 32), `line`, `ascent`, `fallback` and `family`;
- one **event input**, `text`: the text typed into the page.

**`setter`** builds a sheet: three params (`measure`, `height`, `size`) and a text. Its language has:

- one **value input**, `metrics`: a record of the same shape, which has a default (a stand-in font), so nothing has to be wired to it;
- one **event input**, `write`: new text to set;
- two **value outputs**, `pages` and `lines`.

## The frames the numbers are in

The packages' ports are tagged with these frames. A package declares its frames (a package's own, or a unit it imports from the kit's `units`); you reach one through its part, `<part>.frame.<frame>`:

| Package | Frame | What it is |
|---|---|---|
| `grotesk` | `em` | 1-D, font design units, thousandths of the type size. Every width and height of `metrics` is in it |
| `setter` | `fu` | 1-D, the same units under another name. Every width and height of its `metrics` input is in it |

A workbench file reaches a frame through its part. One `em` is one `fu`.

## What the workbench does

- **Parts:** the face, named `design`: width 1 (a slider from 0.6 to 1.7), stem 84 (24 to 200), bearing 50 (10 to 160), tracking 0 (-60 to 120). Two sheets from the same package, named `narrow` and `wide`: measure 140 and 360 (each its own slider, 80 to 420), height 320 (80 to 500), the same text of a few sentences of your choice, and one **shared** type-size slider, 12 (6 to 36), that both read.
- **The face's metrics reach both sheets.**
- **The frames are related:** the face's frame sits on each sheet's.
- **The text** the face sets has nothing to feed it; neither do the sheets' `write`. Say in the report what you expect the kit to do about that.
- **The clock:** nothing animates; the run steps only when a slider moves.
- **The page:** a column. On top, one share: the page's controls. Below, six shares: a row of the two sheets, one share each.

## What you hand back

`typeset.bench`, a workbench named `typeset`, and your report.

**The kit checks your workbench file like any Bench file**: `check.sh` runs the checker on it and fails on any finding, with its tip (a misspelled port, field or frame comes back with the nearest name). It does not judge the composition yet (whether two wires fit, a loop has a delay, an edge connects two frames, an overflow policy fits), so your report is still the data. Read `rules.md`.
