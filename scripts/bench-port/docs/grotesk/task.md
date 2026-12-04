# Task: a typeface's outlines, in Bench

`original/` is the outline construction of a parametric sans-serif typeface, in plain JavaScript that the kit does not check. `prims.js` builds contours (lists of nodes) and writes and reads them as SVG path data; `parts.js` makes stems, bars, rings and shoulders; `face.js` turns the face's settings into numbers; `lower.js` and `digits.js` hold the glyph recipes; `custom.js` draws a glyph a Program describes; `build.js` assembles the face. `grotesk.dialect.js`, `grotesk.grammar.js` and `examples/` show the data.

**Rewrite that computation in Bench**, the kit's checked language, so that a program can type-check it, bound it and run it. We want to learn whether Bench is a good language to write a library like this in, so what is hard matters as much as what passes.

**Scope.** The capitals and digits are not part of the task: take `UPPER` (`upper.js`) and `DIGITS` (`digits.js`) as empty dictionaries. The face is then `.notdef`, the space, the lowercase, the marks and any character only a custom glyph draws. `paramValues` is not part of the task either.

## Entries

`signatures.js` declares each entry: its name, the types it takes and gives (kit/define's types, as `docs/kit/API.md` ▸ Types describes them) and a note. The signatures say what the original functions take and return, as near as those types can. Do the entries of group `first` (the outline primitives) first; group `further` (recipes, custom glyphs and the face) after.

- first: `path`, `poly`, `ring`, `band`, `shift`, `shear`, `rot180`, `bounds`, `pathData`, `fromPathData`, `faceOf`;
- further: `LOWER`, `MARKS`, `notdef`, `customGlyph`, `nameOf`, `buildFace`.

**Some entries have no declared signature** (`open` in `signatures.js`): the types cannot say the original's shape. The note gives that shape: what the checker hands in and what result it expects. Propose a signature for each in `proposals.js` ("Proposing a signature", below); `calls` names your function, and `args` and `result` reshape between the note's values and yours. Such an entry passes only through your proposal.

Each entry is judged on its own, so a mistake in one function refuses only the entries that reach it. The entries that pass their declared signatures are then also compiled together, as one library would be.

## What your functions can name

Your own top-level functions and constants; `Math` (every function and constant of JavaScript's, but `random`); `Number.isFinite`, `Number.isInteger`, `Number.isNaN`; `Infinity`; `NaN`; and what `docs/` says every Bench or CPU-tier lambda has. Numbers are `f64`.

The kit has two tiers (`docs/kit/API.md` ▸ A slot's `tier`, and `docs/kit/docs/lambdas.md`). The checker puts each entry in a Bench slot first and, if Bench refuses it, in a `tier: "cpu"` slot, with every function it reaches. Both pass. It reports which tier each came to and why. Write the stricter Bench where it is natural, and say where it was not.

## Checking

`./check.sh` judges every entry; `./check.sh <entry> …` judges those alone, which is quicker. For each it prints:

- whether it lowers, with the kit's own diagnostics at your file and line (a diagnostic "at the signature of <entry>" is about what your function takes or returns);
- its tier and needs;
- for a Bench entry, what a GPU shader target would refuse of it (information, not a failure);
- how many inputs give the original's answer, in the kit's reference interpreter and in the JavaScript it emits. A number may differ by 1e-9 of its size (of 1, below 1). **A string must be equal, character for character**, so a number written into a string must be exactly the original's. Everything else must be equal; an absent field and `null` are the same;
- a run-time budget trap, with your line;
- for a passing entry, how long the emitted JavaScript takes against the original (information, not a failure). `BENCH_PORT_TIMING=0 ./check.sh …` leaves the timing out, which is quicker.

## Proposing a signature

If an entry's declared signature cannot be met, or is clearly the wrong one for Bench, or there is none, add `proposals.js` beside `check.sh`:

```js
import { list, struct, opt, enumOf } from "kit/define";

export default {
  <entry>: {
    why: "<why the declared signature does not serve, or what the types cannot say>",
    params: [["<param>", <type>]],
    returns: <type>,
    calls: "<function>",                      // optional: your function's name, when it is not the entry's
    args: (<the declared arguments>) => [<your arguments>],          // optional: plain JavaScript that reshapes
    result: (<your result>, <the declared arguments>) => <the declared shape>,   // optional: the same, back
  },
};
```

For an entry with no declared signature, "the declared arguments" and "the declared shape" are the ones its note gives. The adapters change the shape of values and nothing else.

## Hand in

`bench/`, `proposals.js`, and `REPORT.md` (rules.md, R5).
