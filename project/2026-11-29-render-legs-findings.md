# Findings: the Lens leg rerun on `render`, two blind legs

*2026-11-29, leaf `X7ckxu` (container `uskwCu`). Inputs: [the view contract draft](2026-11-29-view-contract-draft.md), "The next iteration: a view as a pure function", built in `8b3f695` on the page of `829a3cf`; [the first dogfood's findings](2026-11-29-view-contract-dogfood-findings.md); the two frozen runs in `scripts/lens-trial/runs/2026-11-29-render-{sonnet,haiku}`, each with its `REPORT.md`, `REPLY.md`, `metrics.json` and log. Figures come from `node scripts/lens-trial/metrics.js <run>` and `node scripts/lens-trial/check.js --mode render <run>`. The pages were looked at by the integrator in screenshots taken with `sleepy shot --viewport 1600x1000` against the main checkout's server (`local/X7ckxu-shots/render-{sonnet,haiku}.png`, not committed). A short hand review: the integrator read each report's difficulty, view, docs and gaps sections and the checker's output, not every line of every hand-in. Both legs were set up from main at `8b3f695` and ran in parallel; the integrator's rechecks ran on main at `c0e6e9e`.*

## The answer

**Both pages work by eye, where two of the four custom-element pages did not.** A blind Sonnet and a blind Haiku each wrote their Lens Bench views as pure `render` functions, never opened a browser, and each page shows a large, legible cross-section with handles, readable text and working native inputs. That is the comparison Ben asked for before deciding which form the docs teach first.

**One leg did not pass its checker, and the cause is a kit defect, not the leg.** The generated fuzzer found, in both legs, that a part-local Control accepts a record with an unknown field (`XOeVvW`). Sonnet moved to wired Controls to get round it; Haiku could not, and handed in with that one failure.

| Leg | Wall, turns, cost | Own difficulty (view) | Checker | The page, by eye |
|---|---|---|---|---|
| `render`, Sonnet | 307 s, 36, $1.51 | 2 (2) | clean, no massage | a large cross-section with rays, handles and labels; a second view of native inputs (sliders, a number field per surface, glass menus) |
| `render`, Haiku | 525 s, 56, $0.80 | 4 (3) | **3 violations, all T118, all the kit's** (`XOeVvW`) | a legible cross-section with handles; a caption, a slider and a number field inside the framed SVG |
| custom element, Sonnet (2026-11-29) | 291 s, 44, $1.45 | 2 (2) | clean | **no picture** (slot 0 pixels high) |
| custom element, Haiku (2026-11-29) | 525 s, 64, $0.73 | 3 (3) | clean | legible; the top of the lens clipped |

Time and cost are about the same in both forms. The page layout changed between the two rounds (`829a3cf`), so "works by eye" compares `render` on the new page with elements on the old one: the old Sonnet page's fault (a column split with no height) was the host's and is fixed for both forms. What the comparison does show is that neither `render` leg had a sizing, drag or text-scale fault to make, because the shell owns those.

> **Rechecked 2026-11-29 after the review of `8b3f695`** (leaf `EPJBZJ`). The review found that the render check, the fuzzer and T117 all passed a view whose in-view inputs the host refuses on every event (a click's `wb-value` outside its Control's range, a select bound to a number): nothing read what the markup itself sends. W009 now judges that by the host's own functions. Both records were rechecked unchanged with the stricter checker (`node scripts/lens-trial/check.js --mode render <run>`): Sonnet is still clean, Haiku still has only its three T118s. So neither leg's verdict rested on the hole.

> **Rechecked 2026-11-29 after the review of `e7dd98a`** (issue `wBZMvp`). That W009 was itself unsound as a fail-closed check: it passed seven classes of markup the host refuses on every event (among them every `wb-edit` to an argument, which five of the Sonnet leg's six sending elements are) and refused three things the host takes. W009 now asks the host's own judge about every event the markup can send (kit/view's README, "W009: the host's own judge"). Both records were rechecked unchanged (`node scripts/lens-trial/check.js --mode render scripts/lens-trial/runs/2026-11-29-render-sonnet`, and `…-render-haiku`): both print "no violations", the Sonnet leg's `wb-edit` inputs now among what was judged. So neither leg's verdict rested on this hole either.

## Findings

1. **The fuzzer found a real kit defect in its first blind use, and then blocked a leg with it.** `{"control":"fNumber","value":{"value":15.7,"zz":1}}` is taken where it must be refused (T118, seed 1, interaction 16; reproduced by the integrator's recheck of the Haiku run). A part-local Control's record is checked for its range since `03c35f1`, and not for its shape. Haiku: "I found no way round it that does not hide it." **A checker that fails a hand-in for the kit's own fault costs a small model the leg**: Haiku rated the task 4 of 5, against 3 in the element round, and by its own account for this reason.
2. **The fuzzer stops at the first failure**, so one defect hid the other 119 interactions from Haiku (its gap 8). It should report every distinct failure, or go on past one it has reported.
3. **The fuzzer does not generate `wb-edit`** (Sonnet: "the table's `wb-edit` inputs and the 'Keep' buttons were never exercised"). The builder listed this as not generated; a leg met it at once.
4. **The render check gave neither leg a W code**, and both pages are sound, so it did not cry wolf. It also told them nothing about the picture: Sonnet wrote a throwaway script to rasterize its SVG and found spikes and colliding labels that way. A leg wants to see its picture; the check cannot show one.
5. **A native input inside a framed SVG works through `<foreignObject wb-at="…">`** (Haiku did it; it shows on the page). The docs do not say so, and the builder had not tried it. Sonnet, reading the same docs, concluded "a view with a frame is one SVG, so the sliders went into a second, frameless view".
6. **A person's settings reset after every radius drag**, because a rebuild reruns `init` (Sonnet's gap 1, and its "Keep" buttons). This is the Lens rulings' steer-to-params item (`WzYBi5`), and Sonnet tried exactly that (params with `to` Controls) and was pushed off it by finding 1. Fixing `XOeVvW` reopens the ruled path.
7. **A Control with both an Event input and `to` is unplayable in a preset**, and no doc says the two do not combine (Sonnet; filed with `XOeVvW`).
8. **Grip value math is undocumented** (Sonnet guessed the `length` formula and the axis sign), and a `length` Grip on a curved surface does not stay under the pointer: the fourth report to ask for a Grip whose value is a lambda of the pointer's point.
9. **Both legs kept decisions out of the view**: geometry, handles and labels are state; the functions format and place. Haiku read one thing from outside state, the frame's declared corner.
10. **Still open from before:** a Control's starting value from the Program (`WzYBi5`), and a Grammar check that reads a data file (ruled 2026-11-29, not built), each named again by both legs.

## What this calls for

1. **Fix `XOeVvW` first**: the shape check on a part-local Control's record, with the fuzzer's case as the red test. Then rerun the Haiku leg's checker on its frozen hand-in: it should be clean with no change to the hand-in.
2. **The fuzzer goes on past a failure and generates `wb-edit`** (findings 2 and 3).
3. **Say in kit/API.md that a native input may sit in a `<foreignObject>` of a framed view**, once the reviewer of `8b3f695` (leaf `EPJBZJ`) has checked the patch's namespace handling there.
4. **Ben's call, with this evidence: `render` is taught first** for SVG and static-markup views, the custom element stays the escape hatch for Canvas, WebGL and keyed lists. He agreed to that order on 2026-11-29 pending these legs; the legs support it. Not tested by them: a list that changes in its middle under a focused input (the patch's documented limit).
5. **A way for a leg to see its picture without a browser** is still missing (finding 4). Not designed here.

## What I did not verify

- I did not drag a handle or type in an input on either leg's page; the checker's Grip and Control checks and the fuzzer did, headless.
- The Haiku page's handles to the right of the image plane look misplaced; I did not look into whether that is the hand-in's own.
- Whether Haiku's higher difficulty is all finding 1 is its account, not a measurement.
- The camera trial was not rerun on `render`.
