# The fifth task: port Lens Bench's ray tracer to Bench

Translate this JavaScript into the draft of Bench you were given, as one file. The rules are the same as in `task.md`: keep the behavior, use only what your draft gives you, change the shape only where you must, mark every `GUESS`, `DIFFERS` and `REWRITE` line, and give every top-level declaration full types.

## The source

Read all three in full, under `examples/gallery/lens-bench/lensbench/optics/`, and port every function and constant in them:

- `geometry.js`: the glass catalog, a glass's index at three wavelengths, a surface's sag, the geometry checks, and `buildSystem`, which turns a lens prescription into the surfaces the tracer reads;
- `paraxial.js`: first-order optics (focal length, image positions, magnification);
- `trace.js`: an exact ray trace through spherical surfaces in three dimensions, and the aiming of a ray through the stop.

Lens Bench is a workbench for designing camera lenses. A lens is a list of surfaces, front to back, each with a radius (0 is flat), a semi-diameter (`size`), the glass behind it (a six-digit catalog code, or `"air"`), the thickness to the next surface, and whether it is the aperture stop. Distances are in millimeters. `sys.rs`, the stop's radius, is set by code you don't port (`buildSystem` leaves it 0); keep it as a field.

## The types you need

- **A surface as written** has `radius`, `size`, `glass`, `t` (may be missing: 0) and `stop` (may be missing: false).
- **A catalog entry** has `name`, `nd` and `vd`; the catalog maps a code to one.
- **A system** has `surf` (the surfaces as the tracer reads them: each with `z`, `r`, `c`, `semi`, `n` (three indices), `nd`, `vd`, `stop`, `glass` and `t`), `stopI` (-1 when there is no stop), `errors` and `rs`.
- **A ray** has a position and a direction. **Choose the vector types your draft gives you** where they fit.
- **A trace's result** is one of: a miss or total internal reflection (`ok: false`), blocked at a surface (`blocked: true`, with `at`), or through (with the final position and direction). Every kind carries `pts`, the `[z, y]` points so far. Declare the kinds as your draft best allows; the original's one object with optional fields is not a shape you must keep.
- **A field point (`cfg`)** is either an object at infinity at an angle (`dist` 0, `theta`) or one at a distance and height (`dist`, `height`).

## What to keep exactly

- Every number: the constants (`ZL`, `SPLIT`, the tolerances `1e-9`, `1e-6`, `1e-12`, `1.000001`, the secant step's bounds and its 12 tries), and the order of every floating-point operation, so the results agree with the original's to the last bit wherever your draft's math functions agree with JavaScript's.
- `Math.sign`, `Math.hypot` with three arguments, `Number(<text>)` on a catalog cell, and `toFixed(2)` in a message: where your draft's nearest form gives a different result for some input, mark it `DIFFERS` and say for which inputs.
- Every message string, character for character.
- Which results are `none` (the original's `null`) and which are not.

## What to hand back

Write `optics.bench` in the output folder your brief names. Give your report as your final message, with the eight sections `task.md` describes, plus "Numbers and vectors": how the draft's number types, literals, conversions, math functions and vectors felt for this code, and what you would want instead.
