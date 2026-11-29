# REPORT: Virtual Camera

## 1. Difficulty

3 of 5. The trace itself is ordinary geometry; the time went to two kit traps. A demand part never steps on a wire alone, so the camera first stayed dark through a plain play (checker T208), and the film frame's extent rule refuses a y-up frame (D030).

## 2. What I built

**The language** (package `camera/`, Dialect and builder `camera`). A Program declares the scene and the film, and nothing about the lens:

- `.light({ x, y, distance, wavelength })`: a point that shines equally in every direction, at (x, y) mm and `distance` mm in front of the lens's first surface, at a wavelength in nm.
- `.disc({ x, y, distance, radius, wavelength })`: an evenly lit flat disc facing the lens. Its points share one unit of light.
- `.film({ width, height, cols, rows, behind })`: the film in mm, cut into `cols` by `rows` cells (at most 64 by 64), `behind` mm behind the lens's last surface.
- Input `lens` (a value input): the Lens package's `lens` output, a list of up to 24 surfaces, each with `radius`, `thickness`, `index`, `abbe`, `semi` (mm) and `stop`.
- Output `film`: a list of `cols × rows` numbers, row by row from the bottom. It is the light each cell caught, summed over all sources, as a number on an arbitrary linear scale.

**The view** (`photo`, element `camera-photo`): the film as a grid of coloured cells. Each cell's colour comes from the run's state, so a cell lit by the blue light looks blue and one lit by the red light looks red.

**The page** (`workbench.js`): `split("row", [0.42, 0.58], lens.view.section, film.view.photo)`. On the left is the Lens package's cross-section, with its grips on each curved surface. On the right is the photograph. A person drags a rim in the cross-section, the lens's `lens` output changes, the camera's wire delivers the new surfaces, and the photograph updates on the next display frame. The checker's edit check does this exact change (radius of surface 0, 83.6 to 60): the blur goes from 0.36 mm to 3.79 mm, where its own trace gives 3.68 mm. I have not looked at the page. The checker cannot see it, so the two views' layout and how the lens's own f-number and field controls appear on the page are unverified by eye.

Caveat: the camera's distance behind the lens is fixed at 66.3 mm, the value the checks use. When a person changes the lens, the focus moves and the photograph goes soft. It does not refocus.

## 3. The glue

`workbench.js`, line by line:

- `import { compose, split } from "kit/compose"`, then `lensbench` and `camera` by package name.
- `lensbench("double-gauss")`: the Lens package's double Gauss example, at f/1.4, written out surface by surface in the glue (the glue may not import the example file). The camera package holds none of these numbers.
- `camera("film")`: two point lights and one disc, and a 36 by 24 mm film, 48 by 32 cells, 66.3 mm behind.
- `compose("virtual-camera").part(lens).part(film)`: both parts in the composition.
- `.frame(lens.frame.mm, film.frame.mm, { scale: 1, offset: 0 })`: the Lens package's `mm` frame and mine are different frames (two packages' frames never unify by name), so the glue relates them with the identity.
- `.wire(lens.out.lens, film.in.lens)`: the lens reaches the camera on the wire.
- `.show(split(...))`: both views placed side by side.

Each check glue under `checks/` has the same shape: the lens written from `checks.json`, one source, the film from `checks.json`, the frame edge, and the wire.

What it took to make the film light up, in order:

1. The Dialect needed an `inputs` object for its value input, otherwise D029. I added `objects: { In: … }`, `globals: { inp: "In" }` and `inputs: { object: "In", name: "inp" }`.
2. My first frame extent was y-up (min at the top left, max at the bottom right). The kit refused it (D030: the extent's max must be above its min on every axis). I made the extent an ordinary box and put the orientation in the view (§4).
3. The camera started as a demand part, and the film stayed dark through a one-second play (T208). A demand part steps when a value input changes, but in a run with no outside input nothing makes the instant, and `init` gets no inputs, so the camera could not compute from the wire at start. I put it on `{ frame: true }`. The state keeps the lens as a JSON string, and a step whose lens is unchanged returns the same state, so an idle frame costs a string comparison.
4. The Lens package needed nothing, and I changed none of its files.

## 4. The view

Difficulty 2 of 5.

- **The element computes nothing.** For each cell it draws one rectangle, with colour from `state.red`, `state.green` and `state.blue`, and sizes itself from the frame's extent (aspect ratio only). It sets no colour and makes no decision.
- **Its orientation choice.** The kit's frame rule puts the extent's minimum at the top left, so row 0 of the film is drawn at the top. The image is turned over on the film (a light above the axis lands below it), so this puts the scene's top at the top. The element then mirrors x (`cols − 1 − c`), so a light on the scene's right is drawn on the right. Turning over and mirroring together make the photograph read the way the scene does. This is a presentation choice made inside the element. It is the one thing I'd say belongs in the Dialect or the frame, not the element, and the kit has no way to say it (Gap b in §9).
- **Where a wavelength becomes a colour:** `optics.js`, `wavelengthRGB`, a piecewise-linear visible-spectrum approximation with the brightness falling off at 420 nm and 700 nm and below. The normalisation is in `optics.js`, `expose()`: each channel is divided by the brightest channel in the film, so the brightest cell is at full colour. No gamma.
- **What belongs in state, and why:** the per-cell colours and light (`red`, `green`, `blue`, `light`), which are the film's output and the view's input; `cols` and `rows`, so the view can size the grid; and `lens`, the JSON key that lets a frame step skip an unchanged lens. I put nothing else in the element.

## 5. Where the trace lives

`camera/optics.js`, which `camera/camera.runtime.js` calls from its `step`. The functions are `expose()`, `throughLens()` (per ray: each surface's intersection, the opening test, Snell's law in vector form, then the landing on the film), `surfacesAt()` (the index at the source's wavelength), `sourcePoints()` and `pupilPoints()`.

- **Rays.** Each source point aims 512 rays (16 equal-area rings of 32) at the first surface's clear opening. A light is one point, so 512 rays. A disc is 257 points (a centre and 256 on eight rings), so 131,584 rays.
- **Time.** I timed the disc alone in node: about 41 to 57 ms per exposure for the double Gauss at f/2.8. The workbench's two lights add about 1%. A denser sampling (32 by 64 pupil, 16 disc rings) took 650 ms and moved the blur by 0.02 mm, so I kept the coarser one.
- **When it runs.** Only when the lens changes. The frame clock compares the lens's JSON each frame and returns the same state when nothing changed.

## 6. Where the docs misled me

- **`docs/kit/run/README.md`, "A demand part", and the list of when a demand part steps.** I read the wake rule ("when a value input's converted value differs from what it last read") as enough for a camera fed only by a wire. The same section says a run of demand parts has no instant until a person's first input, and the checker's plain play sends none, so the film stayed dark. The docs are correct; I read them wrong on the first pass.
- **`docs/kit/API.md` and `docs/kit/define/README.md`, `frames` and `extent(record)`.** These say `extent` gives "the box `{ min, max }` the frame spans". They do not say `max` must be above `min` on every axis. D030 was the first place I learned it.
- **`docs/kit/page/host/README.md`, "The frame rule", and `docs/project/2026-11-29-view-contract-draft.md`.** These say "extent.min at the top left", and nothing about which way y points in a view. A y-up picture cannot be framed under that rule, and the docs do not say what to do about it.
- **`docs/kit/API.md`, "Seams: ports, frames and inputs".** The snippet lists `inputs: { object, name }` as a key beside `ports`, without saying a value input requires it. D029 said so.

## 7. What I guessed

- **Disc power.** The docs say "every point of it shines as a light does", not how much a disc gives in total. I gave a disc one unit of light in total, shared among its sample points, whatever its radius.
- **Light units.** Each ray weighs `distance / D³` (cosine over distance squared, D the ray's length from source to pupil), times `1e6` so the film's numbers are near one. Only ratios matter to the checker and the view.
- **Pupil.** I aimed rays across the first surface's clear opening, not the entrance pupil. Convergence checked (§5).
- **Orientation.** See §4.
- **A frame clock, not a tick.** No tick part exists in this composition. Frame stepping with the cached lens was the simplest that renders on play.
- **Five check glues, not three.** `task.md` asks for one glue per check across five checks (three lens checks and the chromatic pair). `rules.md`, R2, says "the three glues `checks.json` names". I wrote all five.
- **Workbench camera distance.** I used 66.3 mm, the value the checks use for the f/2.8 lens, for the f/1.4 workbench lens too. I did not read the lens's `bfl` output to confirm the focus at f/1.4.
- **The disc, unexplained.** The checker traces the disc's blur at 4.43 mm, and my film gives 5.05 mm, 14% apart. Its limit is 20%, so it passes. Point sources agree to about 0.02 mm (sharp 0.36 against 0.36; blue 2.62 against 2.62; red 1.35 against 1.34; soft 1.51 against 1.59). The disc gap survives denser sampling (5.05 to 5.07 mm), so it is not my sampling. I could not tell whether the difference is in my model or the checker's, from the checker's output alone.

## 8. APIs I fought

- **`inputs` object (D029).** A value input needs the Dialect's `inputs` object, even though my runtime reads it from `ctx.inputs` and no lambda uses it (§3, step 1).
- **Frame extent (D030).** Max must be above min on every axis. That rules out a y-up frame with min at the top left (§3, step 2).
- **Demand clock (T208, T215, T217).** A demand part with no outside input never steps, and `init` gets no inputs. The camera had to be on `{ frame: true }` with a cached lens key (§3, step 3).
- **Check glues with no view (H002).** A glue with no `.show` gets an H002 warning on every run. The task says check glues need no view. The warning is a warning, so `check.sh` still exits 0.

## 9. Gaps

Each gap is what I needed and the smallest change that would let me say it.

a. **A demand part fed by a wire, in a run with no outside input, never steps.** I needed the first delivery of a value input to make an instant, as a rebuild does. Smallest change: count a wire's first delivery as an instant in a demand-only run.

b. **A frame cannot say which way an axis points.** The extent must have max above min, and the frame rule puts min at the top left. I needed a y-up film and a mirrored x in the view. Smallest change: allow a frame to flip an axis (for example `flip: [true, false]`) and let the frame rule apply it, so the view needs no mirror.

c. **`init` gets no inputs.** A state that depends on a wire cannot be built before the first step. I needed the first state of the camera to be the photograph of the lens on the wire. Smallest change: pass `inputs` to `init`, or document that a value input's first delivery reaches `init`.

d. **A camera's distance cannot follow the lens's focus.** The lens's `bfl` output is tagged `f64@mm`, and a param is a plain `f64`. A param wire compares seams exactly, so by the seam rule I expect a tagged-to-untagged refusal (S252). I did not test it. Smallest change: a param declared with a frame, or a wire that drops the tag.

e. **A glue with no `.show` gets H002.** Check glues show nothing, by design. Smallest change: no H002 for a composition with no views, or an explicit `.show(none)`.

## 10. What I needed from the Lens package

Nothing. Its `lens` output carries every field the camera needs (`radius`, `thickness`, `index`, `abbe`, `semi`, `stop`, all in mm or as plain numbers), and its `view` and `mm` frame are what the glue used. I changed no file under `lensbench/` and did not run `hash.sh` on it.

## 11. Docs I could not reach

- Links that leave `docs/`, which R1 says not to follow: the `examples/views` and `examples/lens` folders that `docs/kit/page/host/README.md` names, and the `scripts/` folders that `docs/kit/compose/README.md` links to (for example `scripts/m4-trial`). Not opened. The `check.sh` and `hash.sh` scripts also point at kit scripts outside this folder; I did not open those either.
- Inside `docs/` but not read: most of `docs/kit/page/README.md` (headings only), most of `docs/kit/draw/README.md` (not needed), most of `docs/kit/run/README.md` (the step handoff and the demand-part section only), and `docs/project/2026-11-27-controls-draft.md` and `2026-11-25-package-format-draft.md`.
- Top-level files not named in the task: `stderr.txt`, `transcript.jsonl` and `wall.txt`. I did not open them. `transcript.jsonl` grows during a session, so I left it alone. `log.jsonl` is the checker's log, which it writes.
- One thing I did wrong: one check run wrote its output to `/tmp/none`, outside this folder. I deleted that file.

## 12. Checker runs

Six runs, all logged in `log.jsonl`. Codes, in order:

1. Exit 1: K011, the Dialect's value input has no `inputs` object (D029).
2. Exit 1: K012 and six D030 (the frame's extent must have max above min).
3. Exit 1: T208 on five checks (the film was dark: demand clock), T217 (the red and blue films were identical), and T215 on the workbench.
4. Exit 0: the frame clock fix; H002 warnings on the five check glues (they show nothing).
5. Exit 0: the same warnings. I ran this one with its output sent to `/tmp/none` (outside the folder, since removed), so I did not capture its exit code on screen; the log records `ok: true`.
6. Exit 0: final state. "no violations"; H002 warnings on the five check glues; the notes give each film's centre and blur, all within tolerance (§7).
