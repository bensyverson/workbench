# Virtual Camera: report

## 1. Difficulty
**2.** The wire, glue and trace went through on the second check run; the work was finding in the docs which clock a camera fed only by a value wire needs.

## 2. What I built
Package `filmcam`. A Program is `filmcam("name")` with:
- `.film({ width, height, cols, rows, behind })`: millimetres and cells, once.
- `.light("name", { x, y, distance, wavelength, power? })`: a point light.
- `.disc("name", { x, y, distance, radius, wavelength, power? })`: an evenly lit disc facing the lens. `power` is the whole disc's.

It takes 1 to 12 sources (refusal E001). It has one value input, `lens` (default empty), and one value output, `film`.

Its view, `photo`, is a canvas showing the film's cells in color, as they land on the film (upside down), with a status line.

`workbench.js` puts the Lens package's cross-section on the left. The photograph is at the top right, with tabs for controls, editor and diagnostics below it. A person drags a radius handle in the cross-section, or moves the f-number slider under controls, and the photograph is re-traced. Scene objects can be moved only by editing the text; there are no handles for them.

**I have not seen the page.** `check.sh` confirms that both views are placed and the film is lit. The drawing, the drag and the controls tab are not verified.

## 3. The glue
- `import { compose, page, split, tabs } from "kit/compose"` and the two packages by name.
- `const lens = lensbench("lens")…`: the Double Gauss written out surface by surface, at f/2.8.
- `const cam = filmcam("cam").film(…).light(…)…`: a 96 by 64 film 66.3 mm behind the lens, three point lights and a disc.
- `.part(lens).part(cam)`: the two Programs.
- `.part(page)`: added so the lens's own `fnumber` and `field` controls are on the page. I did not test whether they appear without it.
- `.frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })`: both packages call the frame `mm`, but frames never unify by name.
- `.wire(lens.out.lens, cam.in.lens)`: the lens as data. Radius, thickness and semi convert by that edge; index, abbe and stop pass as they are.
- `.show(split(…, lens.view.section, split(…, cam.view.photo, tabs(…))))`.

To make it arrive, my package needed:
- a `frames.mm`;
- `ports.in.lens` with the same record seam and `default: []`;
- `inputs: { object, name }` with an empty object and a global, although no lambda reads it;
- a **frame** clock. From run/README.md: demand parts make no instants, so a demand camera beside the demand lens would not step until a person did something. I chose this from the docs and did not try demand.

The step compares the incoming lens, as a JSON string kept in state, and returns the same state when it has not changed.

## 4. The view
**1 out of 5.**
- **The element only draws.** It sizes a canvas at 8 pixels per cell, flips rows so row 0 is at the bottom, keeps the film's aspect ratio, fills each cell with `state.pixels[i]`, and prints the status with a fixed suffix.
- **Color is decided in the runtime.** `colour.js` turns a wavelength into linear RGB (a piecewise approximation of the spectrum). The runtime adds each ray's energy times that RGB per cell, scales by the brightest channel on the film, applies gamma 1/2.2 and stores a hex string per cell.
- Because exposure is automatic, brightness is relative within one picture: stopping down does not darken the photograph.
- Nothing in the element belongs in the run's state.

## 5. Where the trace lives
- `filmcam/optics.js`: the index formula, the 3-D trace and a coarse probe (64 by 64) that finds which part of the first surface lets light through.
- `filmcam/filmcam.runtime.js`: the sampling and the film.

Rays per source, not counting the probe:
- point light: 200 × 200 = 40,000;
- disc: 256 points × 28 × 28 = 200,704.

Each ray is weighted by its solid angle.

One exposure in Node: point 11 ms, disc 44 ms, the workbench scene (320,704 rays) 80 ms. I timed these with a temporary script that ran the same functions outside the kit, then removed it. The browser was not timed, and a development run steps twice, so a drag will likely update at only a few frames a second.

## 6. Where the docs misled me
- `docs/kit/API.md` (`state`) says "a state list may leave out its max". A value output that reads such a list is refused (D027) because the seam has a max. The doc does not mention this where it gives the permission. The error's fix was clear.
- `docs/kit/API.md` ("Controls") says a Control is named by the Event input it plays and "that name is the only binding". `lensbench` has controls with `to` and no input; only `docs/kit/define/README.md` explains these part-local Controls.

## 7. What I guessed
- A list is a valid `default` for a value input (it was accepted).
- `.part(page)` with no page wire is enough for part-local controls on a composed page (unverified).
- The record of `name()` plus `data()` slots is an object keyed by name (it worked).
- A disc's points shine equally in all directions (not Lambertian), following task.md's "as a light does".
- A ray is stopped when its distance from the axis is greater than `semi`, with no tolerance.
- 380 to 780 nm is the allowed wavelength range.

## 8. APIs I fought
- **State list maxima** (D027, above): `film` and `pixels` got a max of 6144. This was the only rewrite.
- **Clocks:** no rewrite, but neither choice fits "run when my input changes, including at the start". A frame clock wakes every frame to compare the lens.
- **`init` has no inputs,** so the first state is always a blank film.

## 9. Gaps
- **A clock for a purely reactive part.** Needed: one step at the start, then one whenever a wired value changes, even in a run of demand parts only. Smallest change: give every demand part one instant at T = 0, or hand `init` the value inputs.
- **Paused pages (inferred from the docs, not tested):** a frame part does not step while paused, so a drag on a paused page would move the lens but not the photograph. The change above would let the camera be a demand part, which steps on a rebuild.
- **A view-less composition warns.** The five check glues, which need no view, each print H002 (warning, "shows no part"). `check.sh` still passes. Smallest change: no H002 when a composition declares no view at all.

## 10. What I needed from the Lens package
Nothing.

## 11. Docs I could not reach
None needed.

## 12. Checker runs
2.
1. K011/D027: `film` state list had no max.
2. No violations; five H002 warnings (check glues show no part).

Measured on run 2, film against the checker's trace:

| Check | Center (mm), film / trace | Blur (mm), film / trace |
|---|---|---|
| sharp | (-3.11, -1.87) / (-3.11, -1.88) | 0.36 / 0.36 |
| sharp, radius edited to 60 | (-3.50, -2.33) / (-3.52, -2.33) | 3.69 / 3.68 |
| soft | (8.06, -5.36) / (8.04, -5.37) | 1.59 / 1.59 |
| disc | (4.96, -2.48) / (4.94, -2.48) | 4.40 / 4.43 |
| blue | (-1.55, -1.05) / (-1.55, -1.05) | 2.63 / 2.62 |
| red | (-1.55, -1.07) / (-1.54, -1.07) | 1.35 / 1.34 |
