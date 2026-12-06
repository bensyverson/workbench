# typeset-sonnet: the leg's report (saved by the main thread, session 54)

Wrote typeset.bench (42 lines, workbench `typeset`) and scratch-parts.bench.

1. **Runs:** check.sh 4 times, all exit 0. Run 1: 0 parse errors, 15 findings; real one: the `size` slider inferred as Param<int>. Run 2 unchanged (sed failed). Run 3: 0 parse, 13 findings, all handle noise. Run 4 rerun to filter. `wb bench check`/`build` on scratch-parts.bench: ok, "no Programs".
2. **Misleading diagnostics:** `A007 Expected Param<f64>, found Param<int>` at `.size(size)` names no cause: `param(12, in: 6...36)` as a top-level let is Param<int>; it should say int literals made it Param<int> and suggest `12.0, 6.0...36.0`. The A007 `.part(<part>)` messages ("Expected `int`, found `Face`") are stand-in noise that look real.
3. **Fixes wished for:** the Param<int> to Param<f64> fix named by the message.
4. **Guesses:** builder steps taking `param(...)` inline (`[settle.param-call]`), settled by the checker; `.edge(..., scale: [1.0])` with no offset for a 1-D frame; `(1, narrow)`, a bare part as a cell (not judged yet). No GUESS comments.
5. **Strains:** 1: the shared `size` needs `12.0, 6.0...36.0`, though the same literals are fine inline as a field argument.
6. **Reached for first:** all params inline; `param(12, in: 6...36)` for the shared slider (caught); nearly `.wire(from: design.out.metrics, to: [narrow.in.metrics, wide.in.metrics])`, a fan-out list from node-graph tools; wrote two wires per WORKBENCH.md.
7. **Parts and handles:** naming parts by `let` easy; `design.out.metrics`, `narrow.in.metrics`, `design.frame.em` easy from the task's table. With builders written in the file, `.frame.em`/`.frame.fu` are a promise (no frames declared since frames do not parse). Every handle gives A033 today.
8. **Wires:** one output into two sheets, easy; the two packages' separately declared `Metrics` match by shape. Unwired event inputs allowed (`[wb.required-input]`).
9. **Frames and edges:** two edges em to each sheet's fu, `scale: [1.0]`, no offset. Unsure whether an edge between untagged parts is accepted, and of kind and dims without tags.
10. **Params, clock and page:** shared `size` as one top-level let (needs float literals); 8 sliders inline; `.clock(.none)` (all parts demand); `.column(items: [(1, .controls), (6, .row(items: [(1, narrow), (1, wide)]))])`, reading "one share on top, six below" as the row taking 6 (ambiguous). A trailing comma in `items` parsed.
11. **Would change:** WORKBENCH.md's Params sample should say int literals make Param<int>; show a fan-out (one output, two inputs); show a column holding a row with shares; say whether trailing commas are allowed; say where a builder-made part's `frame` handles come from versus `<package>.<program>`.
12. **Difficulty 2.** typeset.bench 42 lines, scratch 6; 0 GUESS, 1 STRAIN.
13. **WORKBENCH.md rules:** clear: wb.file, kit-package, every-part, part-let, part, handles, required-input, wire, wire-fit, one-wire, clock, instant-zero, page, bare-handles, page-text. Unsure: wb.params (no int/float note), wb.edge (untagged builder frames; `[1.0]` for 1-D), wb.untagged, wb.log (what happens to unwired event inputs with no log). Expects the kit to report nothing; unsure whether an unplaced part (`design`) is refused.
