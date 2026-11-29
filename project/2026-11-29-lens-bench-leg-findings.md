# Findings: the Lens Bench leg, a whole workbench on today's kit

*2026-11-29, leaf `8uxLw7` (the integrator's hand review). Inputs: [the plan](2026-11-29-lens-bench-leg-plan.md), the harness and both frozen runs in [scripts/lens-trial](../scripts/lens-trial/README.md) (`b17aadf`), each run's `REPORT.md`, `metrics.json` and screenshots, read and looked at by the integrator. Figures come from `node scripts/lens-trial/metrics.js <run>` and `node scripts/lens-trial/check.js <run>`, as the harness README records.*

## The answer

**The feedback loop works today, on a non-game workbench.** Two blind agents, Sonnet and Haiku, each built a whole Lens Bench from Ben's sketch with the kit's docs alone: Grammar, Dialect, runtime, UI with Grips and Controls, two examples transcribed from 1930s Zeiss patents, and a glue. Both met Ben's bar ("a nontrivial Lens Bench that can model up to reasonably complex designs like Sonnar and Double Gauss") with **no massage at all**: EFL and BFL match the checker's independent trace to the third decimal (Double Gauss 99.913 / 65.329, Sonnar 100.030 / 48.366), the cross-section shows the traced fans reaching the image plane, a Grip drag changes the lens and writes the radius back into the Program, and field and aperture Controls move the rays.

| | Sonnet | Haiku |
|---|---|---|
| Wall time, turns, cost | 234 s, 37, $1.16 | 539 s, 46, $0.71 |
| Tokens: cache creation / cache read / output | 160,901 / 2,016,281 / 31,615 | 223,252 / 6,086,439 / 114,065 |
| Its own difficulty | 2 of 5 | 3 of 5 |
| Checker runs to clean | 4 | 7 |
| Trusted runtime JS | trace 100 lines, runtime 112 | trace 217 lines, runtime 24 |

## What the screenshots show (looked at by hand)

- **Sonnet**: clean cross-sections of both lenses, element outlines shaded, axial and field fans in two colors converging on a green image plane, a Grip at each curved surface's rim. It reads as a lens diagram a student would recognize.
- **Haiku**: a correct but rougher picture: thin outlines, every Grip clustered along the lower rims, rays in one color; its 328 ops (to Sonnet's 29) are mostly short segments.
- **Both**: the 8-unit mono text (the EFL line at the top, the caption at the bottom) is unreadable at stage size, and the lens sits small in a fixed frame: Draw has no font that scales and no zoom (feasibility gap 5, confirmed in use).
- **Every screenshot carries one page diagnostic**: H011, "the Grip radius [n] … is drawn disabled: no call is at line 50, column 39", for each preset's last Grip, in WebKit only (`4x0Ogz`). It may be the same family as Ben's unreproduced "1 badged" report of 11-28.

## Findings

1. **No Runtime Lambda carried the work.** Sonnet's Dialect declares `slots: {}`: a Program is pure data (surfaces), and the trace (paraxial y-nu, an exact meridional trace, ray aiming) is trusted runtime JS. The kit's checked lowering ran only on the Draw builders, which map state lists to ops. This is the interim ruling working as designed, and it worked well; it also means the kit's checking guarded none of the optics. The CPU tier's stage 4 (Library functions in the tier, called from the runtime) is what would bring the trace under the kit's checks and later to wasm and the GPU; this leg says it is wanted for checking and portability, not for capability.
2. **State does not survive a Grip's rebuild.** A Grip preview rebuilds the part and reruns `init`, so state set by Event inputs resets. Sonnet read that in kit/run's README and made field and aperture params with `to: param.*` Controls; Haiku kept them in Event-fed state, which a drag would reset (not tested). API.md and the `defineUI` docs do not say it. A design question: should a rebuild carry an Event-fed value, or should the docs steer such values to params?
3. **Draw points from a Dialect's own vector type are refused** (`0AGJwU`): a `line`'s `points` wants `[[f64; 2]; …]`, and a state list of the Dialect's nominal `vector(2, "f64")` is L003, with 9007199254740991 printed as the max. Both legs hit it; the docs say the opposite.
4. **A Grip's override skips the Grammar's slot check** (`9m3gUi`, fail-open): a drag wrote radius 44.4 on a 44.5 semi-diameter, which the leg's own E002 refuses in text. Sonnet saw it in the checker's note and flagged it.
5. **A Grammar check cannot read a data file**, so Sonnet's glass table is a JS module the check and the runtime both import, while Haiku's is `glasses.json` read as `ctx.files` but unchecked at build time. One copy works either way; a check that refuses an unknown glass needs the module.
6. **A Control's starting value is a static literal**, so a part-local Control may show 2 on a lens declared at f/1.4 (both legs).
7. **Docs:** the controls draft's correction on Ref ids contradicts kit/define (`BtcfZB`, Haiku read it); Haiku found the root tag only by trial; API.md routes authors to a project draft for the Control kinds.
8. **Reading load:** Sonnet read 2.0M cached tokens and Haiku 6.1M over their runs (cache reads count every turn's context, so they scale with turns times context; creation, 161k and 223k, is closer to what each read once). The drift review's finding 6 asked for a figure per leg; these are the first.

**Why one 8-unit font** (Ben asked, 2026-11-29): Draw's `text` op came from the DMG workbench's HUD in [the draw-list draft](2026-11-26-draw-list-draft.md) (a 20×18 character grid of 8×8 glyph tiles): one font, `"mono"`, and `GLYPH = 8` units a character (`kit/draw/ops.js`; `kit/draw/canvas.js` stretches the browser's monospace face to it), so every text op has a box the kit computes without measuring (hit-testing, frame conversion, the Game Boy profile's font sheet). That reason holds, but the size and the single face are a founding example's choices built in as general: an instance of [the overfit finding](2026-11-27-founding-example-overfit.md), made a day before its ruling and never checked against a non-game leg. A fix keeps boxes computable without the host: a `size` in frame units, and fonts a Dialect declares with their metrics as data.

## The kit work this calls for, ranked

1. **Fix the four filed issues** (`4x0Ogz`, `9m3gUi`, `0AGJwU`, `BtcfZB`): one is fail-open, one shows in every page session, one cost both legs a rewrite. Small.
2. **Draw: a font that scales, and a stage that fits its picture** (zoom and units). Every Lens screenshot is half-legible without them; Page Layout and Grotesk need the first. S–M each.
3. **State across a Grip rebuild** (finding 2): a ruling, then docs or a kit change. Small once ruled.
4. **A data file a Grammar check can read** (finding 5) and **a Control's starting value from the Program** (finding 6). S each.
5. **The next leg: the rest of the Lens sketch.** The optimizer (damped least squares in runtime JS today) and the performance tab (charts drawn from `line` and `text`, and a second view, which needs `layoutOf` in the host page). That leg tests tabs, charts and a long-running job sliced through state, none of which this one touched.
6. **CPU tier stages 2–4: not yet.** No leg needed them to work; their value here is checking and portability (finding 1). Revisit when Page Layout (text) or the optimizer under the kit's checks is scheduled.

## Rulings

1. **The view is the web** (Ben, 2026-11-29), after the font and canvas overfits: the kit owns the run, not the view. Ranks 2 and 6 above (Draw text and zoom; charts and tabs for the next leg) are superseded by [that plan](2026-11-29-view-is-the-web-plan.md); the four filed issues and the hi-res canvas (`3y7dmG`) are fixed meanwhile as stopgaps. Findings 2–4 (state across a Grip rebuild, a data file a check can read, a Control's starting value) and CPU tier stages 2–4 wait on Ben.
2. **The four waiting items** (Ben, 2026-11-29, accepting the integrator's recommendations: "I'm good with your take on the Lens questions"):
   - **State across a Grip rebuild (finding 2): steer, do not carry.** A rebuild keeps resetting Event-fed state; a value that should outlive a rebuild is a param. The docs (kit/API.md, the `defineUI` docs, the view contract) say so.
   - **A Grammar check may read a package's declared data files (finding 5).** One copy of a table, checked at build.
   - **A Control's starting value comes from the Program (finding 6).** A Control bound with `to` starts at its target's value; another Control may give a lambda of the built Program.
   - **CPU tier stages 2 to 4 stay on hold** until a workbench needs them (Page Layout's text, the optimizer under the kit's checks). `wCaxl0` (a read that traps) stays parked with them: its dogfood was canceled, so there is no new evidence to rule on.
