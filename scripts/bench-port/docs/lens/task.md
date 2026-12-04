# Task: a lens bench's optics, in Bench

`original/optics/` is the computation of a lens design workbench, in plain JavaScript that the kit does not check: the glass and geometry of a prescription, first-order optics, an exact ray trace and the aiming of rays, the setup of a solve, spot diagrams and aberration curves. `original/examples/` and `original/glasses.csv` show its data.

**Rewrite that computation in Bench**, the kit's checked language, so that a program can type-check it, bound it and run it. We want to learn whether Bench is a good language to write a library like this in, so what is hard matters as much as what passes.

## Entries

`signatures.js` declares each entry: its name, the types it takes and gives (kit/define's types, as `docs/kit/API.md` ▸ Types describes them) and a note where it differs from the original. Entries in group `first` come first (geometry, first-order, trace, setup); group `further` (spots and fans) after, as far as you get. The entries are:

- `indices`, `sag`, `geometryProblems`, `buildSystem` (original/optics/geometry.js)
- `firstOrder` (paraxial.js)
- `traceRay`, `atPlane`, `aimedRay` (trace.js)
- `setup`, `fieldConfig`, `sensorSides`, `pupilGrid` (setup.js)
- further: `diffractionMtf`, `mtfCurve`, `spotStats`, `statsAt`, `bestShift`, `chiefAt`, `spotField`, `spotReport` (spots.js)
- further: `fan`, `lsa`, `curvature` (fans.js)

Each entry is judged on its own, so a mistake in one function refuses only the entries that reach it. The entries that pass are then also compiled together, as one library would be.

## What your functions can name

Your own top-level functions and constants; `Math` (every function and constant of JavaScript's, but `random`); `Number.isFinite`, `Number.isInteger`, `Number.isNaN`; `Infinity`; `NaN`; and what `docs/` says every Bench or CPU-tier lambda has. Numbers are `f64`.

The kit has two tiers (`docs/kit/API.md` ▸ A slot's `tier`, and `docs/kit/docs/lambdas.md`). The checker puts each entry in a Bench slot first and, if Bench refuses it, in a `tier: "cpu"` slot, with every function it reaches. Both pass. It reports which tier each came to and why. Write the stricter Bench where it is natural, and say where it was not.

## Checking

`./check.sh` judges every entry; `./check.sh <entry> …` judges those alone, which is quicker. For each it prints:

- whether it lowers, with the kit's own diagnostics at your file and line (a diagnostic "at the signature of <entry>" is about what your function takes or returns);
- its tier and needs;
- for a Bench entry, what a GPU shader target would refuse of it (information, not a failure);
- how many inputs give the original's answer, in the kit's reference interpreter and in the JavaScript it emits. A number may differ by 1e-9 of its size (of 1, below 1); everything else must be equal; an absent field and `null` are the same;
- a run-time budget trap, with your line.

## Proposing a signature

If an entry's declared signature cannot be met, or is clearly the wrong one for Bench, add `proposals.js` beside `check.sh`:

```js
import { list, struct, opt, enumOf } from "kit/define";

export default {
  <entry>: {
    why: "<why the declared signature does not serve>",
    params: [["<param>", <type>]],
    returns: <type>,
    calls: "<function>",                      // optional: your function's name, when it is not the entry's
    args: (<the declared arguments>) => [<your arguments>],          // optional: plain JavaScript that reshapes
    result: (<your result>, <the declared arguments>) => <the declared shape>,   // optional: the same, back
  },
};
```

The adapters change the shape of values and nothing else.

## Hand in

`bench/`, `proposals.js` if you propose anything, and `REPORT.md` (rules.md, R5).
