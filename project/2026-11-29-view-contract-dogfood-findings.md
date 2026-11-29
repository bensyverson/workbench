# Findings: the view contract's dogfood, four blind legs

*2026-11-29, leaf `AQdd7m` (container `uskwCu`). Inputs: [the view contract draft](2026-11-29-view-contract-draft.md) and its prototype (`aa8a6e2`, `54223d8`); the four frozen runs in `scripts/lens-trial/runs/2026-11-29-view-{sonnet,haiku}` and `scripts/camera-trial/runs/2026-11-29-{sonnet,haiku}`, each with its `REPORT.md`, `metrics.json` and log. Figures come from `node scripts/lens-trial/metrics.js <run>`, `node scripts/lens-trial/check.js --mode view <run>` and `node scripts/camera-trial/check.js <run>`. The pages were looked at by the integrator in screenshots taken with `sleepy shot` at 1600×1000, four seconds after load. A short hand review: the integrator read each report's difficulty and view sections and the checker's notes, not every line of every hand-in.*

## The answer

**Gluing two DSLs into a new application works, for small models, today.** A blind Sonnet and a blind Haiku each built a reduced Virtual Camera: a scene-and-camera language of their own, glued to a frozen Lens Bench package they could not edit, with the lens arriving as data on a typed wire and traced at each source's wavelength. Both passed the checker with **no massage**: film centers and blur match the checker's independent trace in all five scenes (the blue and red pair included: 2.63 and 1.35 mm against 2.62 and 1.34), and a radius changed in the lens part changes the film as the trace says.

**The view contract is usable from the docs alone, and its feedback loop is not good enough.** All four legs wrote a web view and passed. But **two of the four pages are visibly broken in a browser while their checkers pass**: nothing a blind leg can run executes its element or lays out its page.

| Leg | Wall, turns, cost | Own difficulty (view) | Checker | The page, by eye |
|---|---|---|---|---|
| Lens view, Sonnet | 291 s, 44, $1.45 | 2 (2) | clean | **no picture**: the view's slot has height 0 |
| Lens view, Haiku | 525 s, 64, $0.73 | 3 (3) | clean | a legible cross-section with handles and real text; the top of the lens is clipped |
| Camera, Sonnet | 193 s, 33, $0.91 | 2 (1) | clean | the lens view shows; **the photograph is blank white** |
| Camera, Haiku | 616 s, 54, $0.82 | 3 (not read) | clean | both views; blue, red and green light on the film |

The 2026-11-29 Draw run of the Lens leg, for comparison: Sonnet 234 s, 37 turns, $1.16; Haiku 539 s, 46 turns, $0.71. A web view cost Sonnet about a quarter more and Haiku about the same.

## Findings

1. **The checker cannot see a page, and two pages are wrong.** The Lens Sonnet hand-in's glue shows `split("column", [4, 1], <view>, "controls")`: its element measures 448×243 pixels inside a slot 0 pixels high, so nothing shows (measured with `sleepy query` on `#views .view-slot` and the element). That is the host's sizing gap the first real view already reported (nobody sizes a view outside a stack), met by a blind leg within the hour. The Camera Sonnet hand-in's photograph (a canvas) is blank white on the page; **not diagnosed**.
   > **Corrected 2026-11-29 (leaf `WWgEfw`):** it was not a second bug and the canvas was not blank. It is the same column-split collapse: the glue nests `split("column", [0.7, 0.3], …)` in a row, and the photograph's cell measured 232 by 1 pixels with a drawn 215 by 143 canvas clipped inside it (`sleepy query`). With the host fixed and the run untouched the cell is 592 by 669 and the photograph shows.
2. **A demand part beside a demand part cost both camera legs time** (`EVZck1`). Sonnet: "the work was finding in the docs which clock a camera fed only by a value wire needs". Haiku: "a demand part never steps on a wire alone, so the camera first stayed dark" (the checker's T208 caught it).
3. **A frame's extent refuses a y-up frame** (D030; Haiku's camera leg). Not looked into.
4. **The self-cutting drag did bite** (Haiku's Lens leg: "the drag … needed the handle's DOM to survive each snapshot"), though the docs now warn of it.
5. **Text is legible when a view does not follow the frame rule for it**: Haiku's Lens view prints EFL and BFL as HTML under the SVG. The frozen Lens view, which draws its labels in frame units, is unreadable at page size (visible in both camera screenshots).
6. **Views decided nothing, by their own account**: every report that was read says its element only draws and converts coordinates, with color computed in the runtime.
7. **Lens Sonnet's gaps** (its report, section 8): a live glass catalog as a logged input, and a glass `pick` that would duplicate the JS table (the data-file ruling of 2026-11-29 answers the second).

8. **The lens diagram is still tiny** (Ben, looking at a page, 2026-11-29: "Looks like the lens diagram continues to be tiny"). The complaint that started this stage is not fixed. The prototype mounts the whole layout inside the old stage column (about 467 pixels wide at a 1600-pixel window: its builder's deviation 9), a split divides that again (the lens view is about 180 to 230 pixels wide in both camera pages), and the frozen view's text is in frame units. The view contract removed the low-resolution canvas; the page still gives a view almost no room.

## What this calls for

1. **A feedback loop that runs the view** (Ben, 2026-11-29: an agent faking interactions with `sleepy` is slow and fragile; state as one object, interactions as pure functions, tests and fuzzing on them). The draft's new section "The next iteration: a view as a pure function" proposes it: `render(snapshot)` giving markup with declared gesture attributes, one kit shell element that owns sizing, text scale, pointer capture and the four events, a checker that calls `render` on real snapshots, and a generated fuzzer over the declared Controls and Grips. Finding 1 is the evidence for it: both broken pages are failures a shell would own or a `render` check would catch.
2. **Give views the page.** The layout takes the page's main area, not the old stage column; a slot is sized from a framed view's extent; a column split keeps its height. Whatever happens to 1, this is what a person sees first (finding 8).
3. **Rule on `EVZck1`**: a demand part should step when a wired value changes. Both camera legs lost time to it.
4. **Diagnose** the blank photograph and the y-up extent refusal.
5. **Then the deletion plan** (Draw, layers, the canvas stage), after an independent review of the prototype (`aa8a6e2`, `54223d8`: unreviewed).
