# The frozen Lens package

`lensbench/` is the Lens Bench package a camera leg composes with and may not edit. It is the Sonnet hand-in of the Lens Bench trial's 2026-11-29 run ([scripts/lens-trial/runs/2026-11-29-sonnet/lensbench](../../lens-trial/runs/2026-11-29-sonnet/lensbench), copied, the record untouched), with one addition: **an output port that carries the lens as data.**

```
diff -r scripts/lens-trial/runs/2026-11-29-sonnet/lensbench scripts/camera-trial/lens/lensbench
```

shows the whole change (plus the two files' hashes in the manifest, rewritten by `node scripts/pkg/hash.js`):

| File | Added |
|---|---|
| `lensbench.dialect.js` | a state field `prescription`, a list of at most 24 structs `{ radius, thickness, index, semi, stop }`; and the value output `lens`, `list<{ radius: f64@mm, thickness: f64@mm, index: f64, semi: f64@mm, stop: bool }, 24>`, `from: "prescription"`, with a note saying what each field means |
| `lensbench.runtime.js` | one line in `build`: `prescription` from the surfaces it already traced |

**What the port says.** One record per surface from the object side. `radius`: 0 is flat, positive has its center on the image side (the package's own convention). `thickness`: to the next surface, 0 on the last. `index`: the d-line index of what follows the surface, 1 for air, so a consumer needs no glass table. `semi`: the clear semi-diameter; **on the stop it is the opening the f-number in use leaves**, so the aperture a person sets in the lens's view reaches the consumer in the same list. `stop`: true on the stop. The lengths are quantities in the package's 1-D frame `mm`, so a consumer's own millimeter frame needs an edge from it in the glue (`.frame`, scale 1), or the wire is S251.

**Why the state grew a field** instead of the port reading the `surfaces` list the package already kept for its table: that list holds the glass by name and the stop's declared size. An output lambda that turned it into indices would need the glass table (a JS module, which a Runtime Lambda does not see unless it is restated in the Dialect's `library`) and a way to map a list; neither was tried. The runtime already had the indices and the opening in hand, so it supplies them.

**What is not changed.** The package's Grammar, its UI (a Draw stage, two Controls, the radius Grips), its trace, its examples and its refusals are the hand-in's. Its trace is trusted runtime JS and stays so. Its view is still a Draw stage: a view in the view contract's terms is not added here (see [the README](../README.md), "Before the legs run").

`test/setup.test.js` holds it to this: the Lens Bench trial's own checker still passes it, and its `lens` output for the Double Gauss example is the published prescription, surface for surface. Do not edit it after a leg has run against it: a leg's record is only comparable with another's when both glued to the same package. It is excluded from `tsconfig.json`, and outside `test/`.
