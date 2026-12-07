# Page task: a lens designer's exports and one tidy-up

Write `lens.bench`: the actions of a lens design workbench (Lens Bench). A person has a lens design open, and presses a button to take something from it: a file they save for another tool, or a change to the design's own text. This is not a game. It is numbers in millimeters, a table, and a design tool's habit of handing its prescription on.

The package `lensbench` is in your folder under `packages/` (and `view`, the kit's view package, is built in). `use` them by name; don't change them; read their code. Your file is the only file you write (plus `scratch-<anything>.bench` files). It holds the `ui` block of the fixture's builder, and in it **actions only**: no view or panel is asked for.

## What the package gives you

- **The Program `Lens`**: an f-number param and a list of surfaces, front to back. Each surface has a radius (0 is flat), the thickness of the gap behind it, a semi-diameter (the clear aperture), and the index of the glass behind it. All in millimeters. The Program has a name, which its `text` shows.
- **The state `State`**: the lens's effective focal length and back focus (value outputs), the position of each surface's vertex along the axis, the row of the table a person chose (-1 when none), and the spots.
- **One input a person plays: `choose`**, which the package's `step` keeps as the state's chosen row. An action cannot read the input: it reads the state's chosen row.
- The package also exports a few ready Programs and a function that makes the state of one; you may read them for your own scratch files.

## What to write

1. **The prescription as a CSV file.** One button gives a file a person saves and opens in a spreadsheet: a header line naming the columns, then one line for each surface, front to back, with its number (counted from 1), radius, thickness, semi-diameter and glass index, in millimeters as plain numbers with the decimal point. The file's name comes from the Program's name. Close the file with the lens's effective focal length and back focus, in the way a spreadsheet user would find most natural; say in your report what you chose and why. What the button does when there is nothing worth exporting is your call: say what you chose.
2. **A tidy-up of the radii, as an edit.** One button changes the design's own text: it rounds each radius to the nearest half millimeter, all at once, so that one Undo takes the whole change back. If a surface is chosen in the table (the state's chosen row), it rounds only that surface's radius. A flat surface stays flat. A design whose radii are already whole halves needs no edit: say so in words beside the button.

The check script looks for at least two `action` entries, one that gives text and one that gives edits.

## What you hand back

`lens.bench` and your report. Read `rules.md`; the actions do not parse yet, so the check script cannot run them, and your report is the data.
