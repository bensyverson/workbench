# camera-haiku: the leg's report (condensed by the main thread, session 54)

- **Runs:** 1 check.sh run, 14 stand-in findings, passed. Also checked and built the parts in a scratch file (made `pub`).
- **Misleading:** stand-in A007 `Expected int, found LensBench` at `.part`, and A033 "no member out/in/frame": read as wrong part types; cost a look at the packages.
- **Guesses (2):** `delay: true` on the focusRequest wire; `ahead` (mm) to `depth` (m) edge `scale 0.001`, no offset (origins unstated). Unmarked: values and ranges.
- **Frames:** wrote an edge for `mm` to `mm` too, since [wb.units] says a package's own frames take explicit edges; but a same-named `mm` could be read as the units package's `mm` (then no edge, or S257).
- **Would change:** say whether a package frame named `mm` is the units package's `mm`; say where origins sit (offset 0 means coincident origins?); one example with a `.rename` and a delayed loop; name the stand-ins in A007/A033.
- **Difficulty 3.** camera.bench 39 lines; 2 GUESS, 0 STRAIN.
- **Rules:** unsure: wb.edge (offset origin), wb.units (same-named mm), wb.bare-handles (not stated for a bare slider or Out in a cell); the rest clear or unused. Expects no findings; doubt on the mm edge.
