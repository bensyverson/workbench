# Lens Bench report

## 1. Difficulty

**2 of 5.** The docs covered the package, the view and write-back well. The friction was the keyed-Control crash and fitting a radius drag into a linear Grip.

## 2. What I built

`lens/` is a package, and `workbench.js` composes one part of it (the Sonnar) with the cross-section above the Controls.

A Program lists surfaces from the object side:

```js
lens("sonnar")
  .param("field", { value: 10, min: 0, max: 25 })
  .param("fnumber", { value: 2, min: 2, max: 22 })
  .format({ width: 36, height: 24 })
  .surface({ radius: 57, thickness: 8, glass: "619605", semi: 34.5 })
  .surface({ stop: true, thickness: 7.5, semi: 15 })        // flat; no radius, no glass
  .surface({ radius: -152.64, glass: "air", semi: 17 })     // no thickness: image at paraxial focus
```

(That shows the form only; it is not a whole lens.) A flat surface leaves out `radius`. `glass` is what follows the surface. Giving the last surface a `thickness` puts the image plane there, to show defocus.

The build refuses: an unknown glass (G004), a radius too small for its semi-diameter (G005), a stop count other than one (G007), a missing or out-of-range `field`/`fnumber` param (G011), and related mistakes (G001 to G010). I proved G004 through the checker. The others are untested.

How a person uses it:
- Drag a white handle on a surface to change its radius; release writes it into the text.
- Set the field half-angle and f-number with the two Controls.
- Read EFL, BFL, effective f-number, image height, the half field the format needs and the blocked-ray count above the drawing.
- Hover an element for its glass, nd and vd.

Results: Double Gauss EFL 99.913, BFL 65.329 mm. Sonnar EFL 100.030, BFL 48.366 mm. Both match the checker's own trace.

At full aperture and 10° field some outer rays are **blocked** and drawn dashed, including two of the Double Gauss's on-axis rays. Real rays pass a few tenths of a millimeter or more outside the prescriptions' semi-diameters, which were derived paraxially. I kept the published-file values rather than enlarge them.

**Not verified:** I never saw the element in a browser. I checked the state's geometry by drawing it with a throwaway SVG script, and ran the element's code against a stub DOM (snapshot, then a drag). Layout, text size, pointer mapping and real drag feel are unchecked.

The optimizer, charts and live catalog are not built.

## 3. Where the trace lives

- `lens/trace.js` computes the paraxial EFL and BFL, the real meridional trace, the stop aiming, the element outlines and the handle positions.
- `lens/lens.runtime.js` (demand clock) puts its result in state at `init` and again on a param change.
- `lens/glasses.js` is the glass table.

The trace is in the runtime and not in lambdas because it fills lists in loops, which UI lambdas and reads cannot do. The table is a `.js` module and not a data file so that the Grammar's check can refuse an unknown glass at build, with a line number.

## 4. The view

**2 of 5.** `section-view.js` draws SVG from state. It computes only presentation:
- the viewBox and aspect ratio from the frame extent;
- label and handle sizes, and the length of the stop blades;
- number formatting and the "stop is wide open" wording (from `fNumber > fNumberAsked`);
- the label position at each element's middle, read by index from the outline (it relies on 25 points a face);
- pointer to frame coordinates, through `getScreenCTM().inverse()`.

The one thing a test might want to ask is the "wide open" comparison, which would be better as a state bool. The element keeps only the drag in progress. Its handle circles are reused across snapshots so pointer capture survives previews.

## 5. Where the docs misled me

- `project/2026-11-27-controls-draft.md` §7 says "A Grip needs a Draw stage". `define/README.md` ▸ Views says a view with a frame also serves, which is what works.
- `define/README.md` describes keyed part-local Controls (`each` with `to`) as an ordinary form. Using one crashed `check.sh` (see 7).
- `docs/record.md` says a one-argument value stands bare for a `once` slot, but is unclear for items of a non-`once` list. I wrote code that accepts either.
- `START.md` and `API.md` do not say that `hash.sh` reformats the whole manifest. A text edit I made afterwards matched nothing, and a deliberately broken example appeared to pass until I looked.

## 6. What I guessed

- One `.surface({...})` slot for surfaces and the stop, since separate slots would lose their order in the record.
- Field and f-number are **params** with Controls `to: "param.…"`, not Event inputs held in state, because a radius edit rebuilds the part.
- So `workbench.js` has nothing to wire: part-local Controls need no wire. The task's "wires what a person plays" is met only by placing `controls` in the layout.
- Image plane at the paraxial focus unless the last surface has a thickness.
- f-number sets the stop radius paraxially, clamped to the stop's `semi`. Rays are then aimed with real traces to fill that stop (7 per fan, 0.995 of its radius).
- Frame `section` has y downward. Its extent ignores radii, so a drag does not rescale the picture under the pointer. A very long focus can therefore leave the frame.
- Handles sit at 0.85 of the semi-diameter, alternating above and below the axis. On a face that I trim where an element's faces would cross, a handle may sit slightly off the outline.
- Element outlines: each face to its semi-diameter, then a ground flat; the edge is lowered where faces would cross.
- `efl` and `bfl` are `f64@mm`, and 0 when afocal.

## 7. APIs I fought

- **Keyed Controls.** I used `each` so each form took its `value`, `min` and `max` from the Program's param. `check.sh` exited 3: `the checker itself failed: the Control 'double-gauss.fieldAngle' has no instance 'undefined': its keys are field`. It seems to play a keyed Control without a `key`. I dropped `each` for plain part-local Controls. This looks like a checker or kit bug worth fixing.
- **Length Grips.** The value is linear in the drag, but a surface point's position is not linear in radius. The axis is d(sag)/dR at the handle, floored at 0.05 so near-flat surfaces are not hair-triggered. For those, and for large drags, the handle does not stay under the pointer.

## 8. Gaps

1. **A Control's range and value from the Program.** With `each` unusable, the forms are static: field 0 to 30 starting at 10, aperture 1 to 22 starting at 2. The Double Gauss opens at f/1.4 while its form says 2, unless the host reads the param (I could not tell). Values outside a Program's param range are offered and should be refused by the run. *Smallest change:* a Control with `to: "param.x"` takes value, min and max from the param by default.
2. **A Grip whose value is not linear in the drag.** *Smallest change:* a Grip kind taking `value: (item, s, point) => number`, or one for "radius of the arc through the pointer".
3. **Data files at build time.** A Grammar check cannot read `files`, so a catalog kept as data cannot refuse an unknown name at build. *Smallest change:* pass the decoded files in the check's `ctx`.
4. **A live glass catalog.** I found no documented way to fetch one as a logged, replayable input. *Smallest change:* a host-fetched data source that enters the run as an input.
5. **Picking a glass on the page.** A `pick` Control needs a CSV or JSON file, which would duplicate the `.js` table because of gap 3. Not built.

## 9. Docs I could not reach

None needed.

## 10. Checker runs

9 runs:

1. K002: a test name with spaces.
2. Exit 3: the keyed-Control crash.
3. No violations.
4. No violations (meant to test a bad example, but my edit had not listed it).
5. No violations (after removing it).
6. No violations (same failed edit, second try).
7. K012 wrapping G004: the intended refusal.
8. No violations.
9. No violations (final, after the report was written).

The element outline code changed after run 3; runs 4 onward cover it.
