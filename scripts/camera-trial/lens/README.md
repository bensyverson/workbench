# The frozen Lens package

`lensbench/` is the Lens Bench package a camera leg composes with and may not edit. It is the Sonnet hand-in of the Lens Bench trial's 2026-11-29 run ([scripts/lens-trial/runs/2026-11-29-sonnet/lensbench](../../lens-trial/runs/2026-11-29-sonnet/lensbench), copied, the record untouched), with two changes: **an output port that carries the lens as data**, and **a declared web view of the cross-section in place of its Draw stage** (leaf `twJXv2`, for the view contract's dogfood).

```
diff -r scripts/lens-trial/runs/2026-11-29-sonnet/lensbench scripts/camera-trial/lens/lensbench
```

shows the whole change (plus the manifest's `modules` and hashes, rewritten by `node scripts/pkg/hash.js`):

| File | Added |
|---|---|
| `lensbench.dialect.js` | a state field `prescription`, a list of at most 24 structs `{ radius, thickness, index, abbe, semi, stop }`; and the value output `lens`, `list<{ radius: f64@mm, thickness: f64@mm, index: f64, abbe: f64, semi: f64@mm, stop: bool }, 24>`, `from: "prescription"`, with a note saying what each field means. **Removed:** the Draw output `view` (its four layers) and the `colors` it named |
| `lensbench.runtime.js` | one line in `build`: `prescription` from the surfaces it already traced |
| `trace.js` | `surfacesOf` keeps each surface's Abbe number (`v2`) beside its index, from the glass table the package already had |
| `lensbench.ui.js` | `stage: { draw: "view" }` became `views: { section: { element: "lensbench-section", module: "./lensbench-section.js", label, frame: "view" } }`. No read, no layout: the Controls, the Grips and the tile are the hand-in's |
| `lensbench-section.js` | new, about 120 lines: the view's custom element |

**What the port says.** One record per surface from the object side. `radius`: 0 is flat, positive has its center on the image side (the package's own convention). `thickness`: to the next surface, 0 on the last. `index`: the index of what follows the surface at the d line (587.6 nm), 1 for air, so a consumer needs no glass table. `abbe`: its Abbe number (vd), from the same table; **0 means no dispersion**, which is how air is sent (its index is 1 at every wavelength). A consumer finds the index at another wavelength from the two (the camera trial's task states the formula). `semi`: the clear semi-diameter; **on the stop it is the opening the f-number in use leaves**, so the aperture a person sets in the lens's view reaches the consumer in the same list. `stop`: true on the stop. The lengths are quantities in the package's 1-D frame `mm`, so a consumer's own millimeter frame needs an edge from it in the glue (`.frame`, scale 1), or the wire is S251.

**Why the state grew a field** instead of the port reading the `surfaces` list the package already kept for its table: that list holds the glass by name and the stop's declared size. An output lambda that turned it into indices would need the glass table (a JS module, which a Runtime Lambda does not see unless it is restated in the Dialect's `library`) and a way to map a list; neither was tried. The runtime already had the indices and the opening in hand, so it supplies them.

**The view.** `lensbench-section.js` defines `<lensbench-section>`: an SVG whose `viewBox` is the `view` frame's extent (1000 by 560, min at the top left: the frame rule), with `preserveAspectRatio="none"` and the element's own `aspect-ratio` set from the extent. It draws what the state already held for the Draw builders, and nothing else: each `glass` outline as a polygon, each of `lines` (the axis, the rays, the stop's blades, the image plane) as a polyline in the line's own color and width, the `label` and `status` strings as text, and a circle at each of the snapshot's `grips`. A press on a circle sends `wb-grip` with `phase: "preview"` and the pointer's place in the frame (the SVG's `getScreenCTM().inverse()`), each move another, the release a `commit`. The pointer is captured by the SVG, not the circle, because every preview's snapshot redraws the circles. The element decides nothing: the layout, the rays, the Grips' points and what a drag writes are the runtime's and the host's. Its colors for the paper, the glass and the text are constants of the element (they were the Dialect's `colors`); a line's color is still the state's. Text is drawn in frame units, so it scales with the element's box.

**What is not changed.** The package's Grammar, its two Controls, its radius Grips, its tile, its trace's rays, its examples and its refusals are the hand-in's. Its trace is trusted runtime JS and stays so.

`test/setup.test.js` holds it to this: the Lens Bench trial's own checker passes it in view mode (and no longer as a Draw leg), its `lens` output for the Double Gauss example is the published prescription, surface for surface, with each glass's Abbe number, and its view is handed the frame's extent and a Grip per curved surface. Do not edit it after a leg has run against it: a leg's record is only comparable with another's when both glued to the same package. It is excluded from `tsconfig.json`, and outside `test/`.
