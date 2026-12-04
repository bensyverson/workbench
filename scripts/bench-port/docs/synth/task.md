# Task: an FM synthesizer's sound, in Bench

`original/` is the computation of an FM synthesizer, in plain JavaScript that the kit does not check: pitch, per-operator envelopes, the order of operators along their modulation cables, voices that steal the oldest, a renderer that makes samples, and a writer of `.wav` files. `original/fm.dialect.js`, `original/fm.grammar.js` and `original/examples/` show its data. The values that matter run per sample: voices, envelopes and operator phases change at every step, and a render of a few seconds is hundreds of thousands of steps.

**Rewrite that computation in Bench**, the kit's checked language, so that a program can type-check it, bound it and run it. We want to learn whether Bench is a good language to write a library like this in, and how fast what it emits is, so what is hard matters as much as what passes.

## Entries

`signatures.js` declares each entry: its name, the types it takes and gives (kit/define's types, as `docs/kit/API.md` ▸ Types describes them), as near as those types can say what the original takes and returns, and a note. Entries in group `first` come first (pitch, envelopes, the operator graph and the renderer); group `further` after, as far as you get. The entries are:

- `noteHz`, `opHz` (original/pitch.js)
- `makeEnv`, `release`, `stepEnv`, `shape` (env.js)
- `order` (graph.js), `orderedOps` (patch.js)
- `schedule`, `lengthOf`, `renderPatch` (synth.js)
- further: `noteName` (pitch.js), `renderAll` (render.js)
- further: `patchOfState`, `patchOfRecord` (patch.js)
- further: `containerBits`, `encodeWav`, `base64`, `exportWav` (wav.js)

A function an entry's original calls that is not itself an entry is yours to write as you need it.

**Some entries have no declared signature** (`open` in `signatures.js`), because the kit's types cannot say what the original takes or gives. Their note describes the original's shape. For each, write your function and propose its signature in `proposals.js` (below); without a proposal the entry is not judged.

Each entry is judged on its own, so a mistake in one function refuses only the entries that reach it. The entries that pass under their declared signature are then also compiled together, as one library would be.

## What your functions can name

Your own top-level functions and constants; `Math` (every function and constant of JavaScript's, but `random`); `Number.isFinite`, `Number.isInteger`, `Number.isNaN`; `Infinity`; `NaN`; and what `docs/` says every Bench or CPU-tier lambda has. Numbers are `f64`.

The kit has two tiers (`docs/kit/API.md` ▸ A slot's `tier`, and `docs/kit/docs/lambdas.md`). The checker puts each entry in a Bench slot first and, if Bench refuses it, in a `tier: "cpu"` slot, with every function it reaches. Both pass. It reports which tier each came to and why. Write the stricter Bench where it is natural, and say where it was not. The CPU tier counts its work against budgets (`docs/`): an input the checker uses fits them. The checker also runs some entries once on an input of the size the synthesizer really renders; that run is information, and a budget it runs out is a finding to report, not a failure to work around.

## Checking

`./check.sh` judges every entry; `./check.sh <entry> …` judges those alone, which is quicker. For each it prints:

- whether it lowers, with the kit's own diagnostics at your file and line (a diagnostic "at the signature of <entry>" is about what your function takes or returns);
- its tier and needs;
- for a Bench entry, what a GPU shader target would refuse of it (information, not a failure);
- how many inputs give the original's answer, in the kit's reference interpreter and in the JavaScript it emits. A number may differ by 1e-9 of its size (of 1, below 1); everything else must be equal; an absent field and `null` are the same;
- a run-time budget trap, with your line;
- for a passing entry, how long the emitted JavaScript takes against the original (information, not a failure). `BENCH_PORT_TIMING=0 ./check.sh …` leaves the timing out, which is quicker.

## Proposing a signature

For an entry with no declared signature, or one whose declared signature cannot be met or is clearly the wrong one for Bench, add `proposals.js` beside `check.sh`:

```js
import { list, struct, opt, enumOf } from "kit/define";

export default {
  <entry>: {
    why: "<why this signature>",
    params: [["<param>", <type>]],
    returns: <type>,
    calls: "<function>",                      // optional: your function's name, when it is not the entry's
    args: (<the original's arguments>) => [<your arguments>],          // optional: plain JavaScript that reshapes
    result: (<your result>, <the original's arguments>) => <the shape compared>,   // optional: the same, back
  },
};
```

The adapters change the shape of values and nothing else. For an entry with a declared signature, "the original's arguments" and "the shape compared" are the declared ones; for an entry with none, its note says what each is.

## Hand in

`bench/`, `proposals.js`, and `REPORT.md` (rules.md, R5).
