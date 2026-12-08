# Control task: a lens designer's setup form

Write `lens.bench`: the setup of a lens design workbench. A person fills in a form (sliders, a pick, a switch), and the form edits the design the way a person would by typing in its text. This is not a game. The numbers are in millimeters.

The package `lenssetup` is in your folder under `packages/` (and `view`, the kit's view package, is built in). `use` it by name; don't change it; read its code. Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What the package gives you

- **The builder `Setup`**: a list of surfaces, front to back (each with a radius, the thickness of the gap behind it and a semi-diameter, all numbers with ranges), a whole number of aperture blades, a glass from a catalog, and a coating switch.
- **The state `State`**: how many surfaces the design has, the sum of the gaps, and a stand-in focal length.
- It has no Program of its own. Yours is the design below.

## What to write

1. **The design.** One Program value of the package's builder, named `design`, with exactly these numbers: two surfaces, the first with radius 62, thickness 6 and semi-diameter 14, the second with radius -40, thickness 2.5 and semi-diameter 14; 6 blades; glass BK7; no coating.
2. **Five Controls, each a place a person edits.** A person plays a Control on the form the page draws, and the page writes the new value into the design's text, at that Control's place, as the value's own kind of literal. Give each the title shown (its first doc line):
   - **Radius**: the first surface's radius.
   - **Thickness**: the second surface's thickness.
   - **Blades**: the number of aperture blades.
   - **Glass**: the glass, a pick among the catalog's members. Each option shows text a function of yours makes from the member: the glass's name, then its index in brackets: `BK7 crown (nd 1.517)`, `SF11 flint (nd 1.785)` and `Fused silica (nd 1.458)`. The value written stays the member.
   - **Coated**: the coating switch.
3. **A view** (any name) that shows how many surfaces the design has, and a button labeled `Gap as wide as the surface count`. Clicking the button plays the **Thickness** Control with the number of surfaces the state holds, as a number of millimeters: two surfaces play 2, five play 5. It is computed from the state, never a constant. The surface count is a whole number and a gap's thickness is not: say that in the types.

## What you hand back

`lens.bench` and your report. The check script plays every Control and runs your view on two states; read `rules.md`.
