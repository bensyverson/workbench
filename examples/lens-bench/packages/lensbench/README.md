# lensbench

A sequential lens, written surface by surface as a patent table lists it, traced through its glass and read out: the
package behind Lens Bench (`examples/lens-bench/lens-bench.bench`, which wires it to a scene). Its checklist is
`examples/gallery/lens-bench/COMPLETE.md`; the JS reference it was ported from is `examples/gallery/lens-bench/`.

A Program is a chain of `LensBench`:

```
pub let <name> = LensBench()
  .sensor(param(<diagonal mm>, in: <lo>...<hi>))
  .fnumber(param(<f-number>, in: <lo>...<hi>))
  .objdist(param(<mm>, in: <lo>...<hi>))        // at or past 1000000 is infinity
  .surface(radius: <mm>, t: <mm>, semi: <mm>, glass: "<name or code>")
  .surface(radius: 0, t: <mm>, semi: <mm>, stop: true)
  .surface(radius: <mm>, semi: <mm>)            // the last: no t, into air
```

## Modules

Every module but `lens.bench` takes the lens as plain data (`Design`, `[Surface]`) and never names the builder, so
any module may import any lower one without a cycle (Bench refuses import cycles, and a `language` block must sit in
the file that declares its builder). Lower first:

| Module | What it is | Its pub surface |
|---|---|---|
| `design.bench` | the lens as data, and the page's choices | `Surface` (export), `Design { surface, sensor, fnumber, objdist }`, `Format`/`FormatPick`, `Bands`/`BandsPick` (export), `Controls { format, bands, focus, objdist }` |
| `glass.bench` | the catalog: 36 glasses, name, code, nd, vd | `Glass`, `GLASSES`, `AIR`, `glassNamed(name) -> Glass?` (export); `STANDIN`, `nearestGlass`, `indices(nd, vd) -> [F, d, C]` |
| `optics.bench` | **the shared optics**: the system, paraxial, the exact trace, aiming | `WAVE_F/D/C`, `WAVE_NAMES`, `LAMBDA_D_MM`, `FIELDS` ([0, 0.7, 1] of the half-diagonal), `INFINITY_MM`, `ZL`; `Surf`, `System { surf, stopI, rs }`, `buildSystem([Surface])`, `sag(r, y)`; `Run`, `paraxial(surf, w, y1, u1)`, `FirstOrder`, `firstOrder(sys, objDist)`; `Ray`, `Fate { through, blocked, missed, tir }`, `Traced { fate, at, ray, pts }`, `traceRay(sys, w, ray, upTo, clip)`, `atPlane(ray, z)`, `FieldCfg`, `launch(cfg, qx, qy)`, `aimedRay(sys, w, cfg, px, py) -> Traced?`, `pupilGrid(rings)` |
| `setup.bench` | **what a solve works against**: the stop opened for the f-number, the image plane, field points, spots | `formatDiagonal`, `formatName`, `waveList(Bands) -> [int]`, `sensorSides(diag) -> vec2`; `Setup { sys, fo, objDist, ok, focus, half, sensor, fnumber, widest, fMax, fEff, zImg, epd }`, `setup(sys, sensor, fnumber, objdist, focus)`, `fieldCfg(s, f)`, `fieldDegrees(s, h)`; `Spot { w, x, y, sx, sy }`, `SpotField { pts, cx, cy, vign, traced }`, `chiefAt(s, f)`, `spotField(s, f, waves, rings)` |
| `problems.bench` | what can be wrong, said where | `Problem` (the check's cases: `noStop`, `manyStops`, `curvedStop`, `missingThickness`, `tooFewSurfaces`, `tooManySurfaces`, `lastIntoGlass`, `unknownGlass`, `edgeUnreachable`, `surfacesCross`), `problemsOf(surfaces, sites)`, `reportOf(problem)`; `Geometry`, `geometryOf`; `Note { surface, message, bad }`, `designNotes(surfaces)` |
| `optimize.bench` | **the optimizer**, one slice at a time: ranked priorities, the merit (RMS spot at best focus, focal-length drift, image distance), a pattern search over the radii | `Weights`, `weightsOf(Priority)`, `rmsBest([SpotField])`, `Context`, `Base`, `baseOf`, `meritOf`, `OptWork`, `begin`, `advance`, `progressOf` |
| `solve.bench` | the solve: setup, readouts, the cross-section's rays, notes | `Readouts` (EFL, BFL, track, pupil, f-numbers, FOV, magnification, vignetting, axial color, …), `RayPath`, `Solved { controls, setup, readouts, rays, notes }`, `FAN_RAYS`, `solve(Design, Controls) -> Solved`, `rayPaths(setup, waves, count)` |
| `focus.bench` | the best focus: where the image plane gives the least RMS spot over the field (a closed form, as the JS reference) | `FOCUS_RINGS`, `bestShift([[Spot]]) -> f64`, `rmsAfter([Spot], shift) -> f64` (µm), `FocusReport { now, best, rmsNow, rmsBest }`, `focusReport(Setup, waves)`, `rmsText` |
| `lens.bench` | **the language**: builder, ports, state, hooks | `LensBench`, `Camera`, `FocusAt` (export); `State { out camera, controls, focusAt, askedAt, solved }`, `design(p) -> Design` |
| `section.bench` | the cross-section view, with its Grip handles (a radius, a semi-diameter and a gap each; one edit of the workbench file on release) | `sectionExtent(solved, p)`, `sectionNodes(solved, p, extent)`, `fitted`, `fieldColor`, `waveColor` |
| `readouts.bench` | the readouts and catalog panels | `readoutsPanel(solved, p)`, `catalogPanel(solved, p)`, `distanceText` |
| `prescription.bench` | the prescription table (number inputs bound to the text) | `prescriptionTable(solved, p)` |
| `export.bench` | the prescription as files: a CSV and a Zemax-style `.zmx` | `prescriptionCsv(solved, p)`, `prescriptionZmx(solved, p)` |
| `ui.bench` | **the `ui` block**: Controls (`format`, `waves`, `priority`), the `section` frame, one line per view, the actions (`exportCsv`, `exportZmx`, `optimize`) | (nothing to import) |

`examples/` holds the five starting designs (the Run pane's presets) and `refusals/` the five mistakes the manifest
lists with their codes.

## Adding a module or a view

The modules still to come (`plots`) plug in the same way:

1. **Optics a view needs** go in your own module and read `Setup` (`st.solved.setup`): `aimedRay`, `spotField`,
   `fieldCfg`, `chiefAt` and `pupilGrid` are what a ray fan, spot diagram, MTF, longitudinal aberration or field
   curvature plot is built from. Don't change `optics.bench`'s signatures; add functions beside them.
2. **A result to keep between steps** (a best focus, a chosen field point) goes in `State` (`lens.bench`), with its
   Control's record in `design.bench` and the input as a `step` parameter; the focus offset already lives in
   `Controls.focus` (the image plane is `focus` mm past the paraxial focus): set it in `step`, before `resolved`.
   A result computed from the design alone can be computed in the view, or added to `Solved` and filled in `solve`.
3. **A view** is a function in your module, `(st: Solved, p: LensBench, …) -> Node` (or `-> Box` for a panel), and one
   entry in `ui.bench`'s block: `fn <view>(st: State, p: LensBench, v: View) -> Node @ <frame> { return <yours>(st.solved, p, …) }`
   with a `frame <name>(st, p) -> Extent` beside it when it draws in frame units, and a `///` title line.
4. **A gesture's target** (a Grip's, a bound input's) is a `Path<f64>` from the view's `p`, such as
   `p.surface[i].radius`; pass it into your module as a `Path<f64>` parameter (`prescription.bench` writes
   `bind(p.surface[i].radius)` there). A Grip or input writes only literals in the text the run opened: the workbench
   file's chain, not a package file. Strings and enum members cannot be written yet (a glass is typed in the text).
5. **Show it**: the workbench file's `.show(...)` places `design.view.<view>` as a cell (one dock pane each); add yours
   to a `.column`, `.row` or `.tabs` there.
6. **An action** (export, optimize) is an `action` entry in the `ui` block (VIEWS.md `[action.*]`); an edit it gives is
   a key path from `p`, numbers only. `ui.bench`'s `optimize` is the sliced shape: a work record (`OptWork`), one
   slice a call, `.edits(changes:)` at the end; `exportCsv` is the one-call shape, a `.text` file.

Rehash the manifest after editing any file (the page and `wb` refuse a stale hash): `wb package hash packages/lensbench`.

## Traps

- **`use "lensbench"` refuses the package with K004 or K006 after an edit** → rehash: `wb package hash examples/lens-bench/packages/lensbench`. (confirmed 2026-12-07)
- **A `send` or `play` in a panel (`-> Box`) does nothing on a workbench's page** → make the input a Control (`ui.bench`'s `focus`, `bestFocus`: the page's `.controls` cell draws them) and let the panel read the state. (confirmed 2026-12-07)
- **A field `f64 in 0...5000 = nan` is refused (A056: the default is out of range)** → keep `Surface.t` unranged; a gap dragged below 0 is flagged by the `surfacesCross` note, not stopped. (confirmed 2026-12-07)
- **A module's `pub` name is "not defined here" in another module of the package** → import it: `use "<file>.bench" { <name> }`; a package's files share `pub` names only through `use`. (confirmed 2026-12-07)
- **The optimizer's edits land as `radius: 1.59` when a test applies a commit to the workbench text** → a `Commit`'s offsets are UTF-16 units and the file has a non-ASCII letter (Merté): splice a `Vec<u16>`, not the `&str`. (confirmed 2026-12-07)
