# REPORT: Lens Bench

## 1. Difficulty

3 of 5. It finished and `./check.sh` exits 0, but it took seven checker runs, and the hardest parts (the grip address and the Draw point type) were found only by the checker, not by the docs.

## 2. What I built

- **Package `lens/`** (Dialect name `lens`, kit `0.5`): `lens.dialect.js`, `lens.grammar.js`, `lens.runtime.js`, `lens.ui.js`, `lens.trace.js` (listed under `lib`), `glasses.json`, `examples/double-gauss.js`, `examples/sonnar.js`, `wb-package.json`.
- **Glue `workbench.js`**: one Sonnar, f/2, with the page's `aperture` and `field` controls wired to it and its cross-section shown. The glue cannot import the example, so the Sonnar Program is written out in full inside it.
- **A Program** is one lens: `lens("name").param("fNumber", {value, min, max}).surface({radius?, thickness?, glass, size, stop?})`, one `.surface` call per surface, object side first. A surface with no `radius` is flat. The aperture stop is the flat surface with `stop: true`. Glasses are written by six-digit code, or `"air"`.
- **How a person uses it**: the page shows each glass element, the rays that reach the image plane, the axis, the image plane and the stop's blades. An f-number control (1 to 22) and a field half-angle control (0 to 21 degrees) re-trace the rays. Each curved surface has a grip on its rim, dragged radially to change its radius; the grip writes the new radius into the Program text through the kit's write-back. EFL and BFL are shown as two stats and offered as value outputs `efl` and `bfl`.
- **Results**: double-gauss EFL 99.913 mm, BFL 65.329 mm; Sonnar EFL 100.030 mm, BFL 48.366 mm. Both EFLs are within 0.5% of 100. Checker notes confirm the controls change the picture and the grips write back and move the EFL.

## 3. Where the trace lives

- **`lens/lens.trace.js`** computes the paraxial trace (EFL and BFL), the real refraction of rays through each surface, each element's outline, the marks and the grips. It is plain JavaScript, called from `lens/lens.runtime.js`: once at `init`, and again in `step` when an aperture or field record arrives.
- **Why plain JavaScript and not Dialect lambdas**: rays pass through a variable number of surfaces with square roots and trigonometry, and draw lists need literal point arrays. The runtime is the one place that can compute and keep that as state. I did not try to write the trace as lambdas, so this is a judgment rather than a tested limit.
- **`lens/glasses.json`** is a copy of `prescriptions/glasses.json`, read at run start as `ctx.files.glasses`. The runtime is the only place that can read a data file, so the table lives there. A JavaScript copy would duplicate the numbers, and the Grammar cannot see a data file at build time to check glass names against it.

## 4. Where the docs misled me

- **Ref id numbering** (`docs/kit/define/README.md` around line 49, against line 117 and `docs/project/2026-11-27-controls-draft.md` around line 360). One passage says `#n` counts the calls of that slot alone, the other says the calls across all the instance's slots in declaration order. I could not tell which is current, so I declared `surface` before `param` in the Grammar. Under either reading the surface index is then `k`.
- **Ref id tag for the root** (`docs/kit/define/README.md` ~line 49, the `<tag>.<slot>` form). The docs do not say what the tag is for a Program's root call. I tried no tag and `lens.`, and both failed. A `g("s")` example in the controls draft suggested the root's own name, and `record.name` worked. I used `record.name + ".surface#k:0.radius"`.
- **Draw points** (`docs/kit/API.md`, Seams, "An output lambda may build a point or vector as an array literal of exactly its dims"; and `docs/kit/draw/README.md`, "Write points as [<x>, <y>]"). I stored points as `vec2` vectors in the state and passed them as `line` points, which gave L003 (`[vec2; 48]` against `[[f64; 2]; …]`). The docs say vectors are plain arrays at run time; they do not say a state vector cannot feed a Draw field. I misread that.
- **Broken link**: `docs/kit/draw/README.md` cites `../../project/2026-11-26-draw-list-draft.md`, which is not in `docs/project/`.

## 5. What I guessed

- **Paraxial and sign conventions**: positive radius means the centre is on the image side, as the prescriptions' notes say; the reduced-angle trace `nu' = nu - y·phi`. The EFL result agrees with the published 100 mm.
- **Stop size**: the stop clips rays at its published size scaled by `designF / fNumber`, where `designF` is the f-number the Program was built at. The published stop is 23.5 mm, and the paraxial marginal height at the stop for f/1.4 is 23.36 mm, so the published numbers look consistent with f/1.4. The scaling rule is my own.
- **Entrance beam**: rays come from infinity with heights `f · EFL/(2N)` across the first surface, in five heights per fan, on axis and at the field angle. Rays are clipped by any surface's clear size and kept only if they reach the image plane. Only reaching rays are drawn.
- **Image plane**: its half-height is an `imageHeight` param, default 24 mm (a full-frame height). It is a guess, not from a prescription.
- **Field angle default**: 10 degrees, from each prescription's `fieldHalfAngle`.
- **Grip kind**: `length`, on the rim point, with `axis` as the unit radial direction. Moving the rim outward grows the radius. This is a geometric guess, and I did not test how it feels on the page.
- **Control ranges**: f-number 1 to 22 on a log curve; field 0 to 21 degrees.
- **Extent**: a constant box, -20 to 240 by -60 to 60. I did not try computing it from the record.
- **Part names**: the double-gauss part is named `Double Gauss (Biotar type), f/1-4`, because a part name may not contain a dot (S102).
- **Clock**: `{ demand: true }`, so nothing moves on a timer.
- **Glue**: uses the Sonnar, inlined, because the glue may import only the kit and the package.

## 6. APIs I fought

1. **Draw `points` from state.** The first version used `vec2` state and failed with L003. I rewrote the state as scalar segments (`ax, ay, bx, by`) and each layer builds `points: [[ax, ay], [bx, by]]`. Outlines are now one segment per item, not closed fills, so the element fill is gone.
2. **Grip addresses.** The grip target did not resolve until I found the root tag and the numbering, and I found both by trial against the checker.
3. **Radius bounds.** My first bound of ±1000 refused the −1150 mm radius in the double-gauss prescription (K012, B004). I widened it to ±5000.
4. **Part name dots.** `f/1.4` in the prescription's name cannot be a part name (S102), so I renamed it `f/1-4`.
5. **Grip `at` and `axis`** must be point arrays, not state vectors; the lambdas return `[g.x, g.y]` and `[g.ux, g.uy]`.
6. **Control values** are static in the UI, so the aperture form starts at 1.4 even for the f/2 Sonnar. See Gaps.

## 7. Gaps

- **G1. Build-time glass check.** A Grammar or Dialect check cannot see a data file, so an unknown glass code is not refused at build time. It is refused only at run start, where the runtime throws a plain `Error`, not a diagnostic with a code. *Smallest change*: let a Grammar check read the package's data files (or allow an enum taken from a data file's keys) at build time.
- **G2. Points from a state list.** A list of 2-D points in state cannot feed a Draw `line`'s `points`, so each segment is a separate item. *Smallest change*: let a `line` take a list of point-typed state values, or coerce `vec2` to `point2` in Draw fields.
- **G3. Control value from a Program param.** A UI control's `value` is a literal, so it cannot follow the Program's `fNumber`; the Sonnar's form starts at 1.4. *Smallest change*: let a control's `value` name a param (`"param.fNumber"`), or take it from the part's record.
- **G4. Frame extent from the record.** I used a constant box because I did not confirm that `extent(record)` can loop over the record's surfaces. Not a confirmed gap; it is a thing I did not test.

## 8. Docs I could not reach

- `docs/kit/draw/README.md` links `../../project/2026-11-26-draw-list-draft.md`, which is not in `docs/project/`.
- Links out of `docs/`, which I did not follow under R1: `../../scripts/ui-trial/docs/ui-draft.md` and `../../scripts/ui-trial/checker` (`docs/kit/define/README.md`); `../../scripts/define-trial/docs/rules.md` (`docs/kit/define/README.md`); `../../scripts/pkg-trial/README.md` and `scripts/pkg/hash.js` (`docs/kit/package/README.md`); `../vendor/acorn` (`docs/kit/package/README.md`).
- I did not read the kit's source, as START.md asks. I read `docs/kit/run/README.md`, `docs/kit/page/README.md` and `docs/kit/compose/README.md` only in part, by search and section.

## 9. Checker runs

Seven runs, all logged in `log.jsonl`:

| Run | Result | Codes |
|---|---|---|
| 1 | exit 1 | K012 (radius below min), L003 (state vector as Draw points), S111 |
| 2 | exit 1 | S102 (dot in part name), S111, T107 (no enabled grip) |
| 3 | exit 1 | T107 (grip address `lens.surface#k` not resolved) |
| 4 | exit 1 | T107 (grip address `surface#k` with no tag) |
| 5 | exit 0 | none (`record.name` tag; `surface` slot declared first) |
| 6 | exit 0 | none (stop scaled with f-number) |
| 7 | exit 0 | none (final, unchanged since run 6) |

Outside the working folder I wrote two scratch files while probing the trace: a Node probe directory `/private/tmp/hM86u4-scratch` and a checker output file `/tmp/hM86u4-haiku-check.txt`. I deleted both after use.
