# REPORT: Lens Bench, rebuilt to its checklist

Built by a Sonnet agent against `COMPLETE.md` (22 items, from the domain) on 2026-12-02, from the trial sketch `lens-bench-sonnet`. Difficulty 4 of 5 (the optics were the long part). `wb check` is clean (0 errors, 0 warnings, about 19 s). Nothing was run in a browser: Grips, buttons and Controls through the page were not exercised. The action functions were called directly in Node (the optimizer changed 9 Sonnar radii in about 80 ms; the CSV and Zemax-style exports print correctly; the `.zmx` was written from memory and never tried in Zemax).

## What it does

- **Edit:** Grips on every radius (circle), semi-diameter (diamond) and gap (square); Controls for f-number, object distance (150 mm to infinity), sensor format plus a custom diagonal, wavelengths (d or F d C), image-plane shift and a best-focus button. Edits write back into the Program text.
- **See:** shaded cross-section with stop, sensor and ray fans; prescription and readouts tab (EFL, BFL, track, entrance pupil, f-number, field angles, magnification, light lost at the corner, axial color); spot diagrams; ray fans; MTF (geometric times diffraction, an estimate); aberrations (spherical, field curvature, distortion, axial color).
- **Start from:** singlet, achromat, Cooke triplet, Sonnar, double Gauss (each also a gallery entry). A 36-glass catalog (`glasses.csv`).
- **Optimize and export:** an `optimize` action (radii only, three priority Controls, one undoable edit); `.csv` and `.zmx` exports.
- **Bad designs** give messages, not crashes (unknown glass, crossing surfaces, diverging or afocal lens, blocked rays); the Grammar refuses no-stop, curved-stop and missing-param Programs (E100 to E107).

## COMPLETE.md

Met: 1 to 3, 5 to 13, 15 to 18, 22. Met with a caveat: 14 (MTF is an estimate), 19 (radii only), 20 (`.zmx` untried), 21 (an unknown glass is found at run time). Partly: 4 (the table shows every number and glass and steps them by buttons; typed numbers and a glass dropdown are not there, gap 1). Not modeled: partial dispersion, wavefront or PSF, tilts and decenters, aspheres, adding or removing a surface from the page. The double Gauss's f-number is f/2 and its semi-diameters are the agent's (the sketch's overlapped).

## Kit gaps, with the smallest change

1. **A bound input costs one rebuild per candidate value, per frame, in `check` and `run`** (a 37-option select added 16 s). This is why the table has no typed numbers or glass list → judge each distinct markup once, or only at load. (Same cause as FM synth's gap 5.)
2. **Package tests pass no data files** (`kit/page/tests.js`) → pass the package's `data`. (Same as the playground's G1.)
3. A Grammar check cannot read a data file → give checks `ctx.files`.
4. A Control's `value` cannot come from the Program → `value: (record) => …`.
5. No structural edits from the page (add or remove a call) → `{ insert }` and `{ remove }` for a `decl` slot.
6. No way to hide a class of Grips, and W004 wants a handle for every enabled one → a Grip `show`.
7. No picture of a render view without a browser → `wb preview` for render views.
8. `extent(record)` cannot see run state → let it read a state field.
9. A workbench file cannot import a package example (the Sonnar is written twice).
10. A flat surface is `radius: 0`, which a Grip cannot cross → a `curvature` field, or allow `Infinity`.

## Where the brief was wrong

`wb play` does not exist (`wb run`, and `wb check` also plays). A preset gallery entry's `path` is the package folder. The real budget is the check's 60 s wall guard, which bound inputs and keyed `to` Controls drive; an agent cannot see it coming (a keyed `pick` Control per glass was tried and dropped: about 0.25 s per second of play each).
