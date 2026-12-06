# camera-sonnet: the leg's report (condensed by the main thread, session 54)

- **Runs:** 3 check.sh runs; one real finding: A007 `Expected Param<f64>, found Param<int>` at `.objdist(objdist)`, caused by `param(1500, in: 150...1000000)` (all int literals). First blamed the `fnumber` line.
- **Misleading:** A007 reported at the call, not the `let` that causes it; should say "write `1500.0`". Stand-in A007 at `.part(design)` and `(f64, LensBench)` cells say nothing about handles.
- **Fixes wished:** float-literal fix-it; "handle types are not built yet" instead of a type error.
- **Guesses (2):** `overflow: .keepLast` on the back wire (focusAt is `last 1`; no rule for choosing); `ahead` to `depth` edge `scale: [0.001]` with no offset (origins unstated).
- **Reached for:** positional `.wire(a, b)`, `scale: 1e-3`, `.shape({x: …})`; the pages steered off.
- **Frames:** unsure whether a quantity (`focal`) and a point (`focus`) use the same edge; how a point and a distance are told apart without tags.
- **Would change:** int-literal param warning in WORKBENCH; say which frame is the origin (does a point edge need an offset); keepLast vs keepFirst guidance; a worked delayed loop with a rename.
- **Difficulty 2.** camera.bench 51 lines; 2 GUESS, 0 STRAIN.
- **Rules:** misled: wb.wire-options; unsure: wb.frames, wb.edge; the rest clear. Expects no findings; risk: whether `ahead` to `depth` needs an offset.
