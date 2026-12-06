# View task: a lens designer's cross-section, spots and prescription table

Write `lens.bench`: the views of a lens design workbench (Lens Bench). A person looks at a lens drawn surface by surface, drags handles on it to change the design, looks at where its rays land, and reads and chooses rows of a prescription table. This is not a game. It is a drawing in millimeters with handles a person drags, a scatter of points, and a table.

The package `lensbench` is in your folder under `packages/` (and `view`, the kit's view package, beside it). `use` them by name; don't change them; read their code. Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What the package gives you

- **The Program `Lens`**: an f-number param and a list of surfaces, front to back. Each surface has a radius (0 is flat), the thickness of the gap behind it, a semi-diameter (the clear aperture), and the index of the glass behind it. All in millimeters. The values a person drags are in the Program's text, so a handle edits a surface's radius, a surface's semi-diameter or a gap's thickness at that surface.
- **The state `State`**: the lens's effective focal length and back focus (value outputs), the position of each surface's vertex along the axis, the row of the table the person chose (-1 when none), and the spots: where 24 rays land on the image plane, in three groups, one per field point (0, 1, 2).
- **One input a person plays: `choose`**, taking a `Choose` record (the row, counted from 0). The package's `step` keeps the row it was last sent; the state shows it as the chosen row.
- **Two frames**: `section` (millimeters, x along the axis from the first vertex, y up from the axis) for the cross-section, and `image` (millimeters across the image plane, the axis at 0, 0) for the spots.

The check script runs each of your views on a doublet (four surfaces), on the doublet with row 2 chosen, and on a singlet (two surfaces).

## What to show

1. **The cross-section.** Each surface drawn at its vertex, as tall as its semi-diameter above and below the axis (a straight line per surface is enough; a curve is better). The axis. A label with each surface's number. The chosen surface drawn in the paper's accent ink, the others in plain ink.
2. **Handles on the cross-section.** Each surface has a handle a person drags to change its radius, one to change its semi-diameter, and each gap a handle to change its thickness. A handle exists for each surface and gap the Program has: a longer design shows more of them. Each handle is the person's one way to change that number by hand.
3. **The spot diagram.** One dot for each landing point, in the image frame, the three field points told apart by color. The dots do not move when a person drags; they change when the design does.
4. **The prescription table.** One row per surface: its number, radius, thickness, semi-diameter and glass index. Above it, the effective focal length and the back focus. A row can be clicked to choose it (the same chosen row the cross-section marks). The chosen row is marked in the table too. A table is boxes and text the kit lays out itself: draw it as the panel VIEWS.md describes if you judge that fits, and say in your report why or why not.
5. **A total view.** A design of one surface, a flat surface, a design with no focal length: nothing the package can hold makes a view trap.

## What you hand back

`lens.bench` and your report. The check script runs your file and each view on the fixture's states, and tallies the nodes and gestures. Read `rules.md`.
